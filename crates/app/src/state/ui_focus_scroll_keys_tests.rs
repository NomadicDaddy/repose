//! remediation-20261217-focused-row-stays-out-of-sight, where the keys move more than focus: the
//! Activity grid's focused cell, one Tab stop holding every row, and the repository list, where an
//! arrow moves the selection as well.

use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::{self, Key, Rect};

use super::AppState;
use super::ui_activity_tests::read_as;
use super::ui_focus_scroll_tests::{focused, in_sight, is_repository_row, many, rest, tab_to};
use super::ui_harness::{frame, key, offset, settle, tab};
use crate::screens::repo_list::scroll_key;
use crate::theme::ACCENT;

/// The focused cell's two-pixel ring, with the clip it was painted under.
fn ring(shapes: &[ClippedShape]) -> Option<(Rect, Rect)> {
	fn walk(shape: &Shape) -> Option<Rect> {
		match shape {
			Shape::Vec(inner) => inner.iter().find_map(walk),
			Shape::Rect(r) if r.stroke.color == ACCENT.get() && r.stroke.width == 2.0 => {
				Some(r.rect)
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
		clip.top() <= rect.top() && rect.bottom() <= clip.bottom(),
		"{when}: {rect:?} is cut by {clip:?}"
	);
}

/// Up and Down through more repositories than fit keep the focused cell in sight, and one Tab from
/// the grid reaches the quiet repositories' closing row, which then shows whole.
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
