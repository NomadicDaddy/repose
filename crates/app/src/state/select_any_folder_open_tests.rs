//! Roger #111735: `--file` and `--open` stay with the repository they were asked for. A repository
//! outside every root needs two scans (the one under way, then the one its added root starts), and
//! the request must survive the first; a later hand-off that selects elsewhere must not inherit it.

use std::path::PathBuf;

use eframe::egui;
use repose_core::model::{RepoKind, RepoSummary};

use super::super::Msg;
use super::{ROUTES, Route, Tree, window};
use crate::handoff::Handoff;
use crate::single_instance::apply;
use crate::state::AppState;

/// Posts one scan result at the current generation and pumps it, as the scan thread would.
fn scan_lands(ctx: &egui::Context, state: &mut AppState, repos: Vec<RepoSummary>) {
	let sent = state.tx.send(Msg::Discovered(state.generation, repos));
	assert!(sent.is_ok(), "the state holds its own receiver");
	state.pump(ctx);
}

/// The tree's rows with `outside` listed too, as the scan after its root was added finds them.
fn with_outside(tree: &Tree) -> Vec<RepoSummary> {
	let mut rows = tree.rows();
	rows.push(RepoSummary::new(tree.at("outside"), RepoKind::Repository));
	rows
}

/// What opened, and on which repository: the diff's, else the file view's.
fn opened(state: &AppState) -> Option<(PathBuf, String)> {
	if let Some(d) = &state.diff {
		return Some((d.open.repo.clone(), d.open.display.clone()));
	}
	state
		.file_view
		.as_ref()
		.map(|f| (f.open.repo.clone(), f.open.path.clone()))
}

/// Asks for `folder` with `file` and `open` while a scan is under way, by `route`.
fn ask_during_scan(
	ctx: &egui::Context,
	state: &mut AppState,
	route: Route,
	folder: PathBuf,
	file: Option<(String, bool)>,
	open: Option<String>,
) {
	state.scanning = true;
	state.discovering = true;
	match route {
		Route::StartUp => {
			state.start_select(ctx, folder);
			state.request_open(file, open);
		}
		Route::HandOff => {
			let handoff = Handoff {
				select: Some(folder),
				file,
				open,
				..Handoff::default()
			};
			apply(ctx, state, handoff);
		}
	}
}

#[test]
fn a_file_asked_for_outside_every_root_opens_after_the_second_scan() {
	let ctx = egui::Context::default();
	let tree = Tree::new("open-two-scans");
	let cases = [
		(Some(("a.txt".to_string(), false)), None, "a.txt"),
		(None, Some("README.md".to_string()), "README.md"),
	];
	for route in ROUTES {
		for (file, open, path) in cases.clone() {
			let mut state = window(&tree, route);
			let folder = tree.at("outside/deep");
			ask_during_scan(&ctx, &mut state, route, folder, file, open);

			scan_lands(&ctx, &mut state, tree.rows());
			assert_eq!(state.config.roots.len(), 3, "{route:?} {path}: root added");
			assert!(state.scanning, "{route:?} {path}: the second scan runs");
			assert!(opened(&state).is_none(), "{route:?} {path}: not yet");
			assert!(state.open_request.is_some(), "{route:?} {path}: kept");

			scan_lands(&ctx, &mut state, with_outside(&tree));
			assert_eq!(state.selected, Some(tree.at("outside")), "{route:?} {path}");
			let want = Some((tree.at("outside"), path.to_string()));
			assert_eq!(opened(&state), want, "{route:?} {path}");
			assert!(state.open_request.is_none(), "{route:?} {path}");
		}
	}
}

#[test]
fn a_later_hand_off_elsewhere_does_not_inherit_an_earlier_file() {
	let ctx = egui::Context::default();
	let tree = Tree::new("open-superseded");
	let later_cases = [
		(None, "a select-only hand-off opens nothing"),
		(
			Some("CHANGELOG.md".to_string()),
			"its own --open, on its own row",
		),
	];
	for (later_open, why) in later_cases {
		let mut state = window(&tree, Route::HandOff);
		let file = Some(("a.txt".to_string(), false));
		ask_during_scan(
			&ctx,
			&mut state,
			Route::HandOff,
			tree.at("outside/deep"),
			file,
			None,
		);
		let later = Handoff {
			select: Some(tree.at("listed/src")),
			open: later_open.clone(),
			..Handoff::default()
		};
		apply(&ctx, &mut state, later);

		scan_lands(&ctx, &mut state, tree.rows());
		scan_lands(&ctx, &mut state, with_outside(&tree));
		assert_eq!(state.selected, Some(tree.at("listed")), "{why}");
		let want = later_open.map(|p| (tree.at("listed"), p));
		assert_eq!(opened(&state), want, "{why}");
		assert!(state.open_request.is_none(), "{why}");
	}
}

