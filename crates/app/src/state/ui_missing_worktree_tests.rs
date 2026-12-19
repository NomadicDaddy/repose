//! missing-worktree-folder-says-so, clause 5: a linked worktree whose folder is removed after
//! discovery reads "missing" with one plain line, reads no remotes, and leaves the list on the
//! next Refresh, which hands the selection to its main repository. A repository failing for
//! another reason still shows "error".

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui;
use eframe::egui::accesskit::Role;
use repose_core::config::Config;
use repose_core::git::{Cancel, read_status_into};
use repose_core::model::RepoKind;

use super::ui_a11y_tests::{a11y_frame, find};
use super::ui_harness::{frame, repo, texts};
use super::writes::WriteRequest;
use super::{AppState, PendingDiscard, WriteKind};

const SENTENCE: &str =
	"This worktree's folder no longer exists. Refresh to remove it from the list.";

/// A parent `p` with a worktree whose folder was there at discovery and is gone now, and a
/// repository `q` whose status read failed for another reason. The worktree is selected and its
/// parent open. Returns the state and the worktree's path.
fn with_a_gone_worktree(label: &str) -> (AppState, PathBuf) {
	let mut state = AppState::new(Config::default());
	let t0 = SystemTime::now();
	let mut parent = repo("p", t0);
	let dir =
		std::env::temp_dir().join(format!("repose-ui-gone-wt-{label}-{}", std::process::id()));
	std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
	let mut wt = repo("gone-wt", t0);
	wt.path = dir.clone();
	wt.name = "gone-wt".into();
	wt.kind = RepoKind::Worktree;
	wt.main_path = Some(parent.path.clone());
	parent.worktrees.push(wt.clone());
	let mut other = repo("q", t0);
	other.error = Some("git exited 128: fatal: bad object HEAD".into());
	state.merge_discovered(vec![parent.clone(), other]);
	state.expanded.insert(parent.path.clone(), true);
	state.select(dir.clone());
	std::fs::remove_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
	// The next status read finds the folder gone, as the watcher or the backstop would.
	read_status_into(&mut wt);
	assert!(wt.missing, "read from the file system: {:?}", wt.error);
	assert!(
		wt.status.is_none() && wt.changes.is_none(),
		"no counts from before"
	);
	state.merge_status(wt);
	(state, dir)
}

#[test]
fn a_gone_worktree_reads_missing_in_one_line_and_reads_no_remotes() {
	let ctx = egui::Context::default();
	let (mut state, dir) = with_a_gone_worktree("shown");
	let shown = texts(&frame(&ctx, &mut state, Vec::new()));
	assert!(shown.iter().any(|t| t == "missing"), "{shown:?}");
	assert_eq!(
		shown.iter().filter(|t| *t == "error").count(),
		1,
		"only q keeps the error badge: {shown:?}"
	);
	assert!(shown.iter().any(|t| t == SENTENCE), "{shown:?}");
	for gone in ["Status unavailable", "Remotes could not be read"] {
		assert!(
			!shown.iter().any(|t| t.starts_with(gone)),
			"{gone} is not shown: {shown:?}"
		);
	}
	assert!(
		!state.remotes.contains_key(&dir),
		"no remotes read was started for the missing path"
	);
	let nodes = a11y_frame(&ctx, &mut state);
	let line = find(&nodes, Role::Status, SENTENCE);
	assert!(line.polite && !line.focusable, "{line:?}");
	assert!(
		nodes
			.iter()
			.any(|n| n.name.starts_with("gone-wt") && n.name.ends_with("missing")),
		"the row's name says missing"
	);
}

#[test]
fn refresh_drops_the_row_and_selects_its_main_repository() {
	let (mut state, dir) = with_a_gone_worktree("refresh");
	let t0 = SystemTime::now();
	// Discovery walks folders, so the gone worktree is simply not found again. q comes first, so
	// the old rule, the first row, would pick q.
	state.merge_discovered(vec![repo("q", t0), repo("p", t0)]);
	let p = repo("p", t0).path;
	assert_eq!(
		state.selected.as_deref(),
		Some(p.as_path()),
		"its main repository"
	);
	assert!(
		super::merge::find(&state.repos, &dir).is_none(),
		"the row is gone"
	);
	let parent = super::merge::find(&state.repos, &p).unwrap_or_else(|| panic!("p is listed"));
	assert!(
		parent.worktrees.is_empty(),
		"p's worktree count drops by one"
	);
}

/// Roger #106456: a discard question and waiting writes for the removed row go with it, so a
/// folder that comes back never has them run on whatever is there; q's waiting write stays.
#[test]
fn refresh_drops_the_removed_rows_discard_question_and_waiting_writes() {
	let (mut state, dir) = with_a_gone_worktree("pending");
	let t0 = SystemTime::now();
	let q = repo("q", t0).path;
	state.pending_discard = Some(PendingDiscard {
		repo: dir.clone(),
		tracked: vec!["x.txt".into()],
		untracked: Vec::new(),
		return_focus: None,
		focus_cancel: true,
	});
	for (path, kind) in [
		(dir.clone(), WriteKind::StageAll),
		(q.clone(), WriteKind::Fetch),
	] {
		state.writes.waiting.push_back(WriteRequest {
			repo: path,
			kind,
			cancel: Cancel::new(),
		});
	}
	state.merge_discovered(vec![repo("q", t0), repo("p", t0)]);
	assert!(
		state.pending_discard.is_none(),
		"the discard question is dropped"
	);
	let left: Vec<_> = state
		.writes
		.waiting
		.iter()
		.map(|w| w.repo.clone())
		.collect();
	assert_eq!(left, vec![q], "only q's waiting write stays");
}
