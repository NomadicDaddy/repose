//! One repository's status through `git status --porcelain=v2 -z --branch --untracked-files=all`.

use std::path::Path;
use std::time::SystemTime;

use super::commands::{GitError, Verb, run};
use super::markers::check_markers;
use super::parse::{Porcelain, parse_porcelain_v2};
use crate::model::{Changes, RepoSummary};

pub const STATUS_ARGS: [&str; 4] = ["--porcelain=v2", "-z", "--branch", "--untracked-files=all"];

pub fn read_status(repo: &Path) -> Result<Porcelain, GitError> {
	let bytes = run(repo, Verb::Status, &STATUS_ARGS)?;
	Ok(parse_porcelain_v2(&bytes))
}

/// Fills a summary from git. An error is recorded on the row and never removes it.
pub fn read_status_into(summary: &mut RepoSummary) {
	summary.checked_at = Some(SystemTime::now());
	match read_status(&summary.path) {
		Ok(p) => {
			summary.branch = p.branch_state();
			if let Some(h) = p.short_hash() {
				summary.short_hash = Some(h);
			}
			summary.status = Some(p.summary());
			let mut changes = Changes::from_entries(&p.entries);
			// Read each conflicted working copy now, on every status read (the watcher and the
			// 60 second backstop), so Stage reflects markers removed in the editor.
			for file in &changes.conflicts {
				let check = check_markers(&summary.path.join(&file.path));
				changes.conflict_markers.insert(file.path.clone(), check);
			}
			summary.changes = Some(changes);
			summary.error = None;
			summary.missing = false;
		}
		Err(e) => {
			// A folder that is gone or is no longer a repository keeps no counts from before; any
			// other error leaves the last good read beside it.
			if matches!(
				e,
				GitError::NotARepository | GitError::FolderMissing | GitError::FolderUnreachable
			) {
				summary.status = None;
				summary.changes = None;
			}
			summary.missing = matches!(e, GitError::FolderMissing);
			summary.error = Some(e.to_string());
		}
	}
}
