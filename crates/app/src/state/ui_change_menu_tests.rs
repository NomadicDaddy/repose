//! audit-web-design-guidelines-1795327983: the Menu key on a focused change row offers Stage or
//! Unstage, and Discard on an eligible working row, with the hover buttons' choices (markers,
//! Refused discards, a running write), so a file is staged or discarded without the pointer.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Event, Key, OutputCommand, Pos2};
use repose_core::config::Config;
use repose_core::git::Cancel;
use repose_core::model::{ChangeKind, FileChange, MarkerCheck};

use super::ui_frame::{click, key, run, screen_input, secondary_click, tab};
use super::ui_harness::{frame, repo, text_at, texts};
use super::writes::WriteRequest;
use super::{AppState, View, WriteKind};
use crate::screens::changes::{MARKERS_PRESENT, MARKERS_UNCHECKED, WRITE_RUNNING};

fn change(path: &str, kind: ChangeKind) -> FileChange {
	FileChange {
		path: path.into(),
		kind,
		from: None,
	}
}

/// A repository on the Changes view with these staged, unstaged and conflicted files.
fn changed(
	state: &mut AppState,
	staged: Vec<FileChange>,
	unstaged: Vec<FileChange>,
	conflicts: &[(&str, MarkerCheck)],
) -> PathBuf {
	let mut row = repo("row-menu", SystemTime::now());
	if let Some(changes) = row.changes.as_mut() {
		changes.staged = staged;
		changes.unstaged = unstaged;
		for (path, check) in conflicts {
			changes.conflicts.push(change(path, ChangeKind::Modified));
			changes.conflict_markers.insert((*path).into(), *check);
		}
	}
	let path = row.path.clone();
	state.merge_discovered(vec![row]);
	state.view = View::Changes;
	path
}

/// Tabs until focus holds where `label` is painted, and panics if 60 presses never get there.
fn tab_to(ctx: &egui::Context, state: &mut AppState, label: &str) {
	for _ in 0..60 {
		let at = text_at(&frame(ctx, state, tab()), label);
		let focused = ctx
			.memory(|m| m.focused())
			.and_then(|id| ctx.read_response(id));
		if at.is_some_and(|at| focused.is_some_and(|r| r.rect.contains(at))) {
			return;
		}
	}
	panic!("Tab never put focus on {label:?}");
}

/// The Menu key on the focused row, and the frame that paints its menu.
fn open_menu(ctx: &egui::Context, state: &mut AppState) -> Vec<String> {
	frame(ctx, state, key(Key::Menu));
	texts(&frame(ctx, state, Vec::new()))
}

/// Where the open menu paints `label`.
fn item(ctx: &egui::Context, state: &mut AppState, label: &str) -> Pos2 {
	let shapes = frame(ctx, state, Vec::new());
	text_at(&shapes, label).unwrap_or_else(|| panic!("no {label:?} in {:?}", texts(&shapes)))
}

/// Every write queued or running, by kind.
fn queued(state: &AppState) -> Vec<WriteKind> {
	let running = state.writes.running.values().map(|r| r.kind.clone());
	running
		.chain(state.writes.waiting.iter().map(|r| r.kind.clone()))
		.collect()
}

/// The hover text shown while the pointer rests on `at`.
fn hover(ctx: &egui::Context, state: &mut AppState, at: Pos2) -> Vec<String> {
	ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
	frame(ctx, state, vec![Event::PointerMoved(at)]);
	frame(ctx, state, Vec::new());
	texts(&frame(ctx, state, Vec::new()))
}

/// Clause 2: from the keyboard alone, the Menu key on a focused working row shows Stage and
/// Discard, and Tab then Enter on Stage queues git add for that one file.
#[test]
fn the_menu_key_stages_a_working_file_from_the_keyboard() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let unstaged = vec![
		change("a.txt", ChangeKind::Modified),
		change("b.txt", ChangeKind::Modified),
	];
	changed(&mut state, Vec::new(), unstaged, &[]);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "b.txt");
	let menu = open_menu(&ctx, &mut state);
	for label in ["Stage", "Discard", "Copy path"] {
		assert!(menu.iter().any(|t| t == label), "{label} in {menu:?}");
	}
	tab_to(&ctx, &mut state, "Stage");
	assert!(queued(&state).is_empty(), "focus alone queued a write");
	frame(&ctx, &mut state, key(Key::Enter));
	let writes = queued(&state);
	assert!(
		matches!(writes.as_slice(), [WriteKind::Stage(p)] if p == &["b.txt"]),
		"one git add for b.txt: {writes:?}"
	);
	assert!(state.diff.is_none(), "staging opened no diff");
}

/// A staged row's menu offers Unstage, not Discard, and Unstage queues it for that one file.
#[test]
fn the_menu_unstages_a_staged_file() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	changed(
		&mut state,
		vec![change("s.txt", ChangeKind::Modified)],
		Vec::new(),
		&[],
	);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "s.txt");
	let menu = open_menu(&ctx, &mut state);
	assert!(!menu.iter().any(|t| t == "Discard"), "{menu:?}");
	let at = item(&ctx, &mut state, "Unstage");
	frame(&ctx, &mut state, click(at));
	let writes = queued(&state);
	assert!(
		matches!(writes.as_slice(), [WriteKind::Unstage(p)] if p == &["s.txt"]),
		"one unstage of s.txt: {writes:?}"
	);
}

