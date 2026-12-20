//! The glyph pause control from the keyboard and on the screen (audit-web-design-guidelines-
//! 1795327983; Morticia's build-ins 2 to 4 on the plan, #110456): it has its name, it follows the
//! tiles and comes before the grid's one stop in Tab order, Space on it pauses, focus left on it
//! moves to the grid when it goes, it does not cover the title at the narrowest window, and it is
//! not shown with animations off or before Windows' setting is read.

use eframe::egui::epaint::Shape;
use eframe::egui::{self, Pos2, Rect, Role};

use super::AppState;
use super::activity::GlyphPhase;
use super::ui_activity_glyph_tests::loading;
use super::ui_activity_motion_tests::{at, button, falling};
use super::ui_activity_tests::{read_as, tab_to_all_card};
use super::ui_frame::{key, run, tab};
use crate::theme::{mark_motion_known, set_motion};

fn focused(ctx: &egui::Context) -> Option<egui::Id> {
	ctx.memory(|m| m.focused())
}

/// Whether a frame's AccessKit tree has a button named `name`.
fn named(out: egui::FullOutput, name: &str) -> bool {
	let nodes = out.platform_output.accesskit_update.map(|u| u.nodes);
	nodes
		.iter()
		.flatten()
		.any(|(_, n)| n.role() == Role::Button && n.label().is_some_and(|l| l == name))
}

/// Tab from the All card until the pause control has focus; the grid is never reached first.
fn tab_to_button(ctx: &egui::Context, state: &mut AppState, time: f64) {
	tab_to_all_card(ctx, state);
	for _ in 0..12 {
		at(ctx, state, time, tab());
		let now = focused(ctx);
		assert_ne!(now, state.activity.grid_id, "the grid before the button");
		if now.is_some() && now == state.activity.motion_button {
			return;
		}
	}
	panic!("Tab never reached the pause control");
}

/// The control is a named button, Tab reaches it after the tiles and before the grid, the next
/// Tab is the grid's stop, and Space on it pauses, after which it is named Play motion.
#[test]
fn the_control_is_named_in_tab_order_and_space_pauses() {
	let (ctx, mut state) = falling();
	ctx.enable_accesskit();
	let out = at(&ctx, &mut state, 1.05, Vec::new());
	assert!(named(out, "Pause motion"), "a button named Pause motion");
	tab_to_button(&ctx, &mut state, 1.1);
	at(&ctx, &mut state, 1.2, key(egui::Key::Space));
	assert_eq!(state.activity.paused_since, Some(1.2), "Space pauses");
	let out = at(&ctx, &mut state, 1.25, Vec::new());
	assert!(named(out, "Play motion"), "paused, it is named Play motion");
	at(&ctx, &mut state, 1.3, tab());
	assert_eq!(
		focused(&ctx),
		state.activity.grid_id,
		"then the grid's stop"
	);
}

/// Focus on the control when it goes (the reads land while paused, Pause during the fade, the
/// cap) moves to the grid's stop rather than being lost.
#[test]
fn focus_on_the_control_moves_to_the_grid_when_it_goes() {
	let check = |how: &str, end: &dyn Fn(&egui::Context, &mut AppState)| {
		let (ctx, mut state) = falling();
		tab_to_button(&ctx, &mut state, 1.1);
		end(&ctx, &mut state);
		assert!(button(&ctx, &state).is_none(), "{how}: the button is gone");
		assert!(state.activity.grid_id.is_some());
		assert_eq!(
			focused(&ctx),
			state.activity.grid_id,
			"{how}: focus on the grid"
		);
	};
	check("reads land while paused", &|ctx, state| {
		at(ctx, state, 1.2, key(egui::Key::Space));
		read_as(state, "a", 2, 0);
		at(ctx, state, 1.3, Vec::new());
		at(ctx, state, 1.4, Vec::new());
	});
	check("pause during the fade", &|ctx, state| {
		read_as(state, "a", 2, 0);
		at(ctx, state, 2.0, Vec::new());
		assert!(matches!(state.activity.glyphs, GlyphPhase::Fading(_)));
		at(ctx, state, 2.05, key(egui::Key::Space));
		at(ctx, state, 2.1, Vec::new());
		at(ctx, state, 2.15, Vec::new());
	});
	check("the cap", &|ctx, state| {
		at(ctx, state, 31.0, Vec::new());
		at(ctx, state, 31.1, Vec::new());
	});
}

/// At the narrowest window repose allows (960 by 600 points), the control does not cover the
/// title it sits beside.
#[test]
fn the_control_does_not_cover_the_title_at_the_narrowest_window() {
	let (ctx, mut state) = falling();
	let input = || egui::RawInput {
		time: Some(1.05),
		screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 600.0))),
		..Default::default()
	};
	run(&ctx, &mut state, input());
	let out = run(&ctx, &mut state, input());
	let title = out.shapes.iter().find_map(|s| match &s.shape {
		Shape::Text(t) if t.galley.text() == "Activity across all repositories" => {
			Some(t.galley.rect.translate(t.pos.to_vec2()))
		}
		_ => None,
	});
	let (Some(title), Some(control)) = (title, button(&ctx, &state)) else {
		panic!("the title and the control are both drawn");
	};
	assert!(!title.intersects(control), "{title:?} and {control:?}");
	assert!(control.right() <= 960.0, "inside the window: {control:?}");
}

/// Clause 3: with animations off, or before Windows' setting is read, there is no control.
#[test]
fn no_control_without_motion() {
	let ctx = egui::Context::default();
	ctx.all_styles_mut(|s| set_motion(s, false));
	mark_motion_known(&ctx);
	let mut state = loading();
	at(&ctx, &mut state, 1.0, Vec::new());
	at(&ctx, &mut state, 1.05, Vec::new());
	assert!(button(&ctx, &state).is_none(), "animations off");

	let ctx = egui::Context::default();
	let mut state = loading();
	at(&ctx, &mut state, 1.0, Vec::new());
	at(&ctx, &mut state, 1.05, Vec::new());
	assert!(button(&ctx, &state).is_none(), "the setting not read yet");
}
