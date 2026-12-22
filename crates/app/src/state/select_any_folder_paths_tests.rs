//! open-in-repose-from-explorer clauses 1, 2 and 5 for the path shapes Morticia listed (#111506):
//! another spelling of a listed folder, a path that is a file or doesn't exist, and a repository
//! that is a whole drive or share.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui;

use super::{ROUTES, Route, Tree, ask, window};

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

/// A drive letter `subst` maps onto a folder for as long as this lives.
#[cfg(windows)]
struct Subst(char);

#[cfg(windows)]
impl Subst {
	fn over(target: &Path) -> Subst {
		let letter = ('M'..='Z')
			.rev()
			.find(|l| !Path::new(&format!("{l}:\\")).exists())
			.unwrap_or_else(|| panic!("no free drive letter from M to Z"));
		let made = Command::new("subst")
			.arg(format!("{letter}:"))
			.arg(target)
			.status()
			.unwrap_or_else(|e| panic!("subst: {e}"));
		assert!(made.success(), "subst {letter}: {made}");
		Subst(letter)
	}

	fn root(&self) -> PathBuf {
		PathBuf::from(format!("{}:\\", self.0))
	}
}

#[cfg(windows)]
impl Drop for Subst {
	fn drop(&mut self) {
		let _ = Command::new("subst")
			.arg(format!("{}:", self.0))
			.arg("/d")
			.status();
	}
}

/// Morticia #111506 and Roger #111607: a folder in a repository that is a whole drive is refused
/// on both routes before anything waits for a scan, so no root is added, nothing is left asked
/// for, and a start-up still opens on Activity. A share root (`\\server\share\`) has no parent
/// either, so it takes the same branch. One test, so two tests never race for the same letter.
#[cfg(windows)]
#[test]
fn a_repository_that_is_a_whole_drive_or_share_is_never_added() {
	assert!(Path::new(r"\\server\share\").parent().is_none());
	assert!(Path::new(r"\\server\share\repo").parent().is_some());
	let ctx = egui::Context::default();
	let tree = Tree::new("whole-drive");
	let drive = Subst::over(&tree.at("outside"));
	let wanted = format!("{} is a whole drive or share", drive.root().display());
	for route in ROUTES {
		let mut state = window(&tree, route);
		let before = state.selected.clone();
		ask(&ctx, &mut state, &tree, route, drive.root().join("deep"));
		assert_eq!(state.config.roots.len(), 2, "{route:?}: no root added");
		assert!(!state.scanning, "{route:?}: no rescan");
		assert!(state.unlisted.is_empty(), "{route:?}: nothing waits");
		assert!(state.requested_selection.is_none(), "{route:?}");
		match route {
			// No earlier selection at start-up: Activity stays.
			Route::StartUp => assert!(state.activity.shown, "a start-up still opens on Activity"),
			Route::HandOff => assert_eq!(state.selected, before, "the selection is kept"),
		}
		let note = state.select_note.clone().unwrap_or_default();
		assert!(note.starts_with(&wanted), "{route:?}: {note}");
	}

	// A drive that is already a root but that the scan didn't list: the start-up waits for the
	// scan, then the save refuses it rather than adding it again or rescanning.
	let mut state = window(&tree, Route::StartUp);
	state.config.roots.push(drive.root());
	ask(
		&ctx,
		&mut state,
		&tree,
		Route::StartUp,
		drive.root().join("deep"),
	);
	assert_eq!(state.config.roots.len(), 3);
	assert!(!state.scanning, "no rescan");
	let note = state.select_note.clone().unwrap_or_default();
	assert!(note.starts_with(&wanted), "{note}");
}
