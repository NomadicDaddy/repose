//! What a Progress lane and the time axis over the lanes look like (progress-screen clauses 4 and 7);
//! progress_lanes.rs lays them out and answers the pointer and the keyboard.

use eframe::egui::{
	self, Align2, FontFamily, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui,
	pos2, vec2,
};

use super::activity_grid_row::{name_line, name_line_in};
use super::progress_chart::{tick_lines, week_centre};
use super::progress_facts::{lane_ends, lane_note};
use super::progress_lanes::Columns;
use super::progress_marks::{Mark, paint_mark};
use crate::state::progress_lane::{Lane, LaneLines};
use crate::state::progress_time::Axis;
use crate::theme::*;

/// The height of the busiest week's bar, and of the most lines of code above it.
const BARS: f32 = 15.0;
const LINES: f32 = 17.0;

/// What the full heights stand for.
#[derive(Clone, Copy)]
pub(super) struct Scale {
	commits: u32,
	lines: i64,
}

impl Scale {
	pub(super) fn of(lane: &Lane) -> Self {
		let lines = lane.lines.iter().flat_map(|l| &l.weeks);
		Self {
			commits: lane.weeks.iter().copied().max().unwrap_or(0),
			lines: lines.copied().max().unwrap_or(0),
		}
	}

	pub(super) fn of_all(lanes: &[Lane]) -> Self {
		let scales = || lanes.iter().map(Self::of);
		Self {
			commits: scales().map(|s| s.commits).max().unwrap_or(0),
			lines: scales().map(|s| s.lines).max().unwrap_or(0),
		}
	}
}

/// What the marks stand for, and whether all lanes have one scale.
pub(super) fn legend(ui: &mut Ui, same_scale: &mut bool) {
	ui.horizontal_wrapped(|ui| {
		for (mark, text) in [
			(Mark::Major, "new first number"),
			(Mark::Minor, "second"),
			(Mark::Patch, "third"),
		] {
			let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
			paint_mark(ui.painter(), rect.center(), mark);
			ui.label(RichText::new(text).size(TEXT_SMALL).color(MUTED));
		}
		let bars = "· line: lines of code · bars: commits per week";
		ui.label(RichText::new(bars).size(TEXT_SMALL).color(MUTED));
		ui.checkbox(same_scale, "One scale for all").on_hover_text(
			"Lines and bars are as high in every row, instead of up to the row's own most.",
		);
	});
}

pub(super) fn time_axis(ui: &Ui, rect: Rect, axis: Axis, columns: Columns) {
	let plot = columns.plot(rect);
	let painter = ui.painter_at(rect);
	painter.rect_filled(rect, 0.0, BG_APP.get());
	let font = FontId::proportional(TEXT_SMALL);
	let mut free_from = f32::NEG_INFINITY;
	for (day, label) in axis.ticks() {
		let x = plot.left() + axis.share(day) * plot.width();
		painter.vline(
			x,
			rect.bottom() - 5.0..=rect.bottom(),
			Stroke::new(1.0, LINE.get()),
		);
		let galley = painter.layout_no_wrap(label, font.clone(), MUTED.get());
		if x < free_from || x + galley.size().x > rect.right() {
			continue;
		}
		free_from = x + galley.size().x + 10.0;
		painter.galley(pos2(x, rect.top()), galley, MUTED.get());
	}
}

pub(super) fn paint_lane(
	painter: &egui::Painter,
	area: Rect,
	plot: Rect,
	lane: &Lane,
	axis: Axis,
	scale: Scale,
) {
	let small = FontId::proportional(TEXT_SMALL);
	let right = plot.left() - 10.0;
	let name = FontId::new(TEXT_ROW_NAME, FontFamily::Monospace);
	name_line(
		painter,
		pos2(area.left(), area.top() + 20.0),
		right,
		&lane.name,
		&name,
	);
	let failed = matches!(lane.read, Some(Err(_)));
	let colour = if failed { WARN } else { MUTED };
	let note_at = pos2(area.left(), area.top() + 38.0);
	name_line_in(painter, note_at, right, &lane_note(lane), &small, colour);
	tick_lines(painter, plot, axis);
	painter.hline(
		area.x_range(),
		area.bottom() - 0.5,
		Stroke::new(1.0, LINE_SOFT.get()),
	);
	let floor = area.bottom() - 4.0;
	let most = lane.weeks.iter().copied().max().unwrap_or(0);
	let step = plot.width() / axis.weeks as f32;
	for (week, count) in lane.weeks.iter().enumerate().filter(|(_, n)| **n > 0) {
		// A single commit in a busy lane still shows.
		let height = (*count as f32 / scale.commits as f32 * BARS).max(1.5);
		let left = plot.left() + step * week as f32;
		let bar = Rect::from_min_max(
			pos2(left, floor - height),
			pos2(left + (step - 1.0).max(1.0), floor),
		);
		if axis.running == Some(week) {
			// The running week isn't over: an outline, as the open circle above.
			painter.rect_stroke(bar, 0.0, Stroke::new(1.0, INFO.get()), StrokeKind::Inside);
		} else {
			painter.rect_filled(bar, 0.0, INFO.get());
		}
	}
	if let Some(lines) = &lane.lines {
		let base = floor - BARS - 4.0;
		paint_lines(painter, plot, base, lines, axis, scale.lines);
	}
	if lane.read != Some(Ok(())) {
		return;
	}
	if most == 0 {
		let at = pos2(plot.left() + 6.0, floor - 8.0);
		let text = "No commits in this time";
		painter.text(at, Align2::LEFT_CENTER, text, small.clone(), MUTED.get());
	}
	for (y, text) in lane_ends(lane) {
		let at = pos2(plot.right() + 8.0, area.top() + y);
		painter.text(at, Align2::LEFT_CENTER, text, small.clone(), MUTED.get());
	}
}

/// The lines of code as a line over a pale area, from the week the first ones came.
fn paint_lines(
	painter: &egui::Painter,
	plot: Rect,
	base: f32,
	lines: &LaneLines,
	axis: Axis,
	most: i64,
) {
	let y = |n: i64| base - n.max(0) as f32 / most.max(1) as f32 * LINES;
	let mut points: Vec<Pos2> = Vec::new();
	if lines.before > 0 {
		points.push(pos2(plot.left(), y(lines.before)));
	}
	for (week, n) in lines.weeks.iter().enumerate() {
		if *n > 0 || !points.is_empty() {
			points.push(pos2(week_centre(plot, axis, week), y(*n)));
		}
	}
	let mut area = egui::Mesh::default();
	for pair in points.windows(2) {
		let first = area.vertices.len() as u32;
		for p in pair {
			area.colored_vertex(*p, ACCENT_BG.get());
			area.colored_vertex(pos2(p.x, base), ACCENT_BG.get());
		}
		area.add_triangle(first, first + 1, first + 2);
		area.add_triangle(first + 1, first + 2, first + 3);
	}
	painter.add(Shape::mesh(area));
	painter.add(Shape::line(points, Stroke::new(1.5, ACCENT.get())));
}
