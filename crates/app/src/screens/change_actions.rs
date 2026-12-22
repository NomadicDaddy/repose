//! A change row's actions. The hover buttons, drawn while the pointer is in the row, stage or
//! unstage, discard (through the confirmation) and open, each queued as a write or run on a
//! thread. The row's menu offers the same stage, unstage and discard, so the Menu key reaches them
//! from the keyboard (audit-web-design-guidelines-1795327983). Both take their choices from the
//! helpers here, so the two cannot disagree.

use std::path::Path;

use eframe::egui::{self, Ui, pos2};
use repose_core::model::{DiscardPlan, FileChange, MarkerCheck};

use super::{Group, GroupCtx};
use crate::screens::menu;
use crate::state::{AppState, PendingDiscard, WriteKind};

/// How far from the row's right edge the actions area starts; the row's text stops short of it
/// whenever the actions show.
pub(crate) const ACTIONS_LEFT: f32 = 260.0;

/// Stage's hover text while a conflicted file still holds conflict markers.
pub(crate) const MARKERS_PRESENT: &str =
	"Conflict markers remain. Use Open to resolve them in your editor first, then stage it.";
/// Stage's hover text when repose could not read the conflicted file (binary, missing, locked).
pub(crate) const MARKERS_UNCHECKED: &str =
	"repose could not check this file for conflict markers. Stage it only once it is resolved.";
/// Why the menu's stage, unstage and discard are disabled while a write for the repository is
/// running or waiting.
pub(crate) const WRITE_RUNNING: &str = "A git write is running for this repository.";

/// What the row menu's stage, unstage or discard chose.
pub(super) enum RowWrite {
	Write(WriteKind),
	Discard,
}

/// The row's Stage, or Unstage on a staged row, with the write for its one path.
fn stage_action(g: &GroupCtx<'_>, file: &FileChange) -> (&'static str, WriteKind) {
	match g.which {
		Group::Staged => ("Unstage", WriteKind::Unstage(vec![file.path.clone()])),
		Group::Working | Group::Conflicts => ("Stage", WriteKind::Stage(vec![file.path.clone()])),
	}
}

/// A conflicted row's marker check, and None on any other row. A conflicted file stages only once
/// its markers are gone, or when repose cannot read it, so a binary conflict can still be resolved
/// (conflict-stage-waits-for-markers, Phillip #53130).
fn markers(g: &GroupCtx<'_>, file: &FileChange) -> Option<MarkerCheck> {
	(g.which == Group::Conflicts).then(|| {
		g.repo
			.changes
			.as_ref()
			.map_or(MarkerCheck::Unchecked, |c| c.marker_check(&file.path))
	})
}

/// The confirmation for discarding this row's file, coming back to `return_focus` when it closes;
/// None when the file's discard plan is Refused.
pub(super) fn discard_request(
	g: &GroupCtx<'_>,
	file: &FileChange,
	return_focus: egui::Id,
) -> Option<PendingDiscard> {
	let (tracked, untracked) = match file.discard_plan() {
		DiscardPlan::Remove => (Vec::new(), vec![file.path.clone()]),
		DiscardPlan::Restore => (vec![file.path.clone()], Vec::new()),
		DiscardPlan::Refused(_) => return None,
	};
	Some(PendingDiscard {
		repo: g.repo.path.clone(),
		tracked,
		untracked,
		return_focus: Some(return_focus),
		focus_cancel: true,
	})
}

/// The row menu's Stage or Unstage, and Discard on a working row whose plan is not Refused. While
/// a write is running only these are disabled; the menu's open and copy items stay as they are.
pub(super) fn change_items(ui: &mut Ui, g: &GroupCtx<'_>, file: &FileChange) -> Option<RowWrite> {
	let (label, kind) = stage_action(g, file);
	let markers = markers(g, file);
	let discards =
		g.which == Group::Working && !matches!(file.discard_plan(), DiscardPlan::Refused(_));
	if !g.enabled {
		menu::disabled(ui, label, WRITE_RUNNING);
		if discards {
			menu::disabled(ui, "Discard", WRITE_RUNNING);
		}
		return None;
	}
	if markers == Some(MarkerCheck::Present) {
		menu::disabled(ui, label, MARKERS_PRESENT);
	} else {
		let stage = ui.button(label);
		let stage = if markers == Some(MarkerCheck::Unchecked) {
			stage.on_hover_text(MARKERS_UNCHECKED)
		} else {
			stage
		};
		if stage.clicked() {
			ui.close();
			return Some(RowWrite::Write(kind));
		}
	}
	if discards && menu::item(ui, "Discard") {
		return Some(RowWrite::Discard);
	}
	None
}

pub(super) fn hover_actions(
	ui: &mut Ui,
	state: &mut AppState,
	g: &GroupCtx<'_>,
	file: &FileChange,
	rect: egui::Rect,
) {
	let area = egui::Rect::from_min_max(
		pos2(rect.right() - ACTIONS_LEFT, rect.top()),
		pos2(rect.right() - 28.0, rect.bottom()),
	);
	let mut child = ui.new_child(
		egui::UiBuilder::new()
			.max_rect(area)
			.layout(egui::Layout::right_to_left(egui::Align::Center)),
	);
	let ctx = child.ctx().clone();
	let (action, kind) = stage_action(g, file);
	let markers = markers(g, file);
	let stage_allowed = markers != Some(MarkerCheck::Present);
	let button = child.add_enabled(
		g.enabled && stage_allowed,
		egui::Button::new(action).small(),
	);
	let button = match markers {
		Some(MarkerCheck::Present) => button.on_disabled_hover_text(MARKERS_PRESENT),
		Some(MarkerCheck::Unchecked) => button.on_hover_text(MARKERS_UNCHECKED),
		_ => button,
	};
	if button.clicked() {
		state.request_write(g.repo.path.clone(), kind, &ctx);
	}
	if g.which == Group::Working {
		let plan = file.discard_plan();
		let allowed = !matches!(plan, DiscardPlan::Refused(_));
		let button = child.add_enabled(g.enabled && allowed, egui::Button::new("Discard").small());
		let button = match plan {
			DiscardPlan::Refused(reason) => button.on_disabled_hover_text(reason),
			_ => button,
		};
		if button.clicked() {
			// The clicked Discard is the control to come back to, whatever held focus
			// (stage-and-commit; Roger 5Q-1 on bf3df80).
			state.pending_discard = discard_request(g, file, button.id);
		}
	}
	if child.add(egui::Button::new("Open").small()).clicked() {
		let full: &Path = &crate::platform::git_worktree_path(&g.repo.path, &file.path);
		// A failure is named under the repository header, as from the row menu.
		state.notice = g.platform.reveal_file(full).err();
	}
}
