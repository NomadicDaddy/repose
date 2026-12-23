//! Cancel for a git request: the user's for a running write, the app's for a read still queued.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A handle Cancel sets. A write that was given it stops polling, kills git and the whole tree git
/// started, and returns `GitError::Cancelled`; a read returns that only if git had not started yet
/// (commands.rs `run_cancellable`).
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn cancel(&self) {
		self.0.store(true, Ordering::SeqCst);
	}

	pub fn is_cancelled(&self) -> bool {
		self.0.load(Ordering::SeqCst)
	}
}
