//! remediation-20261217-focused-row-stays-out-of-sight: when keyboard focus reaches a row or control
//! that is scrolled out of sight, its list scrolls until the whole of it shows. Read from what a
//! frame laid out (the focused widget's rect against its clipped rect), never from the scroll call.
//! The Activity grid and the repository list's selection are in ui_focus_scroll_keys_tests.rs.

use std::time::SystemTime;

use eframe::egui::{self, Event, Id, Key, Modifiers, Rect};
use repose_core::config::Config;
use repose_core::model::{
	Branch, Branches, ChangeKind, Commit, CommitFile, FileChange, HeadState, TreeEntry,
};

use super::branches::BranchesState;
use super::files::FilesState;
use super::ui_harness::{frame, key, repo, settle, tab, wheel};
use super::{AppState, FileRev, HistoryState, View};
use crate::file_tree::build_folder_tree;
use crate::theme::{BRANCH_ROW_HEIGHT, ROW_HEIGHT, SIDEBAR_WIDTH};

/// More rows than any list shows in the tests' 400 px window.
const ROWS: usize = 20;

/// The focused widget: its id, its whole rect, and the part its scroll area leaves in sight.
pub(super) fn focused(ctx: &egui::Context) -> Option<(Id, Rect, Rect)> {
	let id = ctx.memory(|m| m.focused())?;
	let r = ctx.read_response(id)?;
	Some((id, r.rect, r.interact_rect))
}

/// Fails unless the focused widget is wholly in sight; returns its id.
pub(super) fn in_sight(ctx: &egui::Context, when: &str) -> Id {
	let Some((id, rect, seen)) = focused(ctx) else {
		panic!("nothing holds focus {when}");
	};
	assert!(
		seen.contains_rect(rect),
		"{when}: {rect:?} shows only {seen:?}"
	);
	id
}

fn shift_tab() -> Vec<Event> {
	let mut events = tab();
	for e in &mut events {
		if let Event::Key { modifiers, .. } = e {
			*modifiers = Modifiers::SHIFT;
		}
	}
	events
}

/// [`settle`], but done as soon as the focused widget has kept its place for ten frames, since the
/// tests here settle after every press. A scroll eases in, so its first few frames move less than
/// a pixel and look still.
pub(super) fn rest(ctx: &egui::Context, state: &mut AppState) {
	let mut same = 0;
	for _ in 0..40 {
		let before = focused(ctx);
		frame(ctx, state, Vec::new());
		same = if focused(ctx) == before { same + 1 } else { 0 };
		if same == 10 {
			return;
		}
	}
}

/// Presses Tab until the focused widget's rect satisfies `reached`, and lets the list settle.
pub(super) fn tab_to(ctx: &egui::Context, state: &mut AppState, reached: fn(Rect) -> bool) {
	settle(ctx, state);
	for _ in 0..200 {
		frame(ctx, state, tab());
		if focused(ctx).is_some_and(|(_, rect, _)| reached(rect)) {
			settle(ctx, state);
			return;
		}
	}
	panic!("Tab did not reach it in 200 presses");
}

/// A repository row in the list on the left.
pub(super) fn is_repository_row(rect: Rect) -> bool {
	(rect.height() - ROW_HEIGHT).abs() < 0.5
}

/// `count` repositories, the first with two worktrees, its rows showing.
pub(super) fn many(count: usize) -> AppState {
	let mut state = AppState::new(Config::default());
	let t0 = SystemTime::now();
	let mut rows: Vec<_> = (0..count).map(|i| repo(&format!("r{i:02}"), t0)).collect();
	rows[0].worktrees = vec![repo("alpha-wt", t0), repo("beta-wt", t0)];
	state.expanded.insert(rows[0].path.clone(), true);
	state.merge_discovered(rows);
	state.scanning = false;
	state
}

/// One repository on `view`, whose lists all hold more rows than fit.
pub(super) fn long_tabs(view: View) -> AppState {
	let mut state = AppState::new(Config::default());
	let mut row = repo("one", SystemTime::now());
	if let Some(changes) = row.changes.as_mut() {
		changes.unstaged = (0..ROWS)
			.map(|i| FileChange {
				path: format!("f{i:02}.txt"),
				kind: ChangeKind::Modified,
				from: None,
			})
			.collect();
	}
	let path = row.path.clone();
	state.merge_discovered(vec![row]);
	state.scanning = false;
	state.view = view;
	let commits = (0..ROWS).map(|i| Commit {
		hash: format!("{i:040x}"),
		short: format!("{i:07x}"),
		author: "Ada".into(),
		date: "1970-01-01T00:00:00Z".into(),
		subject: format!("Commit {i}"),
		..Commit::default()
	});
	let mut history = HistoryState {
		commits: commits.collect(),
		exhausted: true,
		expanded: Some(format!("{:040x}", 10)),
		..HistoryState::default()
	};
	let file = |i| CommitFile {
		path: format!("in-commit-{i}.txt"),
		kind: ChangeKind::Modified,
		from: None,
	};
	let files = (0..3).map(file).collect();
	history.files.insert(format!("{:040x}", 10), Ok(files));
	state.history.insert(path.clone(), history);
	let entry = |i| TreeEntry {
		path: format!("t{i:02}.txt"),
		size: 1,
		submodule: false,
	};
	let entries: Vec<TreeEntry> = (0..ROWS).map(entry).collect();
	let tree = FilesState {
		loaded: Some(FileRev::Head),
		tree: build_folder_tree(&entries),
		..FilesState::default()
	};
	state.files.insert(path.clone(), tree);
	let branch = |i| Branch {
		name: format!("topic-{i:02}"),
		short_hash: "0123abc".into(),
		upstream: None,
		ahead: None,
		behind: None,
		current: i == 0,
	};
	let list = Branches {
		head: HeadState::OnBranch("topic-00".into()),
		list: (0..ROWS).map(branch).collect(),
	};
	let branches = BranchesState {
		branches: Some(list),
		..BranchesState::default()
	};
	state.branches.insert(path, branches);
	state
}

