//! The pause control for Activity's loading glyphs (audit-web-design-guidelines-1795327983).
//! While the glyphs fall or fade with Windows' animations on, a "Pause motion" button sits at the
//! right end of the lead line, after the tiles in Tab order and before the grid's one stop.
//! Pause holds the glyphs still on the frame they were showing and asks for no more repaints;
//! Play lets them fall on from that frame with the time they had left, since only falling time
//! counts toward `CAP` and the glyphs are painted at falling time. A press counts in its own
//! frame. Paused during the fade, or when the last read lands while paused, the grid settles at
//! once with no fade. At the cap, once the glyphs are done, or with animations off, the button
//! is gone, and focus left on it moves to the grid.

use eframe::egui::{self, Align, Layout, Rect, Ui, UiBuilder, pos2};

use super::activity_glyphs::CAP;
use crate::state::AppState;
use crate::state::activity::GlyphPhase;
use crate::theme::motion_known;

/// Windows' animation setting has been read and is on.
pub(super) fn motion_on(ui: &Ui) -> bool {
	motion_known(ui.ctx()) && ui.style().animation_time > 0.0
}

/// The glyphs have fallen for `CAP` seconds, counting falling time only: a pause stops the clock.
pub(super) fn capped(state: &AppState, now: f64) -> bool {
	let to = state.activity.paused_since.unwrap_or(now);
	matches!(state.activity.glyphs, GlyphPhase::Falling(t) if to - t >= CAP)
}

/// The button, drawn into the right end of the title row `title`, while the glyphs move.
pub(super) fn control(ui: &mut Ui, state: &mut AppState, title: Rect) {
	let now = ui.input(|i| i.time);
	let shown = motion_on(ui)
		&& match state.activity.glyphs {
			GlyphPhase::Falling(_) => !capped(state, now),
			GlyphPhase::Fading(_) => true,
			GlyphPhase::Waiting | GlyphPhase::Done => false,
		};
	if !shown {
		gone(ui.ctx(), state);
		return;
	}
	let area = Rect::from_min_max(
		pos2(title.right(), title.top()),
		pos2(ui.max_rect().right(), title.bottom()),
	);
	let mut child = ui.new_child(
		UiBuilder::new()
			.id_salt("activity-motion")
			.max_rect(area)
			.layout(Layout::right_to_left(Align::Center)),
	);
	let paused = state.activity.paused_since;
	let label = if paused.is_some() {
		"Play motion"
	} else {
		"Pause motion"
	};
	let response = child.button(label);
	state.activity.motion_button = Some(response.id);
	if response.clicked() {
		toggle(state, now);
	}
}

/// Pause at `now`, or Play: the fall's start moves forward by the paused span, for the cap, and
/// the span joins the time taken off the glyphs' paint clock, so they go on from the held frame.
fn toggle(state: &mut AppState, now: f64) {
	match state.activity.paused_since.take() {
		None => state.activity.paused_since = Some(now),
		Some(at) => {
			state.activity.paused_for += now - at;
			if let GlyphPhase::Falling(t) = state.activity.glyphs {
				state.activity.glyphs = GlyphPhase::Falling(t + (now - at));
			}
		}
	}
}

/// The button is not drawn this frame: focus left on it moves to the grid, so it is not lost.
fn gone(ctx: &egui::Context, state: &mut AppState) {
	let Some(id) = state.activity.motion_button.take() else {
		return;
	};
	if ctx.memory(|m| m.has_focus(id))
		&& let Some(grid) = state.activity.grid_id
	{
		ctx.memory_mut(|m| m.request_focus(grid));
	}
}
