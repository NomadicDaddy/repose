//! The chart of all repositories' commits per week (progress-screen clause 3): a thin line per week
//! under a stronger 4-week average, both named at their right end, with the running week dashed to
//! an open circle, because it isn't over. One Tab stop; Left and Right move the week.

use eframe::egui::{
	self, Align2, FontId, Key, Pos2, Rect, RichText, Role, Sense, Shape, Stroke, StrokeKind, Ui,
	pos2, vec2,
};

use super::a11y;
use super::progress_facts::{fleet_caption, fleet_week};
use super::progress_lanes::Columns;
use crate::state::AppState;
use crate::state::progress_lane::Lane;
use crate::state::progress_time::{Axis, thousands};
use crate::theme::*;

/// The chart's height, and the least of it in a low window, where the lanes need the room.
const HEIGHT: f32 = 150.0;
const LEAST_HEIGHT: f32 = 90.0;
/// Room above the plot for the highest label, and below it for the lowest.
const PAD: f32 = 8.0;
/// Weeks in the average.
const AVERAGE: usize = 4;

pub(super) fn show(
	ui: &mut Ui,
	state: &mut AppState,
	lanes: &[Lane],
	axis: Axis,
	columns: Columns,
	week: Option<usize>,
) {
	let mut fleet = vec![0u32; axis.weeks];
	for lane in lanes {
		for (sum, n) in fleet.iter_mut().zip(&lane.weeks) {
			*sum += n;
		}
	}
	let title = if state.progress.find.trim().is_empty() {
		"Commits per week, all repositories".to_string()
	} else {
		format!("Commits per week, {} found", lanes.len())
	};
	ui.label(RichText::new(title).color(TEXT_BRIGHT).strong());
	let caption = fleet_caption(&fleet, axis, state.today());
	ui.label(RichText::new(&caption).size(TEXT_META).color(MUTED));
	let height = (ui.clip_rect().height() * 0.25).clamp(LEAST_HEIGHT, HEIGHT);
	let size = vec2(ui.available_width(), height);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let plot = Rect::from_min_max(
		pos2(rect.left() + columns.name, rect.top() + PAD),
		pos2(rect.right() - columns.end, rect.bottom() - PAD),
	);
	let painter = ui.painter_at(rect.expand(3.0));
	let small = FontId::proportional(TEXT_SMALL);
	let top = ceiling(fleet.iter().copied().max().unwrap_or(0));
	let y = |n: f32| plot.bottom() - n / top as f32 * plot.height();
	for value in [0, top / 2, top] {
		let line = [
			pos2(plot.left(), y(value as f32)),
			pos2(plot.right(), y(value as f32)),
		];
		painter.line_segment(line, Stroke::new(1.0, LINE_SOFT.get()));
		let at = line[0] - vec2(8.0, 0.0);
		let text = thousands(value);
		painter.text(at, Align2::RIGHT_CENTER, text, small.clone(), MUTED.get());
	}
	tick_lines(&painter, plot, axis);
	let point = |w: usize, n: f32| pos2(week_centre(plot, axis, w), y(n));
	let running = axis.weeks - 1;
	let weekly: Vec<Pos2> = (0..running).map(|w| point(w, fleet[w] as f32)).collect();
	let averages = averages(&fleet[..running]);
	let averaged: Vec<Pos2> = averages
		.iter()
		.enumerate()
		.map(|(w, n)| point(w, *n))
		.collect();
	let last = point(running, fleet[running] as f32);
	if let Some(before) = weekly.last() {
		let stroke = Stroke::new(1.0, INFO.get());
		painter.extend(Shape::dashed_line(&[*before, last], stroke, 3.0, 3.0));
	}
	painter.circle_stroke(last, 3.0, Stroke::new(1.5, INFO.get()));
	end_names(&painter, plot, &weekly, &averaged, &small);
	painter.add(Shape::line(weekly, Stroke::new(1.0, INFO.get())));
	painter.add(Shape::line(averaged, Stroke::new(2.0, TEXT_BRIGHT.get())));
	week_line(&painter, plot, axis, week);

	let focused = response.has_focus();
	if focused {
		state.rows_focus = true;
		lock_arrows(ui, &response);
		state.progress.week = Some(move_week(ui, axis, week));
		let ring = Stroke::new(2.0, ACCENT.get());
		painter.rect_stroke(rect, RADIUS, ring, StrokeKind::Outside);
	}
	let hovered = response.hover_pos().and_then(|p| week_at(plot, axis, p));
	let on = hovered.or(state.progress.week);
	let sentence = match on {
		Some(w) => fleet_week(lanes, axis, w).join(", "),
		None => caption,
	};
	a11y::control(&response, Role::Slider, None, &sentence);
	if let Some(w) = hovered {
		state.progress.week = Some(w);
		response.on_hover_text_at_pointer(fleet_week(lanes, axis, w).join("\n"));
	} else if focused && let Some(w) = on {
		let tip = egui::Tooltip::always_open(
			ui.ctx().clone(),
			ui.layer_id(),
			response.id.with("week"),
			Rect::from_center_size(point(w, fleet[w] as f32), vec2(8.0, 8.0)),
		);
		tip.show(|ui| ui.label(fleet_week(lanes, axis, w).join("\n")));
	}
}

