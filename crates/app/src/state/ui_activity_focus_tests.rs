//! activity-screen, checked on what a frame paints: the Activity filter card that holds keyboard
//! focus shows the one-pixel accent outline every focused row uses, over its own border, and a
//! lit card without focus keeps its lit border alone (audit-frontend-1795315864,
//! audit-web-design-guidelines-1795327983); the legend shows each step as a day cell paints it;
//! and an empty grid is named by the sentence it paints.

use eframe::egui::{self, Color32, Rect, Role, Stroke};
use repose_core::config::Config;

use super::AppState;
use super::activity::Tile;
use super::ui_a11y_tests::{a11y_frame, find};
use super::ui_activity_tests::{fleet, read_as, tab_to_all_card, with_reads};
use super::ui_frame::tab;
use super::ui_harness::{all_rects, frame, rect_with, texts};
use crate::theme::{ACCENT, ACCENT_BG, ACCENT_LINE, BG_PANEL, LINE, LINE_SOFT, SIDEBAR_WIDTH};

type Drawn = Vec<(Rect, Color32, Stroke)>;

/// Every rectangle drawn in the right pane, with its fill and stroke.
fn pane(shapes: &[egui::epaint::ClippedShape]) -> Drawn {
	let all = all_rects(shapes);
	all.into_iter()
		.filter(|(r, _, _)| r.left() >= SIDEBAR_WIDTH)
		.collect()
}

/// The unfilled one-pixel accent outlines in the right pane: where keyboard focus is drawn.
fn rings(drawn: &Drawn) -> Vec<Rect> {
	drawn
		.iter()
		.filter(|(_, f, s)| *f == Color32::TRANSPARENT && s.color == ACCENT.get() && s.width == 1.0)
		.map(|(r, _, _)| *r)
		.collect()
}

/// The unlit cards: panel fill under the resting one-pixel line, at the lit card's height.
fn resting(drawn: &Drawn, card: Rect) -> Vec<Rect> {
	drawn
		.iter()
		.filter(|(r, f, s)| {
			*f == BG_PANEL.get()
				&& s.color == LINE.get()
				&& s.width == 1.0
				&& (r.height() - card.height()).abs() < 0.5
		})
		.map(|(r, _, _)| *r)
		.collect()
}

/// `a` and `b` are the same box to within the one-pixel stroke.
fn near(a: Rect, b: Rect) -> bool {
	(a.min - b.min).length() <= 1.0 && (a.max - b.max).length() <= 1.0
}

fn shown() -> (egui::Context, AppState) {
	let ctx = egui::Context::default();
	let mut state = fleet();
	with_reads(&mut state);
	state.activity.shown = true;
	(ctx, state)
}

#[test]
fn the_focused_activity_card_shows_the_accent_outline() {
	let (ctx, mut state) = shown();
	let before = pane(&frame(&ctx, &mut state, Vec::new()));
	assert!(
		rings(&before).is_empty(),
		"no focus outline before Tab: {before:?}"
	);
	let lit = rect_with(&before, ACCENT_BG, ACCENT_LINE)
		.unwrap_or_else(|| panic!("the All card is not drawn lit: {before:?}"));
	assert_eq!(
		resting(&before, lit).len(),
		4,
		"four unlit cards beside the lit one"
	);

	// Focus on the lit All card: the accent outline lies over its border, and it stays lit.
	tab_to_all_card(&ctx, &mut state);
	let focused = pane(&frame(&ctx, &mut state, Vec::new()));
	let on_all = rings(&focused);
	assert!(
		on_all.len() == 1 && near(on_all[0], lit),
		"one outline, on the All card {lit:?}: {on_all:?}"
	);
	assert_eq!(
		rect_with(&focused, ACCENT_BG, ACCENT_LINE),
		Some(lit),
		"still lit under focus"
	);

	// Tab on: the outline moves to an unlit card, and the lit card keeps its lit border alone.
	let moved = pane(&frame(&ctx, &mut state, tab()));
	let next = rings(&moved);
	assert_eq!(next.len(), 1, "one outline after Tab: {next:?}");
	assert!(
		!near(next[0], lit),
		"the outline left the All card: {next:?}"
	);
	assert!(
		resting(&moved, lit).iter().any(|card| near(*card, next[0])),
		"the outline is on an unlit card: {next:?}"
	);
	assert_eq!(
		rect_with(&moved, ACCENT_BG, ACCENT_LINE),
		Some(lit),
		"the lit card keeps its look"
	);
}

