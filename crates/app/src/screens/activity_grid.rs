//! The Activity screen's grid (activity-screen clauses 4, 6 and 7): one row per repository, its
//! name then one cell per day in five steps from the panel colour to the accent (activity.rs
//! draws the legend under it). The grid is one Tab stop: arrow keys move the focus between the row
//! names and the cells (Home and End to a row's first and last day), and Enter or a click on a name
//! or a cell opens that repository's History. Every name and cell is its own node in the
//! accessibility tree, named as its tooltip reads (Roger 5Q-2 on 4051085), without adding a Tab
//! stop. A row's second line, cell names, key moves and pills are in activity_grid_row.rs.

use eframe::egui::{
	self, FontFamily, FontId, Key, PointerButton, Rect, RichText, Role, Sense, Stroke, StrokeKind,
	Ui, pos2, vec2,
};
use repose_core::git::activity::MAX_WALK;

use super::activity::GridRow;
use super::activity_glyphs::{Glyphs, paint_cell, seed, step_colour};
use super::activity_grid_row::{
	badges, describe_cell, move_cell, name_line, note_line, open_history, truncated_note,
};
use super::{a11y, count_label, focus_scroll};
use crate::state::AppState;
use crate::state::activity::{DAYS, day_label, step};
use crate::theme::*;

const ROW_HEIGHT: f32 = 40.0;
const HEADER_HEIGHT: f32 = 20.0;

/// How far the focus ring reaches outside its name or cell: a 1-point gap and its 2-point stroke.
const RING: f32 = 3.0;

/// A place in the grid: the row, and the day, or None for the row's name.
type Spot = (usize, Option<usize>);

/// The width each day would like at least; the name column gives way before the days go below it.
const MIN_DAY: f32 = 8.0;

/// The name column's narrowest preferred width; below it the rows leave their pills out.
const MIN_NAME_FOR_PILLS: f32 = 160.0;

/// The name column's width for a grid `width` points wide: 30% of it, between 160 and 230 points,
/// while that leaves each day at least MIN_DAY. Below that the name column gives way, down to 30%
/// of the grid, and only then do the days narrow further. The days share the rest, so all 30
/// always fit and today is never cut off (clause 8; at 150% scale on a 150% display a 1440x900
/// window leaves a grid of about 296 points, where a 160-point column left each day 4.5).
fn name_width(width: f32) -> f32 {
	let preferred = (width * 0.3).clamp(160.0, 230.0);
	let room = width - DAYS as f32 * MIN_DAY;
	preferred.min(room.max(width * 0.3))
}

/// The gap on each side of a day cell: 2 points, or less on narrow days, so a cell keeps room for
/// its marks inside it (clause 19).
fn cell_inset(cell: f32) -> f32 {
	(cell * 0.15).min(2.0)
}

/// Every how many days a label is drawn above the grid, so neighbouring labels never touch.
fn label_step(painter: &egui::Painter, font: &FontId, days: &[(String, u32)], cell: f32) -> usize {
	let widest = days
		.iter()
		.map(|(_, day)| {
			let day = day.to_string();
			painter
				.layout_no_wrap(day, font.clone(), MUTED.get())
				.size()
				.x
		})
		.fold(0.0, f32::max);
	((widest + 4.0) / cell).ceil().max(1.0) as usize
}

