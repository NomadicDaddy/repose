//! One file row of the Changes view: its name and folder cut to fit, the kind letter, the path
//! tooltip, the click that opens its diff, the context menu and the hover actions. Split from
//! changes.rs as a child module, like change_actions.rs, so Group and GroupCtx stay private to
//! the view (audit-reorg-1795321080).

use eframe::egui::{self, Align2, FontFamily, FontId, Sense, Ui, pos2, vec2};
use repose_core::model::{ChangeKind, DiffSource, FileChange};

use super::actions::{RowWrite, change_items, discard_request, hover_actions};
use super::{ACTIONS_LEFT, Group, GroupCtx};
use crate::screens::row::{fit, frame};
use crate::screens::{a11y, change_kind_colour, menu};
use crate::state::{AppState, OpenDiff};
use crate::theme::*;

pub(super) fn file_row(ui: &mut Ui, state: &mut AppState, g: &GroupCtx<'_>, file: &FileChange) {
	let selected = state.selected_file.as_deref() == Some(file.path.as_str());
	let (rect, response) = ui.allocate_exact_size(
		vec2(ui.available_width(), CHANGE_ROW_HEIGHT),
		Sense::click(),
	);
	// The row's own buttons cover it, so `hovered()` goes false under them and the actions would
	// vanish every other frame; the pointer being in the row is what keeps them drawn.
	let pointer_in = ui.rect_contains_pointer(rect);
	let painter = ui.painter_at(rect);
	let fill = if selected {
		Some(ACCENT_BG)
	} else if pointer_in {
		Some(BG_HOVER)
	} else {
		None
	};
	let line = selected.then_some(ACCENT_LINE);
	// The row's actions show while the pointer is in it or it is selected.
	let actions_shown = pointer_in || selected;
	frame(&painter, rect, RADIUS, fill, line, response.has_focus());
	let x = rect.left() + 8.0;
	let name_font = FontId::new(TEXT_BASE, FontFamily::Proportional);
	let name_color = if file.kind == ChangeKind::Deleted {
		MUTED
	} else {
		TEXT
	};
	// The name and the folder stop short of the kind letter's slot, or of the actions area while
	// the actions show (the pointer is in the row or it is selected), and are cut with an
	// ellipsis, as repository rows and commit subjects are; the tooltip carries the full path
	// (audit-web-design-guidelines-1794001253, row clipping; Roger on 78779f5).
	let text_right = if actions_shown {
		rect.right() - ACTIONS_LEFT - 6.0
	} else {
		rect.right() - 30.0
	};
	let name = fit(
		&painter,
		file.file_name(),
		name_font,
		name_color,
		(text_right - x).max(0.0),
	);
	let name_width = name.size().x;
	painter.galley(
		pos2(x, rect.center().y - name.size().y / 2.0),
		name,
		name_color.get(),
	);
	if file.kind == ChangeKind::Deleted {
		let y = rect.center().y;
		painter.line_segment(
			[pos2(x, y), pos2(x + name_width, y)],
			egui::Stroke::new(1.0, MUTED),
		);
	}
	let folder = match &file.from {
		Some(from) => format!("{}  ←  {from}", file.folder()),
		None => file.folder().to_string(),
	};
	let folder_x = x + name_width + 10.0;
	let folder = fit(
		&painter,
		&folder,
		FontId::new(TEXT_SMALL, FontFamily::Proportional),
		MUTED,
		(text_right - folder_x).max(0.0),
	);
	painter.galley(
		pos2(folder_x, rect.center().y - folder.size().y / 2.0),
		folder,
		MUTED.get(),
	);
	painter.text(
		pos2(rect.right() - 10.0, rect.center().y),
		Align2::RIGHT_CENTER,
		file.kind.letter(),
		FontId::new(TEXT_BASE, FontFamily::Monospace),
		change_kind_colour(file.kind).get(),
	);
	let tooltip = match &file.from {
		Some(from) => format!("{}\nrenamed from {from}", file.path),
		None => file.path.clone(),
	};
	// Over the actions the row's path tooltip stays away, so a disabled action's own reason shows
	// (a disabled button lets the hover through to the row; conflict-stage-waits-for-markers).
	let over_actions = actions_shown
		&& ui
			.ctx()
			.pointer_hover_pos()
			.is_some_and(|p| p.x >= rect.right() - ACTIONS_LEFT);
	let response = if over_actions {
		response
	} else {
		response.on_hover_text(tooltip)
	};
	a11y::control(
		&response,
		egui::Role::Button,
		Some(selected),
		&a11y::change_name(file),
	);
	if response.clicked() {
		state.selected_file = Some(file.path.clone());
		let source = match g.which {
			Group::Staged => DiffSource::Staged,
			Group::Working | Group::Conflicts => DiffSource::Working,
		};
		let mut paths = vec![file.path.clone()];
		if let Some(from) = &file.from {
			paths.push(from.clone());
		}
		let ctx = ui.ctx().clone();
		state.open_diff(
			OpenDiff {
				repo: g.repo.path.clone(),
				source,
				paths,
				display: file.path.clone(),
			},
			&ctx,
		);
	}
	let mut action = None;
	let mut write = None;
	let absent = (file.kind == ChangeKind::Deleted)
		.then_some("Deleted in the working tree; there is no file to open");
	menu::row_menu(ui, &response, selected, |ui| {
		write = change_items(ui, g, file);
		ui.separator();
		action = menu::file_items(ui, &g.repo.path, &file.path, None, absent);
	});
	if let Some(a) = action {
		let ctx = ui.ctx().clone();
		menu::perform(a, state, g.platform, &ctx);
	}
	match write {
		Some(RowWrite::Write(kind)) => {
			let ctx = ui.ctx().clone();
			state.request_write(g.repo.path.clone(), kind, &ctx);
		}
		// The chosen item is gone with its menu, so the row is where focus comes back after the
		// confirmation, Cancel included.
		Some(RowWrite::Discard) => state.pending_discard = discard_request(g, file, response.id),
		None => {}
	}
	if actions_shown {
		hover_actions(ui, state, g, file, rect);
	}
}
