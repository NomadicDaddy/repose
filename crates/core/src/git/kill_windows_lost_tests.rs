//! The sweep and a listed process it never gets to open: one that exits first, or whose id is
//! another process's by then (Morticia #112701, #112738).

use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use super::super::{Sweep, stop_tree_with, windows_powershell};
use super::{leftovers, marker, processes_with, wait_for};

/// cmd, then a cmd that waits about a second, then a Windows PowerShell sleeping 60 s tagged with
/// `mark`: the sleeper is made well after its parent.
fn slow_tree(mark: &str) -> (Child, SystemTime) {
	use std::os::windows::process::CommandExt;
	let (shell, _) = windows_powershell().expect("Windows PowerShell");
	let line = format!(
		"/d /c cmd /d /c \"ping -n 2 127.0.0.1 >nul & \"{}\" -NoProfile -NonInteractive -Command \"$null = '{mark}'; Start-Sleep 60\"\"",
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

/// The one process whose parent is `pid`, leaving out a console host.
fn child_of(pid: u32) -> u32 {
	let (shell, _) = windows_powershell().expect("Windows PowerShell");
	let list = format!(
		"(Get-CimInstance Win32_Process -Filter 'ParentProcessId = {pid}' | Where-Object Name -ne 'conhost.exe').ProcessId"
	);
	let out = Command::new(shell)
		.args(["-NoProfile", "-NonInteractive", "-Command", &list])
		.env_remove("PSModulePath")
		.output()
		.expect("list children");
	let text = String::from_utf8_lossy(&out.stdout);
	text.trim()
		.parse()
		.unwrap_or_else(|e| panic!("one child of {pid}: {e}: {text:?}"))
}

/// Sweeps a [`slow_tree`] whose middle cmd meets `fault`. Returns whether the sweep answered
/// STOPPED, whether the sleeper outlived it, and whether the middle cmd did.
fn swept_with(name: &str, fault: &str) -> (bool, bool, bool) {
	let mark = marker(name);
	let (mut child, spawned) = slow_tree(&mark);
	// The sleeper itself, not the two shells that carry its marker from the start.
	std::thread::sleep(Duration::from_millis(1500));
	wait_for(&mark);
	let middle = child_of(child.id());
	let sleeper = child_of(middle);
	let faults = format!("{middle}={fault}");
	let (shell, root) = windows_powershell().expect("Windows PowerShell");
	let how = Sweep {
		shell: &shell,
		working: &root,
		wait: Duration::from_secs(8),
		faults: &faults,
	};
	let stopped = stop_tree_with(&mut child, spawned, &how);
	let running = processes_with(&mark);
	let _ = leftovers(&mark);
	(
		stopped,
		running.contains(&sleeper),
		running.contains(&middle),
	)
}

#[test]
fn the_child_of_a_process_that_exits_before_it_is_opened_is_still_stopped() {
	let (stopped, sleeper, _) = swept_with("gone", "gone");
	assert!(!sleeper, "the child was left running, stopped: {stopped}");
	assert!(stopped, "the sweep did not answer STOPPED");
}

/// The middle cmd's id reads as reused long after the sleeper was made, so the sleeper is the
/// listed process's child and is stopped.
#[test]
fn the_child_of_a_process_whose_id_was_reused_is_still_stopped() {
	let (stopped, sleeper, _) = swept_with("reused", "3600000");
	assert!(!sleeper, "the child was left running, stopped: {stopped}");
	assert!(stopped, "the sweep did not answer STOPPED");
}

/// The middle cmd's id reads as reused before the sleeper was made, so the sleeper belongs to the
/// process that took the id. Neither is in the tree, and both survive.
#[test]
fn a_process_that_took_a_reused_id_survives_with_its_child() {
	let (stopped, sleeper, middle) = swept_with("taken", "500");
	assert!(middle, "the process holding the reused id was killed");
	assert!(sleeper, "its child was killed");
	assert!(stopped, "the sweep did not answer STOPPED");
}
