//! The pause control for Activity's loading glyphs (audit-web-design-guidelines-1795327983),
//! driven through the real frame with the input's time set and real clicks: Pause holds the
//! glyphs on their frame and asks for no repaint, falling or fading; Play lets the fall go on, and
//! paused time does not count toward the 30 s cap; and when the reads land while paused, or Pause
//! is pressed during the fade, the plain grid is painted at once and the button goes. egui asks
//! for one frame of its own after a frame that carried input, so after a click "no frame asked
//! for" is read from the frame after that.

use std::time::Duration;

use eframe::egui::{self, Rect, ViewportId};

use super::AppState;
use super::activity::GlyphPhase;
use super::ui_activity_glyph_tests::{font_landed, glyph_rows, glyphs, loading};
use super::ui_activity_tests::read_as;
use super::ui_frame::{click, run, screen_input};
use crate::theme::mark_motion_known;

/// One frame at `time` carrying `events`, with all of its output.
pub(super) fn at(
	ctx: &egui::Context,
	state: &mut AppState,
	time: f64,
	events: Vec<egui::Event>,
) -> egui::FullOutput {
	let input = egui::RawInput {
		time: Some(time),
		..screen_input(events)
	};
	run(ctx, state, input)
}

/// The repaint delay a frame asked for.
pub(super) fn delay(out: &egui::FullOutput) -> Duration {
	out.viewport_output
		.get(&ViewportId::ROOT)
		.map_or(Duration::MAX, |v| v.repaint_delay)
}

/// Where the pause control was last drawn, or None when it is not shown.
pub(super) fn button(ctx: &egui::Context, state: &AppState) -> Option<Rect> {
	let id = state.activity.motion_button?;
	ctx.read_response(id).map(|r| r.rect)
}

/// A click on the pause control at `time`.
pub(super) fn press(ctx: &egui::Context, state: &mut AppState, time: f64) -> egui::FullOutput {
	let Some(rect) = button(ctx, state) else {
		panic!("the pause control is not shown at {time}");
	};
	// The pointer leaves, so a hover never asks for frames of its own.
	let mut events = click(rect.center());
	events.push(egui::Event::PointerGone);
	at(ctx, state, time, events)
}

/// Windows' animations read as on, a still reading, the glyph font in, falling since 1.0.
pub(super) fn falling() -> (egui::Context, AppState) {
	let ctx = egui::Context::default();
	mark_motion_known(&ctx);
	let mut state = loading();
	font_landed(&ctx, &mut state, 1.0);
	assert_eq!(state.activity.glyphs, GlyphPhase::Falling(1.0));
	(ctx, state)
}

/// Whether the last frame's own glyph code asked for a repaint, apart from the frame egui asks
/// for after input. egui records the file and line of each request and reports them as the causes
/// of the frame they asked for, so this runs that next frame, at `time`, and reads them there.
pub(super) fn glyphs_asked(ctx: &egui::Context, state: &mut AppState, time: f64) -> bool {
	at(ctx, state, time, Vec::new());
	ctx.repaint_causes()
		.iter()
		.any(|c| c.file.ends_with("activity_glyphs.rs"))
}

/// Clauses 2 and 4: Pause counts in the frame it lands, which paints the frame it was pressed on
/// and asks for nothing from the glyphs; later frames paint the same glyphs with no repaint at
/// all; Play asks for frames again in its own frame, and the glyphs move on.
#[test]
fn pause_holds_the_frame_and_play_lets_it_fall() {
	let (ctx, mut state) = falling();
	let out = at(&ctx, &mut state, 1.05, Vec::new());
	assert!(delay(&out) <= Duration::from_millis(40));
	assert!(
		glyphs_asked(&ctx, &mut state, 1.06),
		"the instrument sees the falling glyphs' request"
	);
	let before = glyphs(&out.shapes);
	let pressed = press(&ctx, &mut state, 1.05);
	assert_eq!(state.activity.paused_since, Some(1.05));
	assert!(
		!glyphs_asked(&ctx, &mut state, 1.1),
		"the press frame asks for no glyph frame"
	);
	assert_eq!(
		glyphs(&pressed.shapes),
		before,
		"the frame Pause was pressed on"
	);
	at(&ctx, &mut state, 1.5, Vec::new());
	let one = at(&ctx, &mut state, 2.0, Vec::new());
	assert_eq!(delay(&one), Duration::MAX, "paused, no frame is asked for");
	let two = at(&ctx, &mut state, 3.5, Vec::new());
	assert_eq!(delay(&two), Duration::MAX);
	assert_eq!(glyph_rows(&one.shapes), 3, "the glyphs stay, held still");
	assert_eq!(glyphs(&one.shapes), glyphs(&two.shapes), "the same frame");
	assert_eq!(glyphs(&one.shapes), before);

	press(&ctx, &mut state, 4.0);
	assert_eq!(state.activity.paused_since, None);
	assert!(
		glyphs_asked(&ctx, &mut state, 4.02),
		"Play asks for frames in its own frame"
	);
	let three = at(&ctx, &mut state, 4.05, Vec::new());
	assert!(delay(&three) <= Duration::from_millis(40));
	let four = at(&ctx, &mut state, 4.6, Vec::new());
	assert_ne!(
		glyphs(&three.shapes),
		glyphs(&four.shapes),
		"the fall goes on"
	);
}

