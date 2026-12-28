//! Choosing a week and a part of the time in the Progress charts (progress-table-and-zoom clause 4).
//! Dragging across a chart, or Shift with Left and Right, marks weeks; letting go, or Enter, shows
//! only those in every chart. Escape and a button lead back.

use eframe::egui::{self, Key, Rect, Response, Sense, Ui};

use super::progress_chart::week_at;
use crate::state::AppState;
use crate::state::progress_time::{Axis, Span};
use crate::theme::*;

/// A chart answers a click and a drag; under a finger only a tap, because a drag scrolls there.
pub(super) fn sense(ui: &Ui) -> Sense {
	if ui.input(|i| i.any_touches()) {
		Sense::click()
	} else {
		Sense::click_and_drag()
	}
}

/// Marks the weeks a drag passes and zooms to them when it ends.
pub(super) fn drag(ui: &Ui, state: &mut AppState, response: &Response, plot: Rect, axis: Axis) {
	let week = |at: egui::Pos2| week_at(plot, axis, plot.clamp(at));
	if response.drag_started() {
		let from = ui.input(|i| i.pointer.press_origin()).and_then(week);
		state.progress.marked = from.map(|w| (axis.monday(w), axis.monday(w)));
	}
	if response.dragged()
		&& let (Some((from, _)), Some(to)) = (
			state.progress.marked,
			response.interact_pointer_pos().and_then(week),
		) {
		state.progress.marked = Some((from, axis.monday(to)));
	}
	if response.drag_stopped() {
		zoom(state);
	}
}

/// Shows only the marked weeks; a single one is no part to look at.
pub(super) fn zoom(state: &mut AppState) {
	if let Some((a, b)) = state.progress.marked.take().filter(|(a, b)| a != b) {
		state.progress.zoom = Some((a.min(b), a.max(b)));
		state.progress.week = None;
	}
}

/// The button that leads back to the chosen time.
pub(super) fn back_button(ui: &mut Ui, state: &mut AppState) {
	if state.progress.zoom.is_none() {
		return;
	}
	let whole = match state.progress.span {
		Span::Days30 => "Back to 30 days",
		Span::Days90 => "Back to 90 days",
		Span::Year => "Back to 1 year",
		Span::All => "Back to everything",
	};
	if ui.button(whole).clicked() {
		state.progress.zoom = None;
	}
}

/// Escape first lets go of a mark, then leads back. Asked once every text box has been drawn, because
/// an Escape that a box answers is its own (Morticia #124390).
pub(super) fn back_key(ui: &Ui, state: &mut AppState) {
	let escape = ui.input(|i| i.key_pressed(Key::Escape))
		&& state.progress.version_box.is_none()
		&& !state.text_focus
		&& !state.modal_open();
	if escape && state.progress.marked.take().is_none() {
		state.progress.zoom = None;
	}
}

/// The marked weeks, painted under a chart's own shapes.
pub(super) fn paint_marked(
	painter: &egui::Painter,
	plot: Rect,
	axis: Axis,
	marked: Option<(i64, i64)>,
) {
	let marked = marked.filter(|(a, b)| a != b);
	if let Some((Some(a), Some(b))) = marked.map(|(a, b)| (axis.week(a), axis.week(b))) {
		let step = plot.width() / axis.weeks as f32;
		let left = plot.left() + step * a.min(b) as f32;
		let right = plot.left() + step * (a.max(b) + 1) as f32;
		painter.rect_filled(
			Rect::from_x_y_ranges(left..=right, plot.y_range()),
			0.0,
			BG_HOVER.get(),
		);
	}
}

/// The week after this frame's keys; the last one when none was chosen yet. With Shift the weeks
/// passed are marked, and moving on without it lets go of them.
pub(super) fn move_week(ui: &Ui, state: &mut AppState, axis: Axis, week: Option<usize>) -> usize {
	let last = axis.weeks - 1;
	let from = week.unwrap_or(last);
	let (to, shift) = ui.input(|i| {
		let to = if i.key_pressed(Key::ArrowLeft) {
			Some(from.saturating_sub(1))
		} else if i.key_pressed(Key::ArrowRight) {
			Some((from + 1).min(last))
		} else if i.key_pressed(Key::Home) {
			Some(0)
		} else if i.key_pressed(Key::End) {
			Some(last)
		} else {
			None
		};
		(to, i.modifiers.shift)
	});
	let Some(to) = to else {
		return from;
	};
	let anchor = state.progress.marked.map_or(axis.monday(from), |(a, _)| a);
	state.progress.marked = shift.then_some((anchor, axis.monday(to)));
	to
}
