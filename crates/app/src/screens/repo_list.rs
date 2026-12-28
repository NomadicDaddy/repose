//! The left pane: Repositories title, Refresh, Find a repository, the rows, and the status line.
//! Its keys are read in repo_list_keys.rs.

use std::path::PathBuf;

use eframe::egui::{self, Key, RichText, Ui};
use repose_core::model::RepoSummary;

use super::repo_list_keys::keyboard;
use super::status_line::status_line;
use super::{a11y, focus_scroll, menu, row};
use crate::platform::Platform;
use crate::state::{AppState, find};
use crate::theme::*;

pub fn show(root: &mut Ui, state: &mut AppState, platform: &dyn Platform) {
	let ctx = root.ctx().clone();
	keyboard(&ctx, state, platform);
	egui::Panel::left("repositories")
		.exact_size(SIDEBAR_WIDTH)
		.resizable(false)
		.frame(egui::Frame::new().fill(BG_PANEL.get()).inner_margin(10.0))
		.show(root, |ui| {
			header(ui, state);
			ui.add_space(4.0);
			let count = state.repos.len();
			// With a filter typed, the top-level rows it leaves: a row stays when its own name or a
			// worktree's name matches, which is what visible_paths keeps.
			let matched = (!state.filter.trim().is_empty()).then(|| {
				let paths = state.visible_paths();
				state
					.repos
					.iter()
					.filter(|r| paths.contains(&r.path))
					.count()
			});
			let line = status_line(state, count, matched, true);
			let shown = ui.label(RichText::new(&line).size(TEXT_SMALL).color(MUTED));
			let quiet = &status_line(state, count, matched, false);
			a11y::live_beside(ui, shown.id.with("live"), shown.rect, quiet);
			ui.add_space(6.0);
			list(ui, state, platform);
		});
}

/// The title, then Refresh, Settings, Activity and Progress on their own row: the buttons beside the
/// title would not fit the 300 px sidebar (activity-screen clause 1, progress-screen clause 1).
fn header(ui: &mut Ui, state: &mut AppState) {
	ui.label(
		RichText::new("Repositories")
			.size(TEXT_TITLE)
			.color(TEXT_BRIGHT)
			.strong(),
	);
	ui.horizontal(|ui| {
		let ctx = ui.ctx().clone();
		if ui
			.add_enabled(!state.scanning, egui::Button::new("Refresh"))
			.clicked()
		{
			state.start_scan(&ctx);
		}
		if ui.button("Settings").clicked() {
			state.open_settings();
		}
		let activity = egui::Button::new("Activity").selected(state.activity.shown);
		if ui.add(activity).clicked() {
			state.show_activity(&ctx);
		}
		let progress = egui::Button::new("Progress").selected(state.progress.shown);
		if ui.add(progress).clicked() {
			state.show_progress(&ctx);
		}
	});
	let label = ui.label("Find a repository");
	let edit = egui::TextEdit::singleline(&mut state.filter)
		.hint_text("name or path…")
		.desired_width(f32::INFINITY);
	let response = ui
		.add(edit)
		.labelled_by(label.id)
		.accessible_name("Find a repository");
	if state.focus_filter {
		response.request_focus();
		state.focus_filter = false;
	}
	if response.has_focus() {
		state.text_focus = true;
	}
	// egui's text box answers Escape by giving focus up before this line runs, so on that frame
	// the box has lost focus rather than holding it; seen on screen 2026-11-02 (Escape left
	// the filter standing), covered by ui_filter_tests.rs.
	let cleared =
		(response.has_focus() || response.lost_focus()) && ui.input(|i| i.key_pressed(Key::Escape));
	if cleared {
		state.filter.clear();
	}
	if response.changed() || cleared {
		state.filter_changed();
	}
}

/// Where the list publishes its scroll area's id each frame, in test builds.
#[cfg(test)]
pub(crate) fn scroll_key() -> egui::Id {
	egui::Id::unique("repo-list-scroll")
}

fn list(ui: &mut Ui, state: &mut AppState, platform: &dyn Platform) {
	let paths = state.visible_paths();
	if paths.is_empty() && !state.filter.trim().is_empty() {
		ui.label(
			RichText::new(format!("No repositories match {}", state.filter.trim()))
				.color(MUTED)
				.size(TEXT_BASE),
		);
		return;
	}
	let mut ev = RowEvents::default();
	// The same eligibility as row_menu's, so a Menu press behind the discard modal starts no
	// origin read when the menu it would feed cannot open (Roger 5Q-1 on 8791260).
	let menu_key = ui.memory(|m| m.allows_interaction(ui.layer_id()))
		&& ui.input(|i| i.key_pressed(Key::Menu));
	let rows = egui::ScrollArea::vertical()
		.auto_shrink([false, false])
		.show(ui, |ui| {
			for repo in state.repos.iter().filter(|r| paths.contains(&r.path)) {
				// The chevron reads open whenever worktree rows are showing, whether the user
				// opened the row or the filter opened it to the matching ones; a click then
				// opens it fully or closes it (Phillip #31154).
				let expanded = repo.worktrees.iter().any(|w| paths.contains(&w.path));
				let parent = RowKind::Parent { expanded };
				row_events(ui, state, repo, parent, menu_key, &mut ev);
				for wt in repo.worktrees.iter().filter(|w| paths.contains(&w.path)) {
					row_events(ui, state, wt, RowKind::Worktree, menu_key, &mut ev);
				}
			}
			show_moved_row(ui, state, ev.reveal);
		});
	// The list's scroll state lives in egui memory under this id; test builds publish it so the UI
	// test refresh_preserves_selection can read the offset back (live-refresh clause 5).
	#[cfg(test)]
	ui.data_mut(|d| d.insert_temp(scroll_key(), rows.id));
	#[cfg(not(test))]
	let _ = rows;
	apply_events(ui, state, platform, &paths, ev);
}