/// From the keyboard, the menu's Discard opens the named confirmation with Cancel focused; Enter
/// on Cancel discards nothing, and focus comes back to the change row and stays there.
#[test]
fn the_menus_discard_confirms_and_cancel_returns_to_the_row() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	changed(
		&mut state,
		Vec::new(),
		vec![change("a.txt", ChangeKind::Modified)],
		&[],
	);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "a.txt");
	let row = ctx.memory(|m| m.focused());
	open_menu(&ctx, &mut state);
	tab_to(&ctx, &mut state, "Discard");
	frame(&ctx, &mut state, key(Key::Enter));
	let pending = state.pending_discard.as_ref().map(|p| p.tracked.clone());
	assert_eq!(pending, Some(vec!["a.txt".to_string()]));
	let shapes = frame(&ctx, &mut state, Vec::new());
	assert!(texts(&shapes).iter().any(|t| t == "Discard changes?"));
	frame(&ctx, &mut state, Vec::new());
	frame(&ctx, &mut state, key(Key::Enter));
	assert!(
		state.pending_discard.is_none(),
		"Enter on the focused Cancel closed it"
	);
	assert!(queued(&state).is_empty(), "Cancel discarded nothing");
	// egui drops focus for the one frame the closed dialog still counts as on top; the dialog
	// asks for it again the frame after, and it holds from then on.
	for _ in 0..3 {
		frame(&ctx, &mut state, Vec::new());
	}
	assert_eq!(
		ctx.memory(|m| m.focused()),
		row,
		"focus is back on the change row"
	);
}

/// A discard the plan refuses (a file added with intent) is not offered in the menu.
#[test]
fn a_refused_discard_is_not_offered() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	changed(
		&mut state,
		Vec::new(),
		vec![change("n.txt", ChangeKind::IntentToAdd)],
		&[],
	);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "n.txt");
	let menu = open_menu(&ctx, &mut state);
	assert!(menu.iter().any(|t| t == "Stage"), "{menu:?}");
	assert!(!menu.iter().any(|t| t == "Discard"), "{menu:?}");
}

/// conflict-stage-waits-for-markers: Stage is disabled with its reason while markers remain, and
/// enabled with a warning when repose could not check the file.
#[test]
fn a_conflicts_stage_waits_for_its_markers() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	changed(
		&mut state,
		Vec::new(),
		Vec::new(),
		&[("m.txt", MarkerCheck::Present)],
	);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "m.txt");
	open_menu(&ctx, &mut state);
	let at = item(&ctx, &mut state, "Stage");
	assert!(
		hover(&ctx, &mut state, at)
			.iter()
			.any(|t| t == MARKERS_PRESENT)
	);
	frame(&ctx, &mut state, click(at));
	assert!(queued(&state).is_empty(), "a disabled Stage queued a write");

	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	changed(
		&mut state,
		Vec::new(),
		Vec::new(),
		&[("u.bin", MarkerCheck::Unchecked)],
	);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "u.bin");
	open_menu(&ctx, &mut state);
	let at = item(&ctx, &mut state, "Stage");
	assert!(
		hover(&ctx, &mut state, at)
			.iter()
			.any(|t| t == MARKERS_UNCHECKED)
	);
	frame(&ctx, &mut state, click(at));
	let writes = queued(&state);
	assert!(
		matches!(writes.as_slice(), [WriteKind::Stage(p)] if p == &["u.bin"]),
		"an unchecked conflict still stages: {writes:?}"
	);
}

/// While a write runs, the menu's Stage is disabled with why, and Copy path still copies.
#[test]
fn a_running_write_disables_only_the_write_items() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let path = changed(
		&mut state,
		Vec::new(),
		vec![change("a.txt", ChangeKind::Modified)],
		&[],
	);
	let running = WriteRequest {
		repo: path.clone(),
		kind: WriteKind::Stage(vec!["other.txt".into()]),
		cancel: Cancel::new(),
	};
	state.writes.running.insert(path, running);
	frame(&ctx, &mut state, Vec::new());
	tab_to(&ctx, &mut state, "a.txt");
	open_menu(&ctx, &mut state);
	let at = item(&ctx, &mut state, "Stage");
	assert!(
		hover(&ctx, &mut state, at)
			.iter()
			.any(|t| t == WRITE_RUNNING)
	);
	let copy = item(&ctx, &mut state, "Copy path");
	let out = run(&ctx, &mut state, screen_input(click(copy)));
	let copied = out.platform_output.commands;
	assert!(
		copied
			.iter()
			.any(|c| matches!(c, OutputCommand::CopyText(t) if t.ends_with("a.txt"))),
		"Copy path still copies: {copied:?}"
	);
	// The menu closed with the copy; open it again on the row and press the disabled Stage.
	let shapes = frame(&ctx, &mut state, Vec::new());
	let row = text_at(&shapes, "a.txt").unwrap_or_else(|| panic!("{:?}", texts(&shapes)));
	frame(&ctx, &mut state, secondary_click(row));
	let at = item(&ctx, &mut state, "Stage");
	frame(&ctx, &mut state, click(at));
	assert_eq!(
		queued(&state).len(),
		1,
		"the disabled Stage queued nothing more"
	);
}