/// Roger's item 2 on 476ae22 (#110474): the glyphs are painted at falling time, so Play goes on
/// from the held frame. Paused at 1.05 for 10 s, the frame Play lands on is the held one, and
/// half a second later the glyphs are those of a fall never paused, half a second past 1.05.
#[test]
fn play_goes_on_from_the_held_frame() {
	let (ctx, mut state) = falling();
	let held = glyphs(&at(&ctx, &mut state, 1.05, Vec::new()).shapes);
	press(&ctx, &mut state, 1.05);
	let played = press(&ctx, &mut state, 11.05);
	assert_eq!(
		glyphs(&played.shapes),
		held,
		"Play starts from the held frame"
	);
	let later = glyphs(&at(&ctx, &mut state, 11.55, Vec::new()).shapes);

	let (ctx, mut never) = falling();
	let unpaused = glyphs(&at(&ctx, &mut never, 1.55, Vec::new()).shapes);
	assert_eq!(later, unpaused, "the fall goes on as if never paused");
}

/// Clause 5: the cap counts falling time only. Fall 20 s, pause 60 s, Play: the glyphs still fall
/// at 25 s of falling, and at 30 s they stop and the button goes.
#[test]
fn paused_time_does_not_count_toward_the_cap() {
	let (ctx, mut state) = falling();
	at(&ctx, &mut state, 21.0, Vec::new());
	press(&ctx, &mut state, 21.0);
	at(&ctx, &mut state, 50.0, Vec::new());
	press(&ctx, &mut state, 81.0);
	assert_eq!(
		state.activity.glyphs,
		GlyphPhase::Falling(61.0),
		"moved by 60 s"
	);
	let out = at(&ctx, &mut state, 86.0, Vec::new());
	assert!(delay(&out) <= Duration::from_millis(40), "25 s of falling");
	assert!(button(&ctx, &state).is_some());
	let out = at(&ctx, &mut state, 91.0, Vec::new());
	assert_eq!(delay(&out), Duration::MAX, "30 s of falling: capped");
	assert!(button(&ctx, &state).is_none(), "no button at the cap");
}

/// Clause 7: the reads landing while paused paint the settled cells at once, with no fade and no
/// frame asked for, and the button goes.
#[test]
fn reads_landing_while_paused_settle_at_once() {
	let (ctx, mut state) = falling();
	at(&ctx, &mut state, 1.05, Vec::new());
	press(&ctx, &mut state, 1.05);
	read_as(&mut state, "a", 2, 0);
	at(&ctx, &mut state, 1.5, Vec::new());
	let out = at(&ctx, &mut state, 1.6, Vec::new());
	assert_eq!(state.activity.glyphs, GlyphPhase::Done, "no fade");
	assert!(glyphs(&out.shapes).is_empty(), "the plain grid at once");
	assert_eq!(delay(&out), Duration::MAX);
	assert!(button(&ctx, &state).is_none(), "the button goes");
}

/// Morticia's build-in 1 on the plan (#110456), and Roger's item 1 on 476ae22 (#110474): Pause
/// during the fade does not hold a half-faded frame. The frame the press lands in is already the
/// plain grid and its glyph code asks for no frame; after it, nothing is asked for at all.
#[test]
fn pause_during_the_fade_settles_the_grid() {
	let (ctx, mut state) = falling();
	at(&ctx, &mut state, 1.05, Vec::new());
	read_as(&mut state, "a", 2, 0);
	let out = at(&ctx, &mut state, 2.0, Vec::new());
	assert_eq!(state.activity.glyphs, GlyphPhase::Fading(2.0));
	assert_eq!(delay(&out), Duration::ZERO, "the fade asks for every frame");
	assert!(
		glyphs_asked(&ctx, &mut state, 2.05),
		"the instrument sees the fade's request"
	);
	assert!(button(&ctx, &state).is_some(), "shown while fading");
	let pressed = press(&ctx, &mut state, 2.1);
	assert_eq!(
		state.activity.glyphs,
		GlyphPhase::Done,
		"in the press frame"
	);
	assert!(
		glyphs(&pressed.shapes).is_empty(),
		"the press frame is the plain grid"
	);
	assert!(
		!glyphs_asked(&ctx, &mut state, 2.15),
		"the press frame asks for no glyph frame"
	);
	let out = at(&ctx, &mut state, 2.17, Vec::new());
	assert!(glyphs(&out.shapes).is_empty());
	let out = at(&ctx, &mut state, 2.2, Vec::new());
	assert_eq!(delay(&out), Duration::MAX);
	assert!(button(&ctx, &state).is_none());
}
