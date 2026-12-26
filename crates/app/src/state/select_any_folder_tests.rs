//! open-in-repose-from-explorer clauses 1 to 3, 5, 7 to 9 and 11, each on both routes (clause 10):
//! a start-up --select, which waits for the first scan, and a hand-off to the running window. The
//! folders are real, since --select resolves on disk; the scan's result is given as rows.

use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui;
use repose_core::config::Config;
use repose_core::model::{RepoKind, RepoSummary};

use super::AppState;
use crate::handoff::Handoff;
use crate::single_instance::apply;

#[derive(Clone, Copy, Debug)]
enum Route {
	StartUp,
	HandOff,
}
const ROUTES: [Route; 2] = [Route::StartUp, Route::HandOff];

/// A temporary tree: `listed` and `wt-main` (with its linked worktree `wt`) are rows; `outside` is
/// a repository no root reaches; `plain` is in no repository; under `listed`, `libs/sub` is a
/// submodule checkout and `broken` has a `.git` file with no `gitdir:` line.
struct Tree {
	base: PathBuf,
}

impl Tree {
	fn new(label: &str) -> Tree {
		let base = std::env::temp_dir().join(format!("repose-any-{label}-{}", std::process::id()));
		let _ = fs::remove_dir_all(&base);
		let mk =
			|p: &Path| fs::create_dir_all(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
		let put = |p: &Path, text: &str| fs::write(p, text).unwrap_or_else(|e| panic!("{e}"));
		for repo in ["listed", "wt-main", "outside", "outside-2"] {
			mk(&base.join(repo).join(".git"));
		}
		mk(&base.join("listed").join("src").join("it's a ñame"));
		mk(&base.join("outside").join("deep"));
		mk(&base.join("plain").join("x"));
		mk(&base
			.join("wt-main")
			.join(".git")
			.join("worktrees")
			.join("wt"));
		mk(&base.join("wt").join("docs"));
		let gitdir = base
			.join("wt-main")
			.join(".git")
			.join("worktrees")
			.join("wt");
		put(
			&base.join("wt").join(".git"),
			&format!("gitdir: {}\n", gitdir.display()),
		);
		mk(&base.join("listed").join("libs").join("sub").join("z"));
		put(
			&base.join("listed").join("libs").join("sub").join(".git"),
			"gitdir: ../../.git/modules/libs/sub\n",
		);
		mk(&base.join("listed").join("broken").join("in"));
		put(
			&base.join("listed").join("broken").join(".git"),
			"not a gitdir line\n",
		);
		Tree { base }
	}

	fn at(&self, rel: &str) -> PathBuf {
		rel.split('/')
			.fold(self.base.clone(), |p, part| p.join(part))
	}

	/// What a scan of the configured roots lists: `listed`, and `wt-main` with `wt` under it.
	fn rows(&self) -> Vec<RepoSummary> {
		let mut main = RepoSummary::new(self.at("wt-main"), RepoKind::Repository);
		let mut wt = RepoSummary::new(self.at("wt"), RepoKind::Worktree);
		wt.main_path = Some(self.at("wt-main"));
		main.worktrees = vec![wt];
		vec![
			RepoSummary::new(self.at("listed"), RepoKind::Repository),
			main,
		]
	}
}

impl Drop for Tree {
	fn drop(&mut self) {
		let _ = fs::remove_dir_all(&self.base);
	}
}

/// A window whose roots are the tree, with `listed` selected when it is already running.
fn window(tree: &Tree, route: Route) -> AppState {
	let mut state = AppState::new(Config {
		roots: vec![tree.at("listed"), tree.at("wt-main")],
		..Config::default()
	});
	if let Route::HandOff = route {
		state.merge_discovered(tree.rows());
		state.select(tree.at("listed"));
	}
	state
}

/// Asks for `folder` by `route`. A start-up asks while its first scan is under way, then the scan
/// lands, as pump does.
fn ask(ctx: &egui::Context, state: &mut AppState, tree: &Tree, route: Route, folder: PathBuf) {
	match route {
		Route::StartUp => {
			state.scanning = true;
			state.discovering = true;
			state.start_select(ctx, folder);
			state.scanning = false;
			state.discovering = false;
			let landed = state.merge_discovered(tree.rows());
			state.add_unlisted(ctx, landed);
		}
		Route::HandOff => {
			let handoff = Handoff {
				select: Some(folder),
				..Handoff::default()
			};
			apply(ctx, state, handoff);
		}
	}
}

#[test]
fn a_folder_inside_a_listed_repository_or_worktree_selects_that_row() {
	let ctx = egui::Context::default();
	let tree = Tree::new("inside");
	for route in ROUTES {
		let mut state = window(&tree, route);
		ask(
			&ctx,
			&mut state,
			&tree,
			route,
			tree.at("listed/src/it's a ñame"),
		);
		assert_eq!(state.selected, Some(tree.at("listed")), "{route:?}");
		assert!(state.config.roots.len() == 2, "{route:?}: nothing added");

		let mut state = window(&tree, route);
		ask(&ctx, &mut state, &tree, route, tree.at("wt/docs"));
		assert_eq!(state.selected, Some(tree.at("wt")), "{route:?}");
		assert_eq!(
			state.expanded.get(&tree.at("wt-main")),
			Some(&true),
			"{route:?}"
		);
		assert!(!state.activity.shown, "{route:?}: the repository shows");
	}
}

#[test]
fn a_repository_outside_every_root_is_added_and_selected_after_the_rescan() {
	let ctx = egui::Context::default();
	let tree = Tree::new("outside");
	for route in ROUTES {
		let mut state = window(&tree, route);
		ask(&ctx, &mut state, &tree, route, tree.at("outside/deep"));
		assert_eq!(
			state.config.roots.last(),
			Some(&tree.at("outside")),
			"{route:?}"
		);
		assert_eq!(
			state.requested_selection,
			Some(tree.at("outside")),
			"{route:?}"
		);
		assert!(state.scanning, "{route:?}: rescans with the new root");
		let note = state.select_note.clone().unwrap_or_default();
		assert!(note.starts_with("Added "), "{route:?}: {note}");
	}
}

#[test]
fn a_folder_in_no_repository_or_with_an_unreadable_git_opens_nothing() {
	let ctx = egui::Context::default();
	let tree = Tree::new("nothing");
	let cases = [
		("plain/x", "is not inside a Git repository."),
		(
			"listed/broken/in",
			"has a .git repose can't read, so nothing was added.",
		),
	];
	for route in ROUTES {
		for (folder, says) in cases {
			let mut state = window(&tree, route);
			let before = state.selected.clone();
			ask(&ctx, &mut state, &tree, route, tree.at(folder));
			let note = state.refused.clone().unwrap_or_default();
			assert!(note.ends_with(says), "{route:?} {folder}: {note}");
			assert!(state.select_note.is_none(), "{route:?} {folder}");
			assert_eq!(
				state.config.roots.len(),
				2,
				"{route:?} {folder}: nothing added"
			);
			assert!(state.requested_selection.is_none(), "{route:?} {folder}");
			match route {
				// No earlier selection at start-up: Activity stays.
				Route::StartUp => assert!(state.activity.shown, "{folder}"),
				Route::HandOff => assert_eq!(state.selected, before, "{folder}"),
			}
		}
	}
}

#[test]
fn a_folder_inside_a_submodule_selects_the_parent_and_says_so() {
	let ctx = egui::Context::default();
	let tree = Tree::new("submodule");
	for route in ROUTES {
		let mut state = window(&tree, route);
		ask(&ctx, &mut state, &tree, route, tree.at("listed/libs/sub/z"));
		assert_eq!(state.selected, Some(tree.at("listed")), "{route:?}");
		let expected = format!(
			"{} is a submodule of {}; showing {}.",
			tree.at("listed/libs/sub").display(),
			tree.at("listed").display(),
			tree.at("listed").display()
		);
		assert_eq!(
			state.select_note.as_deref(),
			Some(expected.as_str()),
			"{route:?}"
		);
	}
}

#[path = "select_any_folder_save_tests.rs"]
mod save;

#[path = "select_any_folder_paths_tests.rs"]
mod paths;

#[path = "select_any_folder_open_tests.rs"]
mod open;
