//! activity-fits-at-150-percent-scale: at 150% scale on a 150% display a 1440x900 window is 640 by
//! 400 points. There no card breaks a word and each count stays on one line (clause 1), the day
//! labels never touch and today's is drawn (clause 2), the first grid row ends above the footer
//! (clause 3), and a top-step cell holds its four marks (clause 4). The cards switch between a row
//! and a list from their own width alone, so a frame never undoes the last one's choice.

use std::time::SystemTime;

use eframe::egui::accesskit::Role;
use eframe::egui::epaint::Shape;
use eframe::egui::{self, Galley, Pos2, Rect, Vec2, vec2};
use repose_core::config::Config;

use super::AppState;
use super::activity::{DAYS, day_label, local_today, now_secs};
use super::ui_activity_tests::read_as;
use super::ui_frame::run;
use super::ui_harness::repo;
use crate::theme::BG_APP;

pub(super) const SMALL: Vec2 = vec2(640.0, 400.0);
pub(super) const LARGE: Vec2 = vec2(1440.0, 900.0);
const CARDS: [&str; 5] = [
	"All repositories: ",
	"Uncommitted changes: ",
	"Ahead of upstream: ",
	"Behind upstream: ",
	"Quiet for 60+ days: ",
];

/// activity-screen clause 10's populated fixture: fourteen settled repositories, `r00` with 16
/// commits today, so its cell for today is in the top step, and the rest on earlier days.
fn populated() -> AppState {
	let mut state = AppState::new(Config::default());
	let t0 = SystemTime::now();
	let names: Vec<String> = (0..14).map(|i| format!("r{i:02}")).collect();
	state.merge_discovered(names.iter().map(|n| repo(n, t0)).collect());
	read_as(&mut state, "r00", 16, 0);
	for (i, name) in names.iter().enumerate().skip(1) {
		read_as(&mut state, name, i % 3, 1 + i as i64 % 5);
	}
	state.activity.shown = true;
	state
}

/// The last of a few frames at `size`, after the cards' shared height settles.
pub(super) fn settled(ctx: &egui::Context, state: &mut AppState, size: Vec2) -> egui::FullOutput {
	ctx.enable_accesskit();
	let input = || egui::RawInput {
		screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
		..Default::default()
	};
	for _ in 0..3 {
		run(ctx, state, input());
	}
	run(ctx, state, input())
}

/// Each AccessKit node's role, name and bounds.
pub(super) fn nodes(out: &egui::FullOutput) -> Vec<(Role, String, Rect)> {
	let update = out.platform_output.accesskit_update.as_ref();
	let all = update.map(|u| u.nodes.as_slice()).unwrap_or_default();
	all.iter()
		.filter_map(|(_, n)| {
			let b = n.bounds()?;
			let rect = Rect::from_min_max(
				egui::pos2(b.x0 as f32, b.y0 as f32),
				egui::pos2(b.x1 as f32, b.y1 as f32),
			);
			Some((n.role(), n.label().unwrap_or_default().to_string(), rect))
		})
		.collect()
}

pub(super) fn node(nodes: &[(Role, String, Rect)], role: Role, starts: &str) -> Rect {
	let found = nodes
		.iter()
		.find(|(r, n, _)| *r == role && n.starts_with(starts));
	found.map_or_else(
		|| panic!("no {role:?} node {starts:?}"),
		|(_, _, rect)| *rect,
	)
}

/// Every painted text, with where its galley sits.
pub(super) fn texts(out: &egui::FullOutput) -> Vec<(Rect, std::sync::Arc<Galley>)> {
	let shapes = out.shapes.iter().filter_map(|s| match &s.shape {
		Shape::Text(t) => Some((t.galley.rect.translate(t.pos.to_vec2()), t.galley.clone())),
		_ => None,
	});
	shapes.collect()
}

/// Whether a wrapped galley split a word across two rows: its rows' words differ from its text's.
fn breaks_a_word(galley: &Galley) -> bool {
	let whole: Vec<&str> = galley.text().split_whitespace().collect();
	let rows: Vec<String> = galley
		.rows
		.iter()
		.map(|r| r.glyphs.iter().map(|g| g.chr).collect())
		.collect();
	let pieces: Vec<&str> = rows.iter().flat_map(|r| r.split_whitespace()).collect();
	whole != pieces
}

/// Clause 1, in the list at 640x400 and at 760x600 (the narrow width the equal-height fit test
/// used before the list existed), and in the row of cards at 1440x900: every text inside a card
/// keeps its words whole, and the first, the count, is one line.
#[test]
fn no_card_breaks_a_word_and_each_count_is_one_line() {
	for (size, row) in [(SMALL, false), (vec2(760.0, 600.0), false), (LARGE, true)] {
		let ctx = egui::Context::default();
		let mut state = populated();
		let out = settled(&ctx, &mut state, size);
		assert_eq!(
			in_a_row(&out),
			row,
			"at {size:?} the cards are in the wrong layout"
		);
		let (all, painted) = (nodes(&out), texts(&out));
		for card in CARDS {
			let bounds = node(&all, Role::Button, card);
			let mut inside: Vec<_> = painted
				.iter()
				.filter(|(r, _)| bounds.contains_rect(*r))
				.collect();
			// Top to bottom, then left to right: the count comes first in both layouts.
			inside.sort_by(|a, b| {
				let rows = a.0.top().total_cmp(&b.0.top());
				rows.then(a.0.left().total_cmp(&b.0.left()))
			});
			assert!(
				inside.len() >= 3,
				"at {size:?}, {card:?} holds {}",
				inside.len()
			);
			let count = &inside[0].1;
			assert!(count.text().parse::<usize>().is_ok(), "{:?}", count.text());
			assert_eq!(count.rows.len(), 1, "at {size:?}, {card:?}'s count wrapped");
			for (_, galley) in &inside {
				assert!(!breaks_a_word(galley), "at {size:?}: {:?}", galley.text());
			}
		}
	}
}