/// Phillip #65461: the legend paints each of the five steps as a day cell does, with its fill, its
/// outline (the faint line for none, the accent line for the rest) and its 0 to 4 marks.
#[test]
fn the_legend_shows_each_step_with_its_marks() {
	let (ctx, mut state) = shown();
	let drawn = all_rects(&frame(&ctx, &mut state, Vec::new()));
	// The swatches are 12 by 26 points with a one-point outline (LEGEND_CELL in screens/activity).
	let mut swatches: Vec<_> = drawn
		.iter()
		.filter(|(r, _, s)| s.width == 1.0 && r.width() == 12.0 && r.height() == 26.0)
		.collect();
	swatches.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
	assert_eq!(swatches.len(), 5);
	for (step, (rect, fill, stroke)) in swatches.into_iter().enumerate() {
		let t = [0.0, 0.25, 0.5, 0.75, 1.0][step];
		assert_eq!(
			*fill,
			BG_PANEL.get().lerp_to_gamma(ACCENT.get(), t),
			"step {step}"
		);
		let line = if step == 0 { LINE_SOFT } else { ACCENT_LINE };
		assert_eq!(stroke.color, line.get(), "step {step}");
		let marks = drawn
			.iter()
			.filter(|(r, _, s)| rect.contains_rect(*r) && s.width == 0.0)
			.count();
		assert_eq!(marks, step, "step {step} shows {marks} marks");
	}
}

/// The sentence an empty grid paints when its matching rows are all quiet and folded below it.
const FOLDED: &str = "Quiet repositories are folded.";

/// The grid paints the folded sentence and is named by it, the closing quiet row is drawn under
/// it, and nothing says that no repository matches.
fn named_as_folded(ctx: &egui::Context, state: &mut AppState) {
	let painted = texts(&frame(ctx, state, Vec::new()));
	assert!(painted.iter().any(|t| t == FOLDED), "{painted:?}");
	assert!(
		painted
			.iter()
			.any(|t| t.starts_with('▸') && t.contains("quiet")),
		"the quiet row is under the grid: {painted:?}"
	);
	assert!(
		!painted.iter().any(|t| t == "No repository matches."),
		"{painted:?}"
	);
	let nodes = a11y_frame(ctx, state);
	let grid = find(&nodes, Role::Grid, "Quiet repositories");
	assert_eq!(grid.name, FOLDED);
}

/// An empty grid is still one Tab stop, so it carries the sentence it paints as its name: with no
/// repository listed, with a filter no repository matches (audit-frontend-1795315864), and when
/// every matching repository is quiet and folded into the row below it
/// (audit-web-design-guidelines-1795327983).
#[test]
fn an_empty_grid_is_named_by_the_sentence_it_paints() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	state.activity.shown = true;
	let painted = texts(&frame(&ctx, &mut state, Vec::new()));
	assert!(painted.iter().any(|t| t == "No repositories listed yet."));
	let nodes = a11y_frame(&ctx, &mut state);
	let grid = find(&nodes, Role::Grid, "No repositories");
	assert_eq!(grid.name, "No repositories listed yet.");

	let (ctx, mut state) = shown();
	state.activity.filter = Some(Tile::Behind);
	let painted = texts(&frame(&ctx, &mut state, Vec::new()));
	assert!(painted.iter().any(|t| t == "No repository matches."));
	let nodes = a11y_frame(&ctx, &mut state);
	let grid = find(&nodes, Role::Grid, "No repository");
	assert_eq!(grid.name, "No repository matches.");

	// Every repository read as quiet: under All they fold into the closing row.
	let (ctx, mut state) = shown();
	read_as(&mut state, "a", 0, 0);
	read_as(&mut state, "b", 0, 0);
	named_as_folded(&ctx, &mut state);
	// Under Ahead the one repository that matches, b, is quiet and folds the same way.
	state.activity.filter = Some(Tile::Ahead);
	named_as_folded(&ctx, &mut state);
}