/// Morticia #111741: a hand-off that arrives after the scan's rows have landed but before its
/// statuses are all read (`scanning` still true) adds the root at once instead of waiting for a
/// result that has already come, and its --file opens when the rescan lands.
#[test]
fn a_hand_off_after_discovery_but_before_the_status_pass_adds_the_root_now() {
	let ctx = egui::Context::default();
	let tree = Tree::new("open-after-discovery");
	let mut state = window(&tree, Route::HandOff);
	state.scanning = true;
	state.discovering = true;
	scan_lands(&ctx, &mut state, tree.rows());
	assert!(state.scanning, "the status pass is still running");
	assert!(!state.discovering, "the rows have landed");
	let generation = state.generation;

	let handoff = Handoff {
		select: Some(tree.at("outside/deep")),
		file: Some(("a.txt".to_string(), false)),
		..Handoff::default()
	};
	apply(&ctx, &mut state, handoff);
	assert_eq!(state.config.roots.len(), 3, "the root is added now");
	assert!(state.unlisted.is_empty(), "nothing is left waiting");
	assert!(state.generation > generation, "a rescan has started");
	assert_eq!(state.requested_selection, Some(tree.at("outside")));
	let note = state.select_note.clone().unwrap_or_default();
	assert!(note.starts_with("Added "), "{note}");

	scan_lands(&ctx, &mut state, with_outside(&tree));
	assert_eq!(state.selected, Some(tree.at("outside")));
	let want = Some((tree.at("outside"), "a.txt".to_string()));
	assert_eq!(opened(&state), want);
}

/// Morticia #111767: the same window for a repository that is already listed. A hand-off with
/// --open during the status pass starts a scan, and the file opens when its rows land, rather
/// than waiting for some later Refresh.
#[test]
fn a_hand_off_to_a_listed_repository_during_the_status_pass_opens_its_file() {
	let ctx = egui::Context::default();
	let tree = Tree::new("open-listed-status-pass");
	let mut state = window(&tree, Route::HandOff);
	state.scanning = true;
	state.discovering = true;
	scan_lands(&ctx, &mut state, tree.rows());
	assert!(
		state.scanning && !state.discovering,
		"the status pass is running"
	);
	let generation = state.generation;

	let handoff = Handoff {
		select: Some(tree.at("wt-main/x")),
		open: Some("README.md".to_string()),
		..Handoff::default()
	};
	apply(&ctx, &mut state, handoff);
	assert!(state.generation > generation, "a scan has started");

	scan_lands(&ctx, &mut state, tree.rows());
	assert_eq!(state.selected, Some(tree.at("wt-main")));
	let want = Some((tree.at("wt-main"), "README.md".to_string()));
	assert_eq!(opened(&state), want);
}

/// Roger #111843: with listed A selected while discovery runs, --file for A and then a select-only
/// hand-off for unlisted B. The first scan still lists A and leaves it selected while B's rescan
/// runs; A's file must not open then, since B was asked for later. A later --select that resolves to
/// nothing, or to A again, leaves A's request as it was.
#[test]
fn a_later_select_elsewhere_drops_a_file_even_while_its_row_stays_selected() {
	let ctx = egui::Context::default();
	let tree = Tree::new("open-listed-then-unlisted");
	let later_cases = [
		("outside/deep", None, "a later select elsewhere drops it"),
		(
			"plain/x",
			Some("listed"),
			"one that resolves to nothing keeps it",
		),
		(
			"listed/src",
			Some("listed"),
			"one for the same repository keeps it",
		),
	];
	for (later, kept, why) in later_cases {
		let mut state = window(&tree, Route::HandOff);
		state.scanning = true;
		state.discovering = true;
		let first = Handoff {
			select: Some(tree.at("listed/src")),
			file: Some(("a.txt".to_string(), false)),
			..Handoff::default()
		};
		apply(&ctx, &mut state, first);
		let second = Handoff {
			select: Some(tree.at(later)),
			..Handoff::default()
		};
		apply(&ctx, &mut state, second);

		// The first scan is the one that would open it: it leaves `listed` selected. Checked
		// there, since the second scan selects `outside` and closes whatever was open.
		scan_lands(&ctx, &mut state, tree.rows());
		assert_eq!(state.selected, Some(tree.at("listed")), "{why}");
		let want = kept.map(|repo| (tree.at(repo), "a.txt".to_string()));
		assert_eq!(opened(&state), want, "{why}");
		assert!(
			state.open_request.is_none(),
			"{why}: nothing left to open later"
		);
	}
}
