//! The row's pills read their counts with the right noun (count-labels-stay-plural-when-the-count-is-one).

use std::path::PathBuf;

use repose_core::model::{RepoKind, RepoSummary, StatusSummary};

use super::badges;

#[test]
fn one_conflict_pill_reads_in_the_singular() {
	let mut repo = RepoSummary::new(PathBuf::from("C:/src/ledger-api"), RepoKind::Repository);
	repo.status = Some(StatusSummary {
		conflicts: 1,
		..StatusSummary::default()
	});
	let texts: Vec<String> = badges(&repo).into_iter().map(|(t, _)| t).collect();
	assert_eq!(texts, ["1 conflict"]);
	repo.status = Some(StatusSummary {
		conflicts: 2,
		..StatusSummary::default()
	});
	let texts: Vec<String> = badges(&repo).into_iter().map(|(t, _)| t).collect();
	assert_eq!(texts, ["2 conflicts"]);
}
