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

/// Six repositories with long names, each ahead, behind and changed, all with commits this week.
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

fn is_pill(text: &str) -> bool {
	text.starts_with('↑') || text.starts_with('↓')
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
			.filter(|(_, g)| is_pill(g.text()))
			.map(|(r, _)| r.expand2(egui::vec2(6.0, 2.0)))
			.collect();
		assert_eq!(
			!pills.is_empty(),
			pills_shown,
			"at {size:?}: {} pills",
			pills.len()
		);
		for (r, g) in inside.iter().filter(|(_, g)| !is_pill(g.text())) {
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
