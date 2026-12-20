//! activity-fits-at-150-percent-scale: a grid row's name and branch never run under its pills.
//! At 1440x900 the pills are drawn and every name and branch stops short of them; at 640x400 (150%
//! scale on a 150% display) the name column has given way, so the rows leave the pills out and the
//! name keeps the room. The 12-20 captures showed "notes-site" drawn through its ↓3 pill.

use std::time::SystemTime;

use eframe::egui::accesskit::Role;
use eframe::egui::{self, Rect};
use repose_core::config::Config;

use super::AppState;
use super::ui_activity_scale_tests::{LARGE, SMALL, node, nodes, settled, texts};
use super::ui_activity_tests::read_as;
use super::ui_harness::repo;

/// Six repositories with long names, each ahead, behind and changed (the harness gives every
/// repository one unstaged file, so each row draws a count pill too), all with commits this week.
fn long_named_with_pills() -> AppState {
	let mut state = AppState::new(Config::default());
	let names: Vec<String> = (0..6)
		.map(|i| format!("a-rather-long-repository-name-{i}"))
		.collect();
	let rows = names.iter().map(|n| {
		let mut r = repo(n, SystemTime::now());
		if let Some(s) = r.status.as_mut() {
			s.ahead = Some(12);
			s.behind = Some(3);
		}
		r
	});
	state.merge_discovered(rows.collect());
	for (i, name) in names.iter().enumerate() {
		read_as(&mut state, name, 2, i as i64 % 3);
	}
	state.activity.shown = true;
	state
}

/// The ahead and behind pills by their arrows, and the change-count pill (the leftmost, the one a
/// name meets first) as a bare number below the header, where the day labels are not.
fn is_pill(r: &Rect, text: &str, grid: &Rect) -> bool {
	let arrow = text.starts_with('↑') || text.starts_with('↓');
	let count = text.parse::<u32>().is_ok() && r.center().y > grid.top() + 20.0;
	arrow || count
}

#[test]
fn names_and_branches_stop_short_of_the_pills() {
	for (size, pills_shown) in [(LARGE, true), (SMALL, false)] {
		let ctx = egui::Context::default();
		let mut state = long_named_with_pills();
		let out = settled(&ctx, &mut state, size);
		let grid = node(&nodes(&out), Role::Grid, "");
		let inside: Vec<_> = texts(&out)
			.into_iter()
			.filter(|(r, _)| grid.contains(r.center()))
			.collect();
		// A pill's frame is 6 points wider than its text on each side (row::pill).
		let pills: Vec<Rect> = inside
			.iter()
			.filter(|(r, g)| is_pill(r, g.text(), &grid))
			.map(|(r, _)| r.expand2(egui::vec2(6.0, 2.0)))
			.collect();
		// Three pills on each of the six rows: count, ahead and behind.
		let expected = if pills_shown { 18 } else { 0 };
		assert_eq!(pills.len(), expected, "at {size:?}: pills");
		for (r, g) in inside.iter().filter(|(r, g)| !is_pill(r, g.text(), &grid)) {
			for p in &pills {
				assert!(
					!r.intersects(*p),
					"at {size:?}: {:?} at {r:?} runs under a pill at {p:?}",
					g.text()
				);
			}
		}
	}
}