pub(super) fn grid(
	ui: &mut Ui,
	state: &mut AppState,
	rows: &[GridRow],
	today: Option<i64>,
	glyphs: Option<&Glyphs>,
	folded: bool,
) {
	let width = ui.available_width();
	let name_w = name_width(width);
	let cell = (width - name_w) / DAYS as f32;
	let height = HEADER_HEIGHT + ROW_HEIGHT * rows.len().max(1) as f32;
	let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
	// One widget, so one Tab stop; its id is kept so focus can be given to it directly.
	let id = ui.make_persistent_id("activity-grid");
	state.activity.grid_id = Some(id);
	let response = ui.interact(rect, id, Sense::click());
	let painter = ui.painter_at(rect);
	let font = FontId::new(TEXT_SMALL, FontFamily::Proportional);
	// No day numbers until the local date is known (every row then counts as reading).
	let (shown_days, today) = today.map_or((0, 0), |t| (DAYS, t));
	// Today's label is always drawn, kept inside the grid's right edge, which clips it; counting
	// back from it, every step-th day, skipping one that would touch the label after it (clause 2).
	// Each day's name and day of the month once per frame, for the header and every cell's name
	// (audit-performance-1795318837).
	let days: Vec<(String, u32)> = (0..DAYS).map(|d| day_label(d, today)).collect();
	let every = label_step(&painter, &font, &days, cell);
	let mut next_left = f32::INFINITY;
	for d in (0..shown_days)
		.rev()
		.filter(|d| (DAYS - 1 - d).is_multiple_of(every))
	{
		let day = days[d].1.to_string();
		let galley = painter.layout_no_wrap(day, font.clone(), MUTED.get());
		let half = galley.size().x / 2.0;
		let centre = (rect.left() + name_w + cell * (d as f32 + 0.5)).min(rect.right() - half);
		if centre + half + 4.0 > next_left {
			continue;
		}
		next_left = centre - half;
		let top = rect.top() + 8.0 - galley.size().y / 2.0;
		painter.galley(pos2(next_left, top), galley, MUTED.get());
	}
	if rows.is_empty() {
		// Only rows that match can fold, so with no repository listed the first sentence wins.
		let msg = if state.repos.is_empty() {
			"No repositories listed yet."
		} else if folded {
			"Quiet repositories are folded."
		} else {
			"No repository matches."
		};
		let at = pos2(rect.left(), rect.top() + HEADER_HEIGHT + 12.0);
		painter.text(at, egui::Align2::LEFT_CENTER, msg, font, MUTED.get());
		// Still one Tab stop: it carries the sentence as its name and shows focus as a focused cell
		// does, drawn inside because this painter is clipped to the grid (audit-frontend-1795315864).
		a11y::control(&response, Role::Grid, None, msg);
		if response.has_focus() {
			let ring = Stroke::new(2.0, ACCENT.get());
			painter.rect_stroke(rect, RADIUS, ring, StrokeKind::Inside);
		}
		return;
	}
	let focused = response.has_focus();
	if focused {
		// The list reads this next frame and leaves its selection alone, as for a Branches row;
		// otherwise an arrow here would also move the repository selection and leave Activity.
		state.rows_focus = true;
		let filter = egui::EventFilter {
			horizontal_arrows: true,
			vertical_arrows: true,
			..Default::default()
		};
		ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
		move_cell(ui, state, rows.len());
	}
	let (fr, fd) = state.activity.cell;
	let fr = fr.min(rows.len() - 1);
	let describe = |(i, d): Spot| match d {
		Some(d) => describe_cell(&rows[i], &days[d].0, d),
		None if rows[i].truncated => {
			let name = rows[i].repo.accessible_name();
			format!("{name}, {}, open History", truncated_note())
		}
		None => format!("{}, open History", rows[i].repo.accessible_name()),
	};
	// The focus ring lies 3 points outside its cell, so past the grid's own edges on a row's name,
	// today and the last row. It is cut only where the list scrolls, with that room at the sides.
	let ring_painter = ui
		.painter()
		.with_clip_rect(ui.clip_rect().expand2(vec2(RING, 0.0)));
	let pointer = response.hover_pos();
	let mut hovered = None;
	let mut spot = |ui: &Ui, area: Rect, at: Spot, role: Role| {
		if focused && (fr, fd) == at {
			let ring = Stroke::new(2.0, ACCENT.get());
			ring_painter.rect_stroke(area.expand(1.0), RADIUS, ring, StrokeKind::Outside);
			// The grid is one Tab stop, so its list scrolls to the cell, ring included.
			focus_scroll::focus_part(ui.ctx(), id, at, area.expand(RING));
		}
		if pointer.is_some_and(|p| area.contains(p)) {
			hovered = Some(at);
		}
		let node = ui.interact(area, id.with(at), Sense::hover());
		a11y::text(ui, node.id, area, role, &describe(at));
	};
	// A long name or note stops at the name column instead of running under the cells; the row's
	// tooltip and accessible name carry it whole.
	let column = Rect::from_min_max(rect.min, pos2(rect.left() + name_w - 4.0, rect.bottom()));
	let names = painter.with_clip_rect(column);
	// The pills need a name column that has not given way; narrower, the list beside the grid and
	// the cards above it still carry those counts, and the name keeps the room.
	let pills = name_w >= MIN_NAME_FOR_PILLS;
	for (i, r) in rows.iter().enumerate() {
		let top = rect.top() + HEADER_HEIGHT + ROW_HEIGHT * i as f32;
		let text_right = if pills {
			badges(
				&painter,
				r.repo.status.as_ref(),
				column.right() - 4.0,
				top + 20.0,
			) - 4.0
		} else {
			column.right()
		};
		let mono = FontId::new(TEXT_ROW_NAME, FontFamily::Monospace);
		let name_at = pos2(rect.left(), top + 12.0);
		name_line(&names, name_at, text_right, &r.repo.name, &mono);
		let status = if r.failed {
			Some("could not read".to_string())
		} else if r.truncated {
			Some(format!("newest {MAX_WALK} only"))
		} else {
			None
		};
		let note_at = pos2(rect.left(), top + 28.0);
		note_line(
			&names,
			note_at,
			text_right,
			&r.repo.branch_line,
			status,
			&font,
		);
		let name_rect = Rect::from_min_size(
			pos2(rect.left(), top + 2.0),
			vec2(name_w - 4.0, ROW_HEIGHT - 4.0),
		);
		spot(ui, name_rect, (i, None), Role::RowHeader);
		let inset = cell_inset(cell);
		for d in 0..DAYS {
			let cell_rect = Rect::from_min_size(
				pos2(rect.left() + name_w + cell * d as f32 + inset, top + 6.0),
				vec2(cell - 2.0 * inset, ROW_HEIGHT - 12.0),
			);
			let level = r.counts.map(|c| step(c[d]));
			let fill = level.map_or(BG_PANEL.get(), step_colour);
			// A failed row ends on plain boxes; every other row holds its glyphs until all land.
			let at = (seed(&r.repo.path), i, d);
			paint_cell(
				&painter,
				cell_rect,
				glyphs.filter(|_| !r.failed),
				at,
				fill,
				level,
			);
			spot(ui, cell_rect, (i, Some(d)), Role::Cell);
		}
	}
	a11y::control(&response, Role::Grid, None, &describe((fr, fd)));
	if let Some(at) = hovered {
		response.clone().on_hover_text(describe(at));
		if response.clicked_by(PointerButton::Primary) {
			state.activity.cell = at;
			open_history(state, &rows[at.0].repo.path);
		}
	}
	// egui counts Enter as a click, too; it means the focused row, wherever the pointer rests.
	if focused && ui.input(|i| i.key_pressed(Key::Enter)) {
		open_history(state, &rows[fr].repo.path);
	}
}

/// The closing row for the repositories with no commit in the grid's days: activating it opens
/// them as grid rows above it, with their cells and History action (Roger 5Q-1 on 4051085), and
/// activating it again folds them.
pub(super) fn quiet_row(ui: &mut Ui, state: &mut AppState, count: usize) {
	let open = state.activity.quiet_open;
	let arrow = if open { "▾" } else { "▸" };
	let quiet = count_label(count, "quiet repository", "quiet repositories");
	let button = egui::Button::new(RichText::new(format!("{arrow} {quiet}")).color(MUTED));
	if ui.add(button.frame(false)).clicked() {
		state.activity.quiet_open = !open;
	}
}
