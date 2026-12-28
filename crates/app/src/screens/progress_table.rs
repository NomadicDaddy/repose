//! The Progress table (progress-table-and-zoom clauses 2, 3 and 5): every repository's version, lines
//! of code, growth, commits and last version, each a column that sorts both ways, and a small line
//! of its code. The rows are one Tab stop; Enter or a click opens the repository's History.

use std::cmp::Ordering;

use eframe::egui::{
	self, Align2, FontFamily, FontId, Key, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind, Ui,
	pos2, vec2,
};

use super::activity_grid_row::{name_line, open_history};
use super::progress_chart::lock_arrows;
use super::progress_facts::{since_version, table_cells};
use super::{a11y, focus_scroll};
use crate::state::AppState;
use crate::state::progress_lane::{Column, Lane};
use crate::theme::*;

const HEAD: f32 = 28.0;
const ROW: f32 = 30.0;
/// The small line's width with the room before it, and the width of the table that has it.
const LINE: f32 = 100.0;
const WIDE: f32 = 640.0;

/// The columns with their titles and widths; the name takes what is left. The least important go
/// first where there is no room.
fn columns(width: f32) -> Vec<(Column, &'static str, f32)> {
	let mut all = vec![
		(Column::Name, "Repository", 0.0),
		(Column::Version, "Version", 72.0),
		(Column::Lines, "Lines", 68.0),
		(Column::Growth, "Growth", 128.0),
		(Column::Commits, "Commits", 72.0),
		(Column::Since, "Last version", 96.0),
	];
	for (least, column) in [(560.0, Column::Since), (450.0, Column::Version)] {
		if width < least {
			all.retain(|(c, _, _)| *c != column);
		}
	}
	let line = if width >= WIDE { LINE } else { 0.0 };
	let others: f32 = all.iter().map(|(_, _, w)| w).sum();
	all[0].2 = width - others - line;
	all
}

pub(super) fn show(ui: &mut Ui, state: &mut AppState, lanes: &[Lane]) {
	let today = state.today();
	let width = ui.available_width();
	let columns = columns(width);
	head(ui, state, &columns, width);
	let (column, descending) = state.progress.table_sort;
	let mut rows: Vec<&Lane> = lanes.iter().collect();
	rows.sort_by(|a, b| {
		let order = compare(column, a, b);
		if descending { order.reverse() } else { order }
	});
	// What isn't known stands last, whichever way the column is sorted.
	rows.sort_by_key(|l| !known(column, l));
	body(ui, state, &rows, &columns, today);
}

fn known(column: Column, lane: &Lane) -> bool {
	match column {
		Column::Name => true,
		Column::Version | Column::Since => !lane.releases.is_empty(),
		Column::Lines | Column::Growth => lane.lines.is_some(),
		Column::Commits => lane.read == Some(Ok(())),
	}
}

fn compare(column: Column, a: &Lane, b: &Lane) -> Ordering {
	let last = |l: &Lane| l.releases.last().copied();
	let lines = |l: &Lane| l.lines.as_ref().map(|l| (l.today, l.growth()));
	match column {
		Column::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
		Column::Version => last(a).map(|r| r.version).cmp(&last(b).map(|r| r.version)),
		// The most days ago is the largest.
		Column::Since => last(b).map(|r| r.day).cmp(&last(a).map(|r| r.day)),
		Column::Lines => lines(a).map(|l| l.0).cmp(&lines(b).map(|l| l.0)),
		Column::Growth => lines(a).map(|l| l.1).cmp(&lines(b).map(|l| l.1)),
		Column::Commits => a.commits().cmp(&b.commits()),
	}
}

