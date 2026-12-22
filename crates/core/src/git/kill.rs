//! Stopping a child with everything it started, for the user's Cancel.

use std::process::Child;
use std::time::SystemTime;

/// Kills `child` and everything under it; `spawned` is the clock time taken just before it was
/// spawned. Returns true only when all of it is known to have stopped; a false answer is reported
/// to the user rather than claimed as stopped (Roger 5Q-2 on a31e63b).
///
/// On Windows the child is killed first and its exit confirmed before anything it started is
/// touched, so a hook ended by the kill can never hand git a passing exit
/// (remediation-20261222-cancelled-pre-commit-can-still-commit).
pub(crate) fn kill_tree(child: &mut Child, spawned: SystemTime) -> bool {
	#[cfg(windows)]
	{
		super::kill_windows::stop_tree(child, spawned)
	}
	#[cfg(not(windows))]
	{
		let _ = spawned;
		let killed = child.kill().is_ok();
		let _ = child.wait();
		killed
	}
}
