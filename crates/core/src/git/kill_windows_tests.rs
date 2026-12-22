#![allow(clippy::expect_used)]

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{answered_stopped, encoded, file_time, stop_tree, stop_tree_with, windows_powershell};

#[test]
fn only_a_last_stopped_line_answers_stopped() {
	assert!(answered_stopped("STOPPED 2\r\n"));
	assert!(answered_stopped("noise\r\nSTOPPED 0\r\n\r\n"));
	assert!(!answered_stopped("LEFT 412,9180\r\n"));
	assert!(!answered_stopped("ERROR Access is denied.\r\n"));
	assert!(!answered_stopped("STOPPED 1\r\nLEFT 412\r\n"));
	assert!(!answered_stopped("STOPPED two"));
	assert!(!answered_stopped(""));
}

#[test]
fn the_script_is_encoded_as_powershell_expects() {
	assert_eq!(encoded("A"), "QQA=");
	assert_eq!(encoded("hi"), "aABpAA==");
	assert_eq!(encoded("abc"), "YQBiAGMA");
}

#[test]
fn file_times_count_from_1601() {
	assert_eq!(file_time(UNIX_EPOCH), "116444736000000000");
	let second = UNIX_EPOCH + Duration::from_secs(1);
	assert_eq!(file_time(second), "116444736010000000");
}

/// Processes whose command line carries `marker`, listed by Windows PowerShell's CIM.
fn processes_with(marker: &str) -> Vec<u32> {
	let (shell, _) = windows_powershell().expect("Windows PowerShell");
	let list = format!(
		"(Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*{marker}*' -and $_.ProcessId -ne $PID }} | ForEach-Object ProcessId) -join ' '"
	);
	let out = Command::new(shell)
		.args(["-NoProfile", "-NonInteractive", "-Command", &list])
		.env_remove("PSModulePath")
		.output()
		.expect("list processes");
	String::from_utf8_lossy(&out.stdout)
		.split_whitespace()
		.filter_map(|s| s.parse().ok())
		.collect()
}

/// cmd, then cmd, then a Windows PowerShell sleeping 60 s tagged with `marker`: a tree two deep
/// under the child, as a hook's shell and the program it starts. cmd's line is written raw: std
/// escapes inner quotes as `\"`, which cmd does not read.
fn tree_with(marker: &str) -> (Child, SystemTime) {
	use std::os::windows::process::CommandExt;
	let (shell, _) = windows_powershell().expect("Windows PowerShell");
	let line = format!(
		"/d /c cmd /d /c \"\"{}\" -NoProfile -NonInteractive -Command \"$null = '{marker}'; Start-Sleep 60\"\"",
		shell.display()
	);
	let spawned = SystemTime::now();
	let child = Command::new("cmd")
		.raw_arg(line)
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.spawn()
		.expect("start the tree");
	(child, spawned)
}

fn wait_for(marker: &str) {
	let started = Instant::now();
	while processes_with(marker).is_empty() {
		assert!(
			started.elapsed() < Duration::from_secs(20),
			"{marker} never appeared"
		);
		std::thread::sleep(Duration::from_millis(200));
	}
}

/// Ends anything a failed test left, then reports what was left.
fn leftovers(marker: &str) -> Vec<u32> {
	let left = processes_with(marker);
	for pid in &left {
		let _ = Command::new("taskkill")
			.args(["/PID", &pid.to_string(), "/F"])
			.output();
	}
	left
}

fn marker(name: &str) -> String {
	format!("repose-kill-{name}-{}", std::process::id())
}

#[test]
fn stopped_only_once_the_child_and_its_grandchild_are_gone() {
	let mark = marker("tree");
	let (mut child, spawned) = tree_with(&mark);
	wait_for(&mark);
	let stopped = stop_tree(&mut child, spawned);
	let left = leftovers(&mark);
	assert!(stopped, "the sweep did not answer STOPPED");
	assert!(left.is_empty(), "survived the sweep: {left:?}");
	assert!(
		matches!(child.try_wait(), Ok(Some(_))),
		"the child was not killed"
	);
}

#[test]
fn a_process_outside_the_tree_survives() {
	let inside = marker("inside");
	let outside = marker("outside");
	let (mut bystander, _) = tree_with(&outside);
	let (mut child, spawned) = tree_with(&inside);
	wait_for(&inside);
	wait_for(&outside);
	let stopped = stop_tree(&mut child, spawned);
	let survived = processes_with(&outside);
	let _ = leftovers(&inside);
	let _ = leftovers(&outside);
	let _ = bystander.kill();
	let _ = bystander.wait();
	assert!(stopped, "the sweep did not answer STOPPED");
	assert!(
		!survived.is_empty(),
		"a process outside the tree was killed"
	);
}

#[test]
fn a_sweep_that_cannot_start_answers_not_stopped_with_the_child_killed() {
	let mark = marker("nolaunch");
	let (mut child, spawned) = tree_with(&mark);
	wait_for(&mark);
	let missing = std::env::temp_dir().join("repose-no-such-shell.exe");
	let stopped = stop_tree_with(
		&mut child,
		spawned,
		&missing,
		&std::env::temp_dir(),
		Duration::from_secs(8),
	);
	let _ = leftovers(&mark);
	assert!(!stopped, "a sweep that never ran answered stopped");
	assert!(
		matches!(child.try_wait(), Ok(Some(_))),
		"the child was not killed"
	);
}

#[test]
fn a_sweep_that_runs_out_of_time_answers_not_stopped_with_the_child_killed() {
	let mark = marker("timeout");
	let (mut child, spawned) = tree_with(&mark);
	wait_for(&mark);
	let (shell, root) = windows_powershell().expect("Windows PowerShell");
	let stopped = stop_tree_with(&mut child, spawned, &shell, &root, Duration::from_millis(1));
	let _ = leftovers(&mark);
	assert!(
		!stopped,
		"a sweep cut off by its time limit answered stopped"
	);
	assert!(
		matches!(child.try_wait(), Ok(Some(_))),
		"the child was not killed"
	);
}