/// Presses Tab right round the window and then Shift+Tab right round it, checking every stop, and
/// that each way passes `least` stops.
fn every_stop_shows(state: &mut AppState, least: usize) {
	let ctx = egui::Context::default();
	settle(&ctx, state);
	for (name, press) in [
		("Tab", tab as fn() -> Vec<Event>),
		("Shift+Tab", shift_tab as fn() -> Vec<Event>),
	] {
		let mut stops = Vec::new();
		for i in 0..200 {
			frame(&ctx, state, press());
			rest(&ctx, state);
			if focused(&ctx).is_none() {
				continue;
			}
			let id = in_sight(&ctx, &format!("after {name} {}", i + 1));
			if stops.contains(&id) {
				break;
			}
			stops.push(id);
		}
		assert!(stops.len() >= least, "{name}: only {} stops", stops.len());
	}
}

#[test]
fn tab_shows_every_repository_and_worktree_row() {
	every_stop_shows(&mut many(ROWS), ROWS + 3);
}

#[test]
fn tab_shows_every_row_and_control_in_changes() {
	every_stop_shows(&mut long_tabs(View::Changes), ROWS);
}

#[test]
fn tab_shows_every_commit_and_commit_file_in_history() {
	every_stop_shows(&mut long_tabs(View::History), ROWS + 3);
}

#[test]
fn tab_shows_every_file_in_files() {
	every_stop_shows(&mut long_tabs(View::Files), ROWS);
}

#[test]
fn tab_shows_every_branch() {
	every_stop_shows(&mut long_tabs(View::Branches), ROWS);
}

#[test]
fn tab_shows_every_setting() {
	let mut state = many(1);
	state.open_settings();
	every_stop_shows(&mut state, 10);
}

/// The arrows move focus in every list, so each press leaves the row it reached in sight.
#[test]
fn the_arrows_show_the_row_they_reach() {
	for view in [View::History, View::Branches] {
		let ctx = egui::Context::default();
		let mut state = long_tabs(view);
		// Commit and branch rows share one height.
		tab_to(&ctx, &mut state, |r| {
			r.left() > SIDEBAR_WIDTH && (r.height() - BRANCH_ROW_HEIGHT).abs() < 0.5
		});
		for (k, name) in [(Key::ArrowDown, "Down"), (Key::ArrowUp, "Up")] {
			let from = focused(&ctx).map(|(id, _, _)| id);
			for i in 0..12 {
				frame(&ctx, &mut state, key(k));
				rest(&ctx, &mut state);
				in_sight(&ctx, &format!("{view:?} after {name} {}", i + 1));
			}
			assert_ne!(from, focused(&ctx).map(|(id, _, _)| id), "{name} moved");
		}
	}
}

/// Focus scrolls the list once, when it arrives: the wheel then moves the list away freely, and
/// neither later frames nor a refreshed row pull it back.
#[test]
fn the_wheel_moves_the_list_away_from_the_focused_row() {
	let ctx = egui::Context::default();
	let mut state = many(ROWS);
	tab_to(&ctx, &mut state, is_repository_row);
	let id = in_sight(&ctx, "on the first row");
	let list = egui::pos2(100.0, 300.0);
	for _ in 0..3 {
		frame(&ctx, &mut state, wheel(list));
	}
	settle(&ctx, &mut state);
	let Some((still, rect, seen)) = focused(&ctx) else {
		panic!("the wheel dropped the focus");
	};
	assert_eq!(id, still, "the wheel moves no focus");
	assert!(!seen.contains_rect(rect), "the list stays where it was put");
	let mut fresh = state.repos.clone();
	fresh[3].checked_at = Some(SystemTime::now());
	state.merge_discovered(fresh);
	settle(&ctx, &mut state);
	let after = focused(&ctx).map(|(_, r, _)| r);
	assert_eq!(after, Some(rect), "a refresh does not pull it back");
}
