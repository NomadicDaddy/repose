//! missing-worktree-folder-says-so, clause 1: a gone folder is told from the file system, not
//! from git's error text. Its drive being there makes it missing; its drive being gone too makes
//! it unreachable; a folder that is there is neither. A main repository whose folder is gone stays
//! an error with the plain line, and only a linked worktree reads "missing".
#![allow(clippy::expect_used)]

mod support;

use std::path::PathBuf;

use repose_core::git::own::folder_gone;
use repose_core::git::{GitError, read_status, read_status_into};
use repose_core::model::{RepoKind, RepoSummary};
use support::TempRepo;

/// A drive letter with nothing mounted on it, so a path under it is unreachable.
fn absent_drive() -> PathBuf {
	('D'..='Z')
		.rev()
		.map(|l| PathBuf::from(format!("{l}:\\")))
		.find(|root| std::fs::symlink_metadata(root).is_err())
		.expect("some drive letter is free")
}

#[test]
fn a_folder_that_is_there_is_not_gone() {
	let repo = TempRepo::new("gone-present");
	assert!(folder_gone(&repo.path).is_none());
}

#[test]
fn a_removed_folder_on_a_present_drive_is_missing_and_starts_no_git() {
	let repo = TempRepo::new("gone-removed");
	let path = repo.path.join("was-here");
	let error = read_status(&path).expect_err("nothing to read");
	assert!(matches!(error, GitError::FolderMissing), "{error:?}");
	assert_eq!(
		error.to_string(),
		"This folder no longer exists. Refresh to remove it from the list."
	);
}

#[test]
fn a_folder_on_a_drive_that_is_gone_is_unreachable() {
	let path = absent_drive().join("repos").join("x");
	let error = folder_gone(&path).expect("gone");
	assert!(matches!(error, GitError::FolderUnreachable), "{error:?}");
	assert_eq!(
		error.to_string(),
		"This folder could not be reached: its drive or network share isn't available."
	);
}

#[test]
fn only_a_linked_worktree_reads_missing() {
	let repo = TempRepo::new("gone-kinds");
	let path = repo.path.join("was-here");
	for (kind, missing) in [(RepoKind::Repository, false), (RepoKind::Worktree, true)] {
		let mut row = RepoSummary::new(path.clone(), kind);
		read_status_into(&mut row);
		assert!(row.missing, "{kind:?}: the flag is set either way");
		assert_eq!(row.worktree_missing(), missing, "{kind:?}");
		assert_eq!(
			row.error.as_deref(),
			Some("This folder no longer exists. Refresh to remove it from the list.")
		);
	}
	let mut unreachable = RepoSummary::new(absent_drive().join("x"), RepoKind::Worktree);
	read_status_into(&mut unreachable);
	assert!(!unreachable.missing, "an unreachable folder stays an error");
}