/// The titles, each a button: the first press sorts by it, names upwards and numbers downwards,
/// the next turns it round.
fn head(ui: &mut Ui, state: &mut AppState, columns: &[(Column, &'static str, f32)], width: f32) {
	let (rect, _) = ui.allocate_exact_size(vec2(width, HEAD), Sense::hover());
	let mut left = rect.left();
	for (column, title, width) in columns {
		let cell = Rect::from_min_size(pos2(left, rect.top()), vec2(*width, HEAD));
		left += width;
		let response = ui.interact(
			cell,
			ui.scope_id().with(("progress-table", title)),
			Sense::click(),
		);
		let (sorted, descending) = state.progress.table_sort;
		let on = sorted == *column;
		let (sign, order) = match (on, descending) {
			(false, _) => ("", ""),
			(true, true) => (" ▾", ", sorted, highest first"),
			(true, false) => (" ▴", ", sorted, lowest first"),
		};
		let colour = if on || response.hovered() {
			TEXT_BRIGHT
		} else {
			MUTED
		};
		let (at, align) = anchor(cell, *column);
		let font = FontId::proportional(TEXT_META);
		let text = format!("{title}{sign}");
		ui.painter().text(at, align, text, font, colour.get());
		if response.has_focus() {
			let ring = Stroke::new(1.0, ACCENT.get());
			ui.painter()
				.rect_stroke(cell, RADIUS, ring, StrokeKind::Inside);
		}
		let name = format!("Sort by {title}{order}");
		a11y::control(&response, Role::Button, Some(on), &name);
		if response.clicked() {
			let first = *column != Column::Name;
			state.progress.table_sort = (*column, if on { !descending } else { first });
		}
	}
	ui.painter().hline(
		rect.x_range(),
		rect.bottom() - 0.5,
		Stroke::new(1.0, LINE_STRONG.get()),
	);
}

/// Where a cell's text stands: names and versions at the left, numbers at the right.
fn anchor(cell: Rect, column: Column) -> (Pos2, Align2) {
	match column {
		Column::Name | Column::Version => {
			let at = pos2(cell.left() + 4.0, cell.center().y);
			(at, Align2::LEFT_CENTER)
		}
		_ => {
			let at = pos2(cell.right() - 8.0, cell.center().y);
			(at, Align2::RIGHT_CENTER)
		}
	}
}

fn body(
	ui: &mut Ui,
	state: &mut AppState,
	rows: &[&Lane],
	columns: &[(Column, &'static str, f32)],
	today: i64,
) {
	let size = vec2(ui.available_width(), ROW * rows.len() as f32);
	let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
	let id = ui.make_persistent_id("progress-table-rows");
	let response = ui.interact(rect, id, Sense::click());
	let row_rect = |i: usize| {
		let top = rect.top() + ROW * i as f32;
		Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), ROW))
	};
	let last = rows.len() - 1;
	state.progress.row = state.progress.row.min(last);
	let focused = response.has_focus();
	if focused {
		state.rows_focus = true;
		lock_arrows(ui, &response);
		let row = &mut state.progress.row;
		ui.input(|i| {
			if i.key_pressed(Key::ArrowUp) {
				*row = row.saturating_sub(1);
			}
			if i.key_pressed(Key::ArrowDown) {
				*row = (*row + 1).min(last);
			}
			if i.key_pressed(Key::Home) {
				*row = 0;
			}
			if i.key_pressed(Key::End) {
				*row = last;
			}
		});
		focus_scroll::focus_part(ui.ctx(), id, (*row, None), row_rect(*row));
	}
	let row = state.progress.row;
	let place = response
		.hover_pos()
		.or(response.interact_pointer_pos())
		.map(|p| ((p.y - rect.top()) / ROW) as usize);
	let pointed = place.filter(|i| *i <= last);
	let clip = ui.clip_rect();
	for (i, lane) in rows.iter().enumerate() {
		let area = row_rect(i);
		let named = ui.interact(area, id.with(i), Sense::hover());
		a11y::text(ui, named.id, area, Role::Row, &spoken(lane, today));
		if !area.intersects(clip) {
			continue;
		}
		let painter = ui.painter_at(area);
		if pointed == Some(i) {
			painter.rect_filled(area, 0.0, BG_HOVER.get());
		}
		paint_row(&painter, area, lane, columns, today);
		if focused && i == row {
			let ring = Stroke::new(2.0, ACCENT.get());
			painter.rect_stroke(area, RADIUS, ring, StrokeKind::Inside);
		}
	}
	a11y::control(&response, Role::Grid, None, &spoken(rows[row], today));
	if response.clicked()
		&& let Some(i) = pointed
	{
		open_history(state, &rows[i].path);
	} else if focused && ui.input(|i| i.key_pressed(Key::Enter)) {
		open_history(state, &rows[row].path);
	}
}

/// A row in words.
fn spoken(lane: &Lane, today: i64) -> String {
	let since = since_version(lane, today);
	let mut words = vec![lane.name.clone()];
	words.extend(table_cells(lane, today).into_iter().map(|(_, text)| text));
	words.retain(|w| !w.is_empty() && *w != since);
	words.push(match lane.releases.last() {
		Some(_) => format!("last version {since} ago"),
		None => since,
	});
	words.join(", ")
}

fn paint_row(
	painter: &egui::Painter,
	area: Rect,
	lane: &Lane,
	columns: &[(Column, &'static str, f32)],
	today: i64,
) {
	let font = FontId::proportional(TEXT_BASE);
	let mono = FontId::new(TEXT_BASE, FontFamily::Monospace);
	let cells = table_cells(lane, today);
	let mut left = area.left();
	for (column, _, width) in columns {
		let cell = Rect::from_min_size(pos2(left, area.top()), vec2(*width, ROW));
		left += width;
		let (at, align) = anchor(cell, *column);
		if *column == Column::Name {
			name_line(painter, at, cell.right() - 8.0, &lane.name, &mono);
		} else if let Some((_, text)) = cells.iter().find(|(c, _)| c == column) {
			painter.text(at, align, text, font.clone(), TEXT.get());
		}
	}
	if area.right() - left > 1.0
		&& let Some(lines) = &lane.lines
	{
		let most = lines.weeks.iter().copied().max().unwrap_or(0).max(1) as f32;
		let step = (LINE - 16.0) / (lines.weeks.len().max(2) - 1) as f32;
		let point = |(i, n): (usize, &i64)| {
			let y = area.bottom() - 7.0 - (*n).max(0) as f32 / most * (ROW - 14.0);
			pos2(left + 8.0 + step * i as f32, y)
		};
		let points = lines.weeks.iter().enumerate().map(point).collect();
		painter.add(Shape::line(points, Stroke::new(1.5, ACCENT.get())));
	}
	painter.hline(
		area.x_range(),
		area.bottom() - 0.5,
		Stroke::new(1.0, LINE_SOFT.get()),
	);
}