/// Clause 2: at 640x400 the labels above the grid are fewer than 30, never touch, and end with
/// today's; at 1440x900 all 30 are drawn, as before.
#[test]
fn day_labels_never_touch_and_keep_todays() {
	let today = day_label(DAYS - 1, local_today(now_secs(), 0))
		.1
		.to_string();
	for (size, all_days) in [(SMALL, false), (LARGE, true)] {
		let ctx = egui::Context::default();
		let mut state = populated();
		let out = settled(&ctx, &mut state, size);
		let grid = node(&nodes(&out), Role::Grid, "");
		let mut labels: Vec<_> = texts(&out)
			.into_iter()
			.filter(|(r, g)| {
				// Inside the grid: the list beside it draws its own numbers at the same height.
				let head = r.center().y < grid.top() + 20.0 && r.center().y > grid.top();
				head && r.left() >= grid.left() && g.text().parse::<u32>().is_ok()
			})
			.collect();
		labels.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
		assert_eq!(
			labels.len() == DAYS,
			all_days,
			"at {size:?}: {} labels",
			labels.len()
		);
		for pair in labels.windows(2) {
			assert!(
				pair[0].0.right() < pair[1].0.left(),
				"at {size:?}: {pair:?} touch"
			);
		}
		let last = labels.last().map(|(_, g)| g.text().to_string());
		assert_eq!(last.as_deref(), Some(today.as_str()), "at {size:?}");
		// The grid's painter clips at its edge, so a label past it is drawn but cut (the 12-20
		// capture showed "20" as "2").
		let right = labels.last().map_or(0.0, |(r, _)| r.right());
		assert!(
			right <= grid.right(),
			"at {size:?}: today's label ends at {right}, past {grid:?}"
		);
	}
}

/// Clause 3: at 640x400 the grid's first row, header and all, ends above the footer.
#[test]
fn the_first_row_is_visible_at_640_by_400() {
	let ctx = egui::Context::default();
	let mut state = populated();
	let all = nodes(&settled(&ctx, &mut state, SMALL));
	let grid = node(&all, Role::Grid, "");
	let footer = node(&all, Role::Link, "repose v");
	let first_row_bottom = grid.top() + 20.0 + 40.0;
	assert!(
		first_row_bottom <= footer.top(),
		"the first row ends at {first_row_bottom}, the footer starts at {}",
		footer.top()
	);
}

/// Clause 4: at 640x400 r00's cell for today, in the top step, holds all four of its marks.
#[test]
fn a_top_step_cell_holds_its_four_marks_at_640_by_400() {
	let ctx = egui::Context::default();
	let mut state = populated();
	let out = settled(&ctx, &mut state, SMALL);
	let today = day_label(DAYS - 1, local_today(now_secs(), 0)).0;
	let cell = node(
		&nodes(&out),
		Role::Cell,
		&format!("r00, {today}, 16 commits"),
	);
	let ink = BG_APP.get();
	let marks: Vec<Rect> = out
		.shapes
		.iter()
		.filter_map(|s| match &s.shape {
			Shape::Rect(r) if r.fill == ink && r.rect.width() <= 4.5 && r.rect.height() <= 4.5 => {
				Some(r.rect)
			}
			_ => None,
		})
		.filter(|r| cell.expand(3.0).contains(r.center()))
		.collect();
	assert_eq!(marks.len(), 4, "marks near {cell:?}: {marks:?}");
	for mark in marks {
		assert!(cell.contains_rect(mark), "{mark:?} is outside {cell:?}");
	}
}

/// The cards' layout: true when all five share one top edge (a row), false for the list.
fn in_a_row(out: &egui::FullOutput) -> bool {
	let all = nodes(out);
	let tops: Vec<f32> = CARDS
		.iter()
		.map(|c| node(&all, Role::Button, c).top())
		.collect();
	tops.iter().all(|t| (t - tops[0]).abs() < 0.5)
}

/// Across the widths where the cards switch, with the grid short enough for no bar and long
/// enough for one, two frames in a row always agree on the layout, and both layouts are seen.
#[test]
fn the_cards_switch_layout_once_and_stay() {
	let (mut rows, mut lists) = (0, 0);
	for height in [900.0, 400.0] {
		for width in (840..=1100).step_by(4) {
			let ctx = egui::Context::default();
			let mut state = populated();
			state.activity.quiet_open = true;
			let size = vec2(width as f32, height);
			let first = in_a_row(&settled(&ctx, &mut state, size));
			let input = egui::RawInput {
				screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
				..Default::default()
			};
			let next = in_a_row(&run(&ctx, &mut state, input));
			assert_eq!(first, next, "at {size:?} the layout flipped between frames");
			if first { rows += 1 } else { lists += 1 }
		}
	}
	assert!(
		rows > 0 && lists > 0,
		"the sweep never crossed the switch: {rows} rows, {lists} lists"
	);
}
