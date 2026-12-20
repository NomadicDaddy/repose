//! The repository row's accessible name and tooltip, read in the singular (a11y.rs).

use std::path::PathBuf;

use repose_core::model::{RepoKind, RepoSummary, StatusSummary};

use super::{repo_name, repo_tooltip};

/// A repository with one conflict and one submodule, and nothing else to count.
fn one_of_each() -> RepoSummary {
	let mut repo = RepoSummary::new(PathBuf::from("C:/src/ledger-api"), RepoKind::Repository);
	repo.status = Some(StatusSummary {
		conflicts: 1,
		..StatusSummary::default()
	});
	repo.submodules = 1;
	repo
}

#[test]
fn the_row_name_reads_one_conflict_in_the_singular() {
	let name = repo_name(&one_of_each());
	assert!(name.ends_with(", 1 conflict"), "{name}");
}

#[test]
fn the_tooltip_reads_one_conflict_and_one_submodule_in_the_singular() {
	let tip = repo_tooltip(&one_of_each());
	let lines: Vec<&str> = tip.lines().collect();
	assert_eq!(
		lines[1], "0 staged · 0 changed · 0 untracked · 1 conflict",
		"{tip}"
	);
	assert_eq!(lines.last(), Some(&"1 submodule"), "{tip}");
}