/// "per week" and "4-week average" beside the ends of their lines, kept a line apart.
fn end_names(
	painter: &egui::Painter,
	plot: Rect,
	weekly: &[Pos2],
	averaged: &[Pos2],
	font: &FontId,
) {
	let (Some(week), Some(average)) = (weekly.last(), averaged.last()) else {
		return;
	};
	let gap = 13.0;
	let average_y = average.y.clamp(plot.top() + gap, plot.bottom() - gap);
	let week_y = if week.y < average_y {
		week.y.min(average_y - gap)
	} else {
		week.y.max(average_y + gap)
	};
	let x = plot.right() + 8.0;
	for (y, text, colour) in [
		(week_y, "per week", INFO),
		(average_y, "average", TEXT_BRIGHT),
	] {
		painter.text(
			pos2(x, y),
			Align2::LEFT_CENTER,
			text,
			font.clone(),
			colour.get(),
		);
	}
}

/// The mean of each week and up to three before it.
fn averages(weeks: &[u32]) -> Vec<f32> {
	let mean = |w: usize| {
		let from = (w + 1).saturating_sub(AVERAGE);
		let part = &weeks[from..=w];
		part.iter().sum::<u32>() as f32 / part.len() as f32
	};
	(0..weeks.len()).map(mean).collect()
}

/// The axis' upper end: the first of 2, 4, 6, 8, 10, 20, 40 and so on that holds `most`.
fn ceiling(most: u32) -> u32 {
	let mut step = 1;
	loop {
		if let Some(top) = [2, 4, 6, 8, 10]
			.map(|n| n * step)
			.into_iter()
			.find(|t| *t >= most)
		{
			return top;
		}
		step *= 10;
	}
}

pub(super) fn week_centre(plot: Rect, axis: Axis, week: usize) -> f32 {
	plot.left() + (week as f32 + 0.5) / axis.weeks as f32 * plot.width()
}

pub(super) fn week_at(plot: Rect, axis: Axis, at: Pos2) -> Option<usize> {
	let inside = plot.x_range().contains(at.x);
	let week = ((at.x - plot.left()) / plot.width() * axis.weeks as f32) as usize;
	inside.then_some(week.min(axis.weeks - 1))
}

/// The line through every chart at the week the pointer or the keyboard is on.
pub(super) fn week_line(painter: &egui::Painter, plot: Rect, axis: Axis, week: Option<usize>) {
	if let Some(week) = week {
		let x = week_centre(plot, axis, week);
		painter.vline(x, plot.y_range(), Stroke::new(1.0, MUTED.get()));
	}
}

pub(super) fn tick_lines(painter: &egui::Painter, plot: Rect, axis: Axis) {
	for (day, _) in axis.ticks() {
		let x = plot.left() + axis.share(day) * plot.width();
		painter.vline(x, plot.y_range(), Stroke::new(1.0, LINE_SOFT.get()));
	}
}

/// Keeps the arrow keys in the focused chart.
pub(super) fn lock_arrows(ui: &Ui, response: &egui::Response) {
	let filter = egui::EventFilter {
		horizontal_arrows: true,
		vertical_arrows: true,
		..Default::default()
	};
	ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
}

/// The week after this frame's keys; the running one when none was chosen yet.
pub(super) fn move_week(ui: &Ui, axis: Axis, week: Option<usize>) -> usize {
	let last = axis.weeks - 1;
	let mut week = week.unwrap_or(last);
	ui.input(|i| {
		if i.key_pressed(Key::ArrowLeft) {
			week = week.saturating_sub(1);
		}
		if i.key_pressed(Key::ArrowRight) {
			week = (week + 1).min(last);
		}
		if i.key_pressed(Key::Home) {
			week = 0;
		}
		if i.key_pressed(Key::End) {
			week = last;
		}
	});
	week
}

#[cfg(test)]
mod tests {
	use super::{averages, ceiling};

	#[test]
	fn the_axis_ends_on_a_round_number_that_halves() {
		let ends = [0, 2, 3, 5, 11, 41, 462, 801].map(ceiling);
		assert_eq!(ends, [2, 2, 4, 6, 20, 60, 600, 1_000]);
	}

	#[test]
	fn an_average_takes_up_to_four_weeks() {
		assert_eq!(averages(&[4, 0, 2, 2, 8]), [4.0, 2.0, 2.0, 2.0, 3.0]);
		assert!(averages(&[]).is_empty());
	}
}
