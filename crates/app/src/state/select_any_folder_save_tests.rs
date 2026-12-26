//! open-in-repose-from-explorer clauses 2 and 9 against a real config.toml: requests that arrive
//! together each keep their root (Morticia #111437 and #111453), and a save that fails changes
//! nothing and says so in the notice.

use std::fs;

use eframe::egui;
use repose_core::model::{RepoKind, RepoSummary};

use super::{AppState, ROUTES, Route, Tree, ask, window};
use crate::handoff::Handoff;
use crate::single_instance::apply;

/// The window's config is a real file whose roots are the tree's two listed folders.
fn saved_window(tree: &Tree, route: Route) -> (AppState, std::path::PathBuf) {
	let path = tree.base.join("config.toml");
	let text = format!(
		"roots = ['{}', '{}']\n",
		tree.at("listed").display(),
		tree.at("wt-main").display()
	);
	fs::write(&path, text).unwrap_or_else(|e| panic!("config: {e}"));
	let mut state = window(tree, route);
	state.config_path = Some(path.clone());
	(state, path)
}

fn select(folder: std::path::PathBuf) -> Handoff {
	Handoff {
		select: Some(folder),
		..Handoff::default()
	}
}

#[test]
fn two_handoffs_outside_every_root_both_reach_config_toml() {
	let ctx = egui::Context::default();
	let tree = Tree::new("two-handoffs");
	let (mut state, path) = saved_window(&tree, Route::HandOff);
	apply(&ctx, &mut state, select(tree.at("outside")));
	// The second arrives while the first one's rescan is under way.
	apply(&ctx, &mut state, select(tree.at("outside-2/")));
	state.scanning = false;
	state.discovering = false;
	let mut rows = tree.rows();
	rows.push(RepoSummary::new(tree.at("outside"), RepoKind::Repository));
	let landed = state.merge_discovered(rows);
	state.add_unlisted(&ctx, landed);
	let saved = fs::read_to_string(&path).unwrap_or_default();
	for repo in ["outside", "outside-2"] {
		assert!(
			saved.contains(&tree.at(repo).display().to_string()),
			"{repo}: {saved}"
		);
	}
	assert_eq!(state.config.roots.len(), 4);
	assert_eq!(
		state.requested_selection,
		Some(tree.at("outside-2")),
		"the latest request is selected after the rescan"
	);
}

#[test]
fn a_startup_select_and_a_handoff_during_the_first_scan_both_reach_config_toml() {
	let ctx = egui::Context::default();
	let tree = Tree::new("startup-and-handoff");
	let (mut state, path) = saved_window(&tree, Route::StartUp);
	state.scanning = true;
	state.discovering = true;
	state.start_select(&ctx, tree.at("outside/deep"));
	apply(&ctx, &mut state, select(tree.at("outside-2")));
	state.scanning = false;
	state.discovering = false;
	let landed = state.merge_discovered(tree.rows());
	state.add_unlisted(&ctx, landed);
	let saved = fs::read_to_string(&path).unwrap_or_default();
	for repo in ["outside", "outside-2"] {
		assert!(
			saved.contains(&tree.at(repo).display().to_string()),
			"{repo}: {saved}"
		);
	}
	assert_eq!(state.requested_selection, Some(tree.at("outside-2")));
}

#[test]
fn a_failed_save_leaves_the_file_the_config_and_the_selection_as_they_were() {
	let ctx = egui::Context::default();
	let tree = Tree::new("failed-save");
	for route in ROUTES {
		let mut state = window(&tree, route);
		// A config path with no file behind it: the save cannot read it, so it fails.
		let gone = tree.base.join("missing").join("config.toml");
		state.config_path = Some(gone.clone());
		let before_roots = state.config.roots.clone();
		let before = state.selected.clone();
		ask(&ctx, &mut state, &tree, route, tree.at("outside/deep"));
		assert_eq!(state.config.roots, before_roots, "{route:?}");
		assert!(!gone.exists(), "{route:?}: no file written");
		let note = state.refused.clone().unwrap_or_default();
		assert!(note.contains("not added to the roots"), "{route:?}: {note}");
		assert!(!state.scanning, "{route:?}: no rescan");
		if let Route::HandOff = route {
			assert_eq!(state.selected, before, "the previous selection stays");
			assert!(state.requested_selection.is_none());
		}
	}
}
