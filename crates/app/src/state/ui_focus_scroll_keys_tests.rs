//! remediation-20261217-focused-row-stays-out-of-sight, where the keys move more than focus: the
//! Activity grid's focused cell, one Tab stop holding every row, and the repository list, where an
//! arrow moves the selection as well. Also the one move of focus that must not scroll: a mouse press
//! in a text box.

use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::{self, Event, Key, PointerButton, Rect, vec2};

use super::ui_activity_tests::read_as;
use super::ui_focus_scroll_tests::{
	focused, in_sight, is_repository_row, long_tabs, many, rest, tab_to,
};
use super::ui_harness::{frame, key, offset, settle, tab, wheel};
use super::{AppState, View};
use crate::screens::repo_list::scroll_key;
use crate::theme::{ACCENT, SIDEBAR_WIDTH};

/// The outer edge of the focused cell's two-pixel ring, with the clip it was painted under.
fn ring(shapes: &[ClippedShape]) -> Option<(Rect, Rect)> {
	fn walk(shape: &Shape) -> Option<Rect> {
		match shape {
			Shape::Vec(inner) => inner.iter().find_map(walk),
			Shape::Rect(r) if r.stroke.color == ACCENT.get() && r.stroke.width == 2.0 => {
				Some(r.rect.expand(r.stroke.width))
			}
			_ => None,
		}
	}
	shapes
		.iter()
		.find_map(|s| walk(&s.shape).map(|r| (r, s.clip_rect)))
}

fn ring_in_sight(ctx: &egui::Context, state: &mut AppState, when: &str) {
	let shapes = frame(ctx, state, Vec::new());
	let Some((rect, clip)) = ring(&shapes) else {
		panic!("no focused cell {when}");
	};
	assert!(
		clip.contains_rect(rect),
		"{when}: {rect:?} is cut by {clip:?}"
	);
}

/// Up and Down through more repositories than fit keep the focused cell in sight, and one Tab from
/// the grid reaches the quiet repositories' closing row, which then shows whole. The ring is whole on
/// all four sides, on a row's name at the left edge and on today at the right one.
#[test]
fn the_activity_grid_shows_its_focused_cell_and_its_closing_row() {
	let ctx = egui::Context::default();
	let mut state = many(20);
	for i in 0..19 {
		read_as(&mut state, &format!("r{i:02}"), 1, i);
	}
	read_as(&mut state, "r19", 0, 0);
	state.activity.shown = true;
	settle(&ctx, &mut state);
	let Some(id) = state.activity.grid_id else {
		panic!("the grid was not drawn");
	};
	ctx.memory_mut(|m| m.request_focus(id));
	settle(&ctx, &mut state);
	ring_in_sight(&ctx, &mut state, "on arrival");
	for (k, name) in [(Key::ArrowDown, "Down"), (Key::ArrowUp, "Up")] {
		for i in 0..18 {
			frame(&ctx, &mut state, key(k));
			settle(&ctx, &mut state);
			ring_in_sight(&ctx, &mut state, &format!("after {name} {}", i + 1));
		}
	}
	frame(&ctx, &mut state, key(Key::End));
	settle(&ctx, &mut state);
	ring_in_sight(&ctx, &mut state, "on today");
	assert_eq!(state.activity.cell.0, 0, "back on the first row");
	frame(&ctx, &mut state, tab());
	settle(&ctx, &mut state);
	assert_ne!(in_sight(&ctx, "on the closing row"), id);
}

/// One arrow moves both the selection and focus: the row that takes focus ends in sight, and the
/// list does not go to the selection instead.
#[test]
fn an_arrow_shows_the_focused_repository_row_rather_than_the_selected_one() {
	let ctx = egui::Context::default();
	let mut state = many(20);
	tab_to(&ctx, &mut state, is_repository_row);
	// The selection far from focus, so that centring it would put the focused row out of sight.
	let last = state.repos[15].path.clone();
	state.select(last);
	for i in 0..12 {
		frame(&ctx, &mut state, key(Key::ArrowDown));
		rest(&ctx, &mut state);
		in_sight(&ctx, &format!("after Down {}", i + 1));
	}
	assert!(!state.reveal_selected, "the selection's ask is spent");
}

/// With nothing focused no row takes focus, so an arrow still centres the selected row.
#[test]
fn an_arrow_with_nothing_focused_still_centres_the_selection() {
	let ctx = egui::Context::default();
	let mut state = many(20);
	settle(&ctx, &mut state);
	for _ in 0..12 {
		frame(&ctx, &mut state, key(Key::ArrowDown));
		settle(&ctx, &mut state);
	}
	assert!(
		focused(&ctx).is_none(),
		"the list's own arrows take no focus"
	);
	assert!(offset(&ctx, scroll_key()).y > 0.0, "the list followed it");
	assert!(!state.reveal_selected);
}

/// A press in a message box cut by the edge gives it focus and leaves it where it is, while the
/// button is down and after it is let go, so a drag or a double-click selects what it was aimed at.
#[test]
fn a_mouse_press_in_a_cut_text_box_does_not_move_it() {
	let ctx = egui::Context::default();
	let mut state = long_tabs(View::Changes);
	settle(&ctx, &mut state);
	let is_text = |id| egui::text_edit::TextEditState::load(&ctx, id).is_some();
	let mut message = None;
	for _ in 0..200 {
		frame(&ctx, &mut state, tab());
		message = focused(&ctx)
			.filter(|(id, rect, _)| rect.left() > SIDEBAR_WIDTH && is_text(*id))
			.map(|(id, _, _)| id);
		if message.is_some() {
			break;
		}
	}
	let Some(id) = message else {
		panic!("Tab did not reach the message box");
	};
	settle(&ctx, &mut state);
	ctx.memory_mut(|m| m.surrender_focus(id));
	let place = || ctx.read_response(id).map(|r| (r.rect, r.interact_rect));
	// Small turns of the wheel until an edge cuts the box.
	let mut cut = None;
	for _ in 0..40 {
		let Some((rect, seen)) = place() else {
			panic!("the box is gone");
		};
		if !seen.contains_rect(rect) {
			cut = Some((rect, seen));
			break;
		}
		let mut turn = wheel(rect.center());
		for e in &mut turn {
			if let Event::MouseWheel { delta, .. } = e {
				*delta = vec2(0.0, -20.0);
			}
		}
		frame(&ctx, &mut state, turn);
		settle(&ctx, &mut state);
	}
	let Some((rect, seen)) = cut else {
		panic!("the wheel never cut the box");
	};
	assert!(seen.height() > 4.0, "part of the box still shows: {seen:?}");
	let at = seen.center();
	let button = |pressed| Event::PointerButton {
		pos: at,
		button: PointerButton::Primary,
		pressed,
		modifiers: egui::Modifiers::default(),
	};
	frame(
		&ctx,
		&mut state,
		vec![Event::PointerMoved(at), button(true)],
	);
	settle(&ctx, &mut state);
	assert_eq!(
		focused(&ctx).map(|f| f.0),
		Some(id),
		"the press gives it focus"
	);
	assert_eq!(place().map(|p| p.0), Some(rect), "it stays put while held");
	frame(&ctx, &mut state, vec![button(false)]);
	settle(&ctx, &mut state);
	assert_eq!(place().map(|p| p.0), Some(rect), "and once let go");
}
