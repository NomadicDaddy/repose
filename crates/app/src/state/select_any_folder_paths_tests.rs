//! open-in-repose-from-explorer clauses 1, 2 and 5 for the path shapes Morticia listed (#111506):
//! another spelling of a listed folder, a path that is a file or doesn't exist, and a repository
//! that is a whole drive or share.

use std::fs;
use std::path::PathBuf;

use eframe::egui;

use super::{ROUTES, Tree, ask, window};

/// The tree's `listed` folder, spelled in capitals.
fn shouted(tree: &Tree, rel: &str) -> PathBuf {
	let base = tree.base.display().to_string();
	PathBuf::from(format!("{base}\\{}", rel.to_uppercase().replace('/', "\\")))
}

#[test]
fn another_spelling_of_a_listed_folder_selects_it_and_adds_no_root() {
	let ctx = egui::Context::default();
	let tree = Tree::new("spelling");
	for route in ROUTES {
		for folder in [
			shouted(&tree, "listed/src"),
			PathBuf::from(format!("{}\\", tree.at("listed").display())),
		] {
			let mut state = window(&tree, route);
			ask(&ctx, &mut state, &tree, route, folder.clone());
			assert_eq!(
				state.selected,
				Some(tree.at("listed")),
				"{route:?} {folder:?}"
			);
			assert_eq!(
				state.config.roots.len(),
				2,
				"{route:?} {folder:?}: no second root"
			);
		}
	}
}

#[test]
fn a_file_or_a_missing_path_resolves_by_the_folders_above_it() {
	let ctx = egui::Context::default();
	let tree = Tree::new("not-a-folder");
	let file = tree.at("listed/src/readme.txt");
	fs::write(&file, "x").unwrap_or_else(|e| panic!("{e}"));
	for route in ROUTES {
		for inside in [file.clone(), tree.at("listed/src/not-made-yet/deeper")] {
			let mut state = window(&tree, route);
			ask(&ctx, &mut state, &tree, route, inside.clone());
			assert_eq!(
				state.selected,
				Some(tree.at("listed")),
				"{route:?} {inside:?}"
			);
		}
		let mut state = window(&tree, route);
		ask(
			&ctx,
			&mut state,
			&tree,
			route,
			tree.at("plain/not-made-yet"),
		);
		let note = state.select_note.clone().unwrap_or_default();
		assert!(
			note.ends_with("is not inside a Git repository."),
			"{route:?}: {note}"
		);
	}
}

#[test]
fn a_repository_that_is_a_whole_drive_or_share_is_never_added() {
	let ctx = egui::Context::default();
	let tree = Tree::new("whole-drive");
	for route in ROUTES {
		for root in [PathBuf::from("Q:\\"), PathBuf::from(r"\\server\share\")] {
			let mut state = window(&tree, route);
			let before = state.selected.clone();
			let added = state.add_roots(&ctx, vec![root.clone()], Some(root.clone()));
			assert!(!added, "{route:?} {root:?}");
			assert_eq!(state.config.roots.len(), 2, "{route:?} {root:?}");
			assert!(!state.scanning, "{route:?} {root:?}: no rescan");
			assert_eq!(state.selected, before, "{route:?} {root:?}");
			let note = state.select_note.clone().unwrap_or_default();
			assert!(note.ends_with("is a whole drive or share, so it was not added to the roots."));
		}
	}
}
