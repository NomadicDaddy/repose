//! Windows half of `kill_tree` (route C, Phillip #112304). git is killed first and its exit
//! confirmed through the owned `Child`; then one Windows PowerShell 5.1 process finds what git
//! started, ends each process only after checking it is the one listed, lists again for
//! newcomers, and prints one line. Only `STOPPED <n>` answers that everything stopped.
//!
//! Limits: a process started after the last listing is not seen, and a process whose parent in
//! the tree exited before it was ever listed is not reached, since that parent's row is gone. If
//! Windows PowerShell cannot run, every Cancel answers "not stopped", though git was killed.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::commands::hide_console;

/// How long git may take to exit once killed before Cancel gives up and leaves the hook alone.
const EXIT_WAIT: Duration = Duration::from_secs(2);
/// How long the PowerShell sweep may run, start-up included, before it is killed.
const SWEEP_WAIT: Duration = Duration::from_secs(8);
/// The sweep's own deadline for its kill-and-relist loop, inside `SWEEP_WAIT`.
const SWEEP_SECS: u64 = 6;

/// The sweep. Its inputs arrive as environment variables, never as script text.
const SCRIPT: &str = include_str!("kill_windows.ps1");

/// Kills git, confirms it exited, then sweeps what it started.
pub(crate) fn stop_tree(child: &mut Child, spawned: SystemTime) -> bool {
	match windows_powershell() {
		Some((shell, root)) => stop_tree_with(child, spawned, &shell, &root, SWEEP_WAIT),
		None => {
			let _ = kill_and_confirm(child);
			false
		}
	}
}

/// `stop_tree` with the shell and its time limit given, so tests can make the sweep fail.
fn stop_tree_with(
	child: &mut Child,
	spawned: SystemTime,
	shell: &Path,
	working: &Path,
	wait: Duration,
) -> bool {
	// git's exit unconfirmed: report it, and touch nothing it started (Roger #112313).
	let Some(killed_at) = kill_and_confirm(child) else {
		return false;
	};
	sweep(child.id(), spawned, killed_at, shell, working, wait)
}

/// `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe` and `%SystemRoot%`, by full
/// path, so nothing in the user's repository or PATH is run.
fn windows_powershell() -> Option<(PathBuf, PathBuf)> {
	let root = PathBuf::from(std::env::var_os("SystemRoot")?);
	let shell = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
	shell.is_file().then_some((shell, root))
}

/// Kills the child and waits a bounded time for its exit; the kill time when it exited.
fn kill_and_confirm(child: &mut Child) -> Option<SystemTime> {
	let _ = child.kill();
	let killed_at = SystemTime::now();
	let started = Instant::now();
	loop {
		match child.try_wait() {
			Ok(Some(_)) => return Some(killed_at),
			Ok(None) if started.elapsed() < EXIT_WAIT => {
				std::thread::sleep(Duration::from_millis(20));
			}
			_ => return None,
		}
	}
}

fn sweep(
	pid: u32,
	spawned: SystemTime,
	killed_at: SystemTime,
	shell: &Path,
	working: &Path,
	wait: Duration,
) -> bool {
	let mut cmd = Command::new(shell);
	hide_console(&mut cmd);
	cmd.args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
		.arg(encoded(SCRIPT))
		.current_dir(working)
		// A PowerShell 7 module path inherited from the parent can make 5.1 load 7's modules.
		.env_remove("PSModulePath")
		.env("REPOSE_KILL_PID", pid.to_string())
		.env("REPOSE_KILL_FROM", file_time(spawned))
		// git cannot start anything after it exited; the second covers clock rounding.
		.env(
			"REPOSE_KILL_TO",
			file_time(killed_at + Duration::from_secs(1)),
		)
		.env("REPOSE_KILL_SECS", SWEEP_SECS.to_string())
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::null());
	let Ok(mut sweeper) = cmd.spawn() else {
		return false;
	};
	let started = Instant::now();
	let succeeded = loop {
		match sweeper.try_wait() {
			Ok(Some(status)) => break status.success(),
			Ok(None) if started.elapsed() < wait => std::thread::sleep(Duration::from_millis(20)),
			_ => {
				let _ = sweeper.kill();
				let _ = sweeper.wait();
				return false;
			}
		}
	};
	let mut out = String::new();
	let read = sweeper
		.stdout
		.take()
		.is_some_and(|mut pipe| pipe.read_to_string(&mut out).is_ok());
	succeeded && read && answered_stopped(&out)
}

/// True only when the sweep's last line is `STOPPED <n>`.
fn answered_stopped(out: &str) -> bool {
	out.lines()
		.map(str::trim)
		.rfind(|line| !line.is_empty())
		.and_then(|line| line.strip_prefix("STOPPED "))
		.is_some_and(|n| n.parse::<u32>().is_ok())
}

/// A Windows FILETIME: 100 ns ticks since 1601-01-01 UTC.
fn file_time(at: SystemTime) -> OsString {
	const UNIX_TO_1601: u128 = 116_444_736_000_000_000;
	let ticks = at
		.duration_since(UNIX_EPOCH)
		.map_or(0, |d| d.as_nanos() / 100);
	(ticks + UNIX_TO_1601).to_string().into()
}

/// The script as `-EncodedCommand` takes it: base64 of its UTF-16LE bytes.
fn encoded(script: &str) -> String {
	const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	for chunk in bytes.chunks(3) {
		let b = [
			chunk[0],
			*chunk.get(1).unwrap_or(&0),
			*chunk.get(2).unwrap_or(&0),
		];
		let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
		for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
			if i <= chunk.len() {
				out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
			} else {
				out.push('=');
			}
		}
	}
	out
}

#[cfg(test)]
#[path = "kill_windows_tests.rs"]
mod tests;
