//! What a Progress lane and the time axis over the lanes look like (progress-screen clauses 4 and 7);
//! progress_lanes.rs lays them out and answers the pointer and the keyboard.

use eframe::egui::{
	self, Align2, FontFamily, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::activity_grid_row::name_line;
use super::progress_chart::tick_lines;
use super::progress_facts::lane_note;
use super::progress_lanes::Columns;
use super::progress_marks::{Mark, paint_mark};
use crate::state::progress::Lane;
use crate::state::progress_time::{Axis, thousands};
use crate::theme::*;

/// The height of the busiest week's bar.
const BARS: f32 = 24.0;

/// What the marks stand for.
pub(super) fn legend(ui: &mut Ui) {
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
		let bars = "· bars: commits per week, with the busiest week's number at the right";
		ui.label(RichText::new(bars).size(TEXT_SMALL).color(MUTED));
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
	scale: u32,
) {
	let small = FontId::proportional(TEXT_SMALL);
	let right = plot.left() - 10.0;
	let name = FontId::new(TEXT_ROW_NAME, FontFamily::Monospace);
	name_line(
		painter,
		pos2(area.left(), area.top() + 17.0),
		right,
		&lane.name,
		&name,
	);
	let failed = matches!(lane.read, Some(Err(_)));
	let colour = if failed { WARN } else { MUTED };
	let note_at = pos2(area.left(), area.top() + 34.0);
	painter.text(
		note_at,
		Align2::LEFT_CENTER,
		lane_note(lane),
		small.clone(),
		colour.get(),
	);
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
		let height = (*count as f32 / scale as f32 * BARS).max(1.5);
		let left = plot.left() + step * week as f32;
		let bar = Rect::from_min_max(
			pos2(left, floor - height),
			pos2(left + (step - 1.0).max(1.0), floor),
		);
		if week + 1 == axis.weeks {
			// The running week isn't over: an outline, as the open circle above.
			painter.rect_stroke(bar, 0.0, Stroke::new(1.0, INFO.get()), StrokeKind::Inside);
		} else {
			painter.rect_filled(bar, 0.0, INFO.get());
		}
	}
	if lane.read == Some(Ok(())) {
		let (at, align, text) = if most > 0 {
			let at = pos2(plot.right() + 8.0, floor - 6.0);
			(at, Align2::LEFT_CENTER, format!("{}/wk", thousands(most)))
		} else {
			let at = pos2(plot.left() + 6.0, floor - 8.0);
			(
				at,
				Align2::LEFT_CENTER,
				"No commits in this time".to_string(),
			)
		};
		painter.text(at, align, text, small, MUTED.get());
	}
}