/// Scrolls to the row that took focus, or else centres the selected row when it asked to be shown.
/// One arrow press can move both, and egui moves focus only as that frame ends, so with a widget
/// focused the selection's ask waits one frame to see whether a row takes focus.
fn show_moved_row(ui: &Ui, state: &mut AppState, selected: Option<egui::Rect>) {
	let focus_arrived = focus_scroll::reveal(ui, "repositories");
	let focus_may_move = ui.memory(|m| m.focused().is_some())
		&& ui.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown));
	if state.reveal_selected && !focus_arrived && focus_may_move {
		ui.ctx().request_repaint();
		return;
	}
	if let Some(rect) = selected.filter(|_| !focus_arrived) {
		ui.scroll_to_rect(rect, Some(egui::Align::Center));
	}
	// Spent whether or not a row answered; the next move asks again.
	state.reveal_selected = false;
}

/// After the rows are drawn: the chevron, click, origin read and menu action the rows recorded are
/// applied.
fn apply_events(
	ui: &Ui,
	state: &mut AppState,
	platform: &dyn Platform,
	paths: &[PathBuf],
	ev: RowEvents,
) {
	let RowEvents {
		clicked,
		toggled,
		wants_remote,
		action,
		..
	} = ev;
	// A click on the chevron closes a row whose worktrees are showing, whether the user or the
	// filter opened it, and opens a row whose are not; the entry overrides the filter from then
	// on, so the rows always change (Morticia L-6 on 4dc97d1).
	if let Some(p) = toggled {
		let showing = find(&state.repos, &p)
			.is_some_and(|r| r.worktrees.iter().any(|w| paths.contains(&w.path)));
		state.expanded.insert(p, !showing);
	}
	let ctx = ui.ctx().clone();
	if let Some(p) = clicked {
		state.ensure_remote(&p, &ctx);
		state.select(p);
	}
	if let Some(p) = wants_remote {
		state.ensure_remote(&p, &ctx);
	}
	if let Some(a) = action {
		menu::perform(a, state, platform, &ctx);
	}
}

/// What the rows asked for this frame, applied after the list is drawn.
#[derive(Default)]
struct RowEvents {
	clicked: Option<PathBuf>,
	toggled: Option<PathBuf>,
	/// A menu opening on a row asks for that repository's origin URL; it lands a frame later.
	wants_remote: Option<PathBuf>,
	action: Option<menu::Action>,
	/// The selected row's place, when the selection asks to be shown.
	reveal: Option<egui::Rect>,
}

/// A parent row, whose chevron shows its worktrees, or a worktree row indented under it.
#[derive(Clone, Copy)]
enum RowKind {
	Parent { expanded: bool },
	Worktree,
}

/// One row, parent or worktree: drawn, with its click, chevron, menu key and menu recorded in
/// `ev`, and its place when it is the selected row and the selection asks to be shown.
fn row_events(
	ui: &mut Ui,
	state: &AppState,
	repo: &RepoSummary,
	kind: RowKind,
	menu_key: bool,
	ev: &mut RowEvents,
) {
	let is_selected = state.selected.as_deref() == Some(repo.path.as_path());
	let (indent, expanded) = match kind {
		RowKind::Parent { expanded } => (0.0, expanded),
		RowKind::Worktree => (16.0, false),
	};
	// While Activity or Progress fills the pane no row is drawn selected, so the list never names a repository
	// the pane is not showing.
	let drawn_selected = is_selected && !state.activity.shown && !state.progress.shown;
	let out = row::draw(ui, state, repo, drawn_selected, indent, expanded);
	if is_selected && state.reveal_selected {
		ev.reveal = Some(out.response.rect);
	}
	if matches!(kind, RowKind::Parent { .. }) && out.chevron_clicked {
		ev.toggled = Some(repo.path.clone());
	} else if out.response.clicked() {
		ev.clicked = Some(repo.path.clone());
	}
	if out.response.secondary_clicked() || ((is_selected || out.response.has_focus()) && menu_key) {
		ev.wants_remote = Some(repo.path.clone());
	}
	menu::row_menu(ui, &out.response, is_selected, |ui| {
		ev.action = menu::repo_items(ui, &repo.path, state);
	});
}
