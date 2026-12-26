//! What a git spawn can fail with, said in the user's terms.

use std::time::Duration;

#[derive(Debug, Clone)]
pub enum GitError {
	NotFound,
	Spawn(String),
	/// repose stopped before or after git for a reason of its own: a push it will not send, or a
	/// local file or answer it could not use. The text is the whole message.
	Refused(String),
	TimedOut {
		after: Duration,
		stderr_tail: String,
	},
	Failed {
		code: Option<i32>,
		stderr_tail: String,
	},
	/// git exited but its output never arrived in time, usually because a process it started is
	/// still holding the pipe. A read must not be mistaken for an empty result.
	OutputLost,
	/// git reported success but the paths it was asked to remove are still there, as `git clean`
	/// does for a nested repository. Success must not be claimed for them.
	StillPresent(Vec<String>),
	/// HEAD names a branch whose ref file exists but does not resolve: a truncated or corrupt
	/// ref, not a branch with no commits yet. No write may treat it as unborn.
	UnreadableRef(String),
	/// The user cancelled a write: git and its process tree were stopped, unless `tree_killed` is
	/// false, in which case any of it may still be running, git included (Morticia #112466).
	Cancelled {
		stderr_tail: String,
		tree_killed: bool,
	},
	/// The user cancelled a commit and whether it landed could not be settled afterwards: a HEAD,
	/// parent or message read failed, HEAD moved onto the old one with a message that does not
	/// read as the one given, or git was not confirmed stopped and may yet commit; neither
	/// "committed" nor "cancelled" may be claimed (Roger 5Q-1 on 28883f9, Morticia L-4 on 4f22cd3,
	/// #112466).
	OutcomeUnknown {
		tree_killed: bool,
	},
	/// The row's folder has no `.git`, so git was not started: run there, it would find the
	/// repository around the folder, if any (stage-and-commit clause 19).
	NotARepository,
	/// A folder above the repository has git's list separator in its name, so git cannot be told
	/// to stay below it; git was not started.
	SemicolonAbove,
	/// The row's folder itself is gone while its drive or share is there, so git was not started
	/// (missing-worktree-folder-says-so).
	FolderMissing,
	/// The row's folder and the drive or network share that holds it cannot be found, as when a
	/// drive is unplugged; git was not started.
	FolderUnreachable,
}

impl std::fmt::Display for GitError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::UnreadableRef(r) if r == "HEAD" => write!(
				f,
				"HEAD does not resolve to a commit and git cannot name its branch; a ref file may be truncated. Nothing was changed."
			),
			Self::UnreadableRef(r) => write!(
				f,
				"HEAD points at {r}, which exists but does not resolve to a commit; the ref file may be truncated. Nothing was changed."
			),
			Self::StillPresent(paths) => write!(
				f,
				"git clean left {} in place (a nested repository is not removed): {}",
				if paths.len() == 1 {
					"this path"
				} else {
					"these paths"
				},
				paths.join(", ")
			),
			Self::NotARepository => write!(
				f,
				"This folder is no longer a git repository. Refresh to remove it from the list."
			),
			Self::SemicolonAbove => write!(
				f,
				"repose can't safely run git here, because a folder above this one has a semicolon in its name."
			),
			Self::FolderMissing => write!(
				f,
				"This folder no longer exists. Refresh to remove it from the list."
			),
			Self::FolderUnreachable => write!(
				f,
				"This folder could not be reached: its drive or network share isn't available."
			),
			Self::NotFound => write!(f, "git was not found on PATH"),
			Self::Spawn(e) => write!(f, "git could not start: {e}"),
			Self::Refused(why) => write!(f, "{why}"),
			Self::TimedOut { after, stderr_tail } => {
				write!(f, "git timed out after {}s: {stderr_tail}", after.as_secs())
			}
			Self::Failed { code, stderr_tail } => {
				write!(
					f,
					"git exited {}: {stderr_tail}",
					code.map_or("?".into(), |c| c.to_string())
				)
			}
			Self::OutputLost => write!(f, "git exited but its output was not collected"),
			Self::OutcomeUnknown { tree_killed } => write!(
				f,
				"cancelled while a hook ran, and whether the commit landed could not be settled afterwards; check History before committing again{}",
				if *tree_killed {
					""
				} else {
					" (git or its hook's processes may still be running, so it could still land)"
				}
			),
			Self::Cancelled {
				stderr_tail,
				tree_killed: false,
			} => write!(
				f,
				"Cancel could not confirm that git and its hooks stopped; they may still be running and may still finish{}{stderr_tail}",
				if stderr_tail.is_empty() { "" } else { ": " }
			),
			Self::Cancelled { stderr_tail, .. } if stderr_tail.is_empty() => {
				write!(f, "cancelled; git and its hooks were stopped")
			}
			Self::Cancelled { stderr_tail, .. } => {
				write!(
					f,
					"cancelled; git and its hooks were stopped: {stderr_tail}"
				)
			}
		}
	}
}
