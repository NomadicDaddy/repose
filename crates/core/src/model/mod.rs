//! Plain data that crosses from core to the app.

mod branch;
mod changes;
mod commit;
mod diff;
mod tree;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The one rule for whether two paths name the same repository: forward slashes, no trailing
/// separator, lower case, as Windows treats names (audit-architecture path identity).
pub fn path_key(path: &Path) -> String {
	path.to_string_lossy()
		.replace('\\', "/")
		.trim_end_matches('/')
		.to_lowercase()
}

pub use branch::{Branch, Branches, HeadState};
pub use changes::{ChangeKind, Changes, DiscardPlan, FileChange, MarkerCheck};
pub use commit::{Commit, CommitFile, parse_iso, relative};
pub use diff::{DiffLine, DiffSource, FileDiff, Hunk, LineKind};
pub use tree::TreeEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoKind {
	Repository,
	Worktree,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchState {
	Branch(String),
	Detached,
	Unborn,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusSummary {
	pub staged: usize,
	pub unstaged: usize,
	pub untracked: usize,
	pub conflicts: usize,
	pub upstream: Option<String>,
	pub ahead: Option<u32>,
	pub behind: Option<u32>,
}

impl StatusSummary {
	pub fn changed(&self) -> usize {
		self.staged + self.unstaged + self.untracked + self.conflicts
	}
}

#[derive(Debug, Clone)]
pub struct RepoSummary {
	pub path: PathBuf,
	pub name: String,
	pub kind: RepoKind,
	/// For a worktree, the main repository it belongs to.
	pub main_path: Option<PathBuf>,
	/// For a worktree, its `<main>/.git/worktrees/<name>` folder, where its HEAD and index live.
	pub gitdir: Option<PathBuf>,
	pub branch: BranchState,
	pub short_hash: Option<String>,
	pub submodules: usize,
	pub status: Option<StatusSummary>,
	/// The grouped file list behind `status`, for the Changes view.
	pub changes: Option<Changes>,
	pub error: Option<String>,
	/// The folder itself is gone while its drive is there (missing-worktree-folder-says-so). Set
	/// by each status read, from the file system, not from git.
	pub missing: bool,
	pub checked_at: Option<SystemTime>,
	pub worktrees: Vec<RepoSummary>,
}

impl RepoSummary {
	pub fn new(path: PathBuf, kind: RepoKind) -> Self {
		let name = path
			.file_name()
			.map(|n| n.to_string_lossy().to_string())
			.unwrap_or_default();
		Self {
			path,
			name,
			kind,
			main_path: None,
			gitdir: None,
			branch: BranchState::Unborn,
			short_hash: None,
			submodules: 0,
			status: None,
			changes: None,
			error: None,
			missing: false,
			checked_at: None,
			worktrees: Vec::new(),
		}
	}

	/// A linked worktree whose folder is gone: its row reads "missing" rather than "error", and
	/// its detail says so in one line. A main repository whose folder is gone stays an error.
	pub fn worktree_missing(&self) -> bool {
		self.missing && self.kind == RepoKind::Worktree
	}

	/// The second line of a repository row: `main · ce0cc27`, `detached · ce0cc27`, `no commits`.
	pub fn branch_line(&self) -> String {
		match (&self.branch, &self.short_hash) {
			(BranchState::Branch(b), Some(h)) => format!("{b} · {h}"),
			(BranchState::Branch(b), None) => b.clone(),
			(BranchState::Detached, Some(h)) => format!("detached · {h}"),
			(BranchState::Detached, None) => "detached".into(),
			(BranchState::Unborn, _) => "no commits".into(),
		}
	}
}
