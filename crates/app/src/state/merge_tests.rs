use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use repose_core::config::Config;
use repose_core::model::{DiffSource, RepoKind, RepoSummary, StatusSummary};

use crate::state::{
	AppState, DiffContent, DiffState, FileContent, FileRev, FileViewState, OpenDiff, OpenFile,
};

fn repo(name: &str) -> RepoSummary {
	RepoSummary::new(PathBuf::from(format!("D:/t/{name}")), RepoKind::Repository)
}

#[test]
fn rescan_keeps_nested_worktree_freshness() {
	let mut state = AppState::new(Config::default());
	let mut main = repo("a");
	let path = PathBuf::from("D:/t/a-wt");
	let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
	let t2 = t1 + Duration::from_secs(1);
	let mut current = RepoSummary::new(path.clone(), RepoKind::Worktree);
	current.status = Some(StatusSummary {
		staged: 1,
		..StatusSummary::default()
	});
	current.checked_at = Some(t2);
	main.worktrees.push(current);
	state.merge_discovered(vec![main]);

	let mut discovered = repo("a");
	discovered
		.worktrees
		.push(RepoSummary::new(path.clone(), RepoKind::Worktree));
	state.merge_discovered(vec![discovered]);
	let mut stale = RepoSummary::new(path.clone(), RepoKind::Worktree);
	stale.status = Some(StatusSummary {
		staged: 2,
		..StatusSummary::default()
	});
	stale.checked_at = Some(t1);
	assert!(!state.merge_status(stale).applied);
	let Some(retained) = super::find(&state.repos, &path) else {
		panic!("worktree remains after rescan");
	};
	assert_eq!(retained.status.as_ref().map(|s| s.staged), Some(1));
	assert_eq!(retained.checked_at, Some(t2));
}

/// Morticia Low on dd01d61: a start from inside a linked worktree selects a row that is drawn
/// only under an expanded parent, so landing there opens the parent and asks to be shown.
#[test]
fn a_requested_worktree_expands_its_parent_when_it_lands() {
	let mut state = AppState::new(Config::default());
	let mut main = repo("a");
	main.worktrees.push(RepoSummary::new(
		PathBuf::from("D:/t/a-wt"),
		RepoKind::Worktree,
	));
	state.requested_selection = Some(PathBuf::from("d:\\t\\A-WT"));
	assert!(state.merge_discovered(vec![main, repo("b")]));
	assert_eq!(state.selected, Some(PathBuf::from("D:/t/a-wt")));
	assert_eq!(
		state.expanded.get(&PathBuf::from("D:/t/a")),
		Some(&true),
		"the parent is open"
	);
	assert!(state.reveal_selected);
	assert!(
		state.visible_paths().contains(&PathBuf::from("D:/t/a-wt")),
		"the worktree row is drawn"
	);
}

/// Roger on e176de4: with A selected and its file open, a discovery that no longer lists A
/// selects B; the file (like a diff) must close rather than draw under B's header.
#[test]
fn a_vanished_repository_closes_its_file_and_diff() {
	let mut state = AppState::new(Config::default());
	state.merge_discovered(vec![repo("a"), repo("b")]);
	state.selected = Some(repo("a").path);
	state.file_view = Some(FileViewState {
		open: OpenFile {
			repo: repo("a").path,
			rev: FileRev::Head,
			path: "x.txt".into(),
			size: Some(1),
		},
		content: FileContent::Loading,
		generation: 1,
		current_line: None,
		notice: None,
	});
	state.diff = Some(DiffState {
		open: OpenDiff {
			repo: repo("a").path,
			source: DiffSource::Working,
			paths: vec!["x.txt".into()],
			display: "x.txt".into(),
		},
		content: DiffContent::Loading,
		inline: false,
		generation: 1,
		rows: Vec::new(),
		rows_inline: false,
		colours: Vec::new(),
		raw_hash: None,
	});
	state.merge_discovered(vec![repo("b")]);
	assert_eq!(state.selected, Some(repo("b").path));
	assert!(state.file_view.is_none(), "the file from A is closed");
	assert!(state.diff.is_none(), "the diff from A is closed");

	// The same discovery with A still present keeps both open.
	state.selected = Some(repo("b").path);
	state.file_view = Some(FileViewState {
		open: OpenFile {
			repo: repo("b").path,
			rev: FileRev::Head,
			path: "y.txt".into(),
			size: Some(1),
		},
		content: FileContent::Loading,
		generation: 2,
		current_line: None,
		notice: None,
	});
	state.merge_discovered(vec![repo("a"), repo("b")]);
	assert_eq!(state.selected, Some(repo("b").path));
	assert!(
		state.file_view.is_some(),
		"B is still there, so its file stays"
	);
}
