//! audit-frontend-1795315864 (failure text announced), the panes: each pane's failure or notice
//! is a polite live region that names what is painted, the reason included, so a screen reader
//! that heard "Reading history…" also hears why it stopped. Each case is drawn through the real
//! frame with AccessKit on; ui_outcome_live_tests covers the header and the writes.

use std::path::Path;
use std::time::SystemTime;

use eframe::egui;
use eframe::egui::accesskit::Role;
use repose_core::config::Config;
use repose_core::model::DiffSource;

use super::ui_a11y_tests::{A11yNode, a11y_frame};
use super::ui_harness::{frame, repo};
use super::{
	AppState, BranchesState, DiffContent, DiffState, FileContent, FileRev, FileViewState,
	FilesState, HistoryState, OpenDiff, OpenFile, View,
};

/// One repository selected, on `view`, through two frames as the app draws them.
pub(super) fn on(view: View, set: impl FnOnce(&mut AppState, &Path)) -> Vec<A11yNode> {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let row = repo("failure-live", SystemTime::now());
	let path = row.path.clone();
	state.selected = Some(path.clone());
	state.merge_discovered(vec![row]);
	state.view = view;
	set(&mut state, &path);
	frame(&ctx, &mut state, Vec::new());
	a11y_frame(&ctx, &mut state)
}

/// The polite, non-focusable status node named exactly `text`.
pub(super) fn assert_announced(nodes: &[A11yNode], text: &str) {
	let live: Vec<_> = nodes.iter().filter(|n| n.role == Role::Status).collect();
	let Some(node) = live.iter().find(|n| n.name == text) else {
		let names: Vec<_> = live.iter().map(|n| n.name.as_str()).collect();
		panic!("no status node named {text:?} in {names:?}");
	};
	assert!(node.polite, "{text}: {node:?}");
	assert!(!node.focusable, "{text} is not a Tab stop");
}

fn open_file(path: &Path, content: FileContent, notice: Option<&str>) -> FileViewState {
	FileViewState {
		open: OpenFile {
			repo: path.to_path_buf(),
			rev: FileRev::Head,
			path: "a.txt".into(),
			size: Some(20),
		},
		content,
		generation: 0,
		current_line: None,
		notice: notice.map(String::from),
	}
}

fn open_diff(path: &Path, content: DiffContent) -> DiffState {
	DiffState {
		open: OpenDiff {
			repo: path.to_path_buf(),
			source: DiffSource::Working,
			paths: vec!["x.txt".into()],
			display: "x.txt".into(),
		},
		content,
		inline: false,
		generation: 1,
		rows: Vec::new(),
		rows_inline: false,
		colours: Vec::new(),
		raw_hash: None,
	}
}

#[test]
fn a_history_error_is_announced_with_its_text() {
	let message = "fatal: bad object HEAD";
	let nodes = on(View::History, |state, path| {
		let history = HistoryState {
			error: Some(message.into()),
			..HistoryState::default()
		};
		state.history.insert(path.to_path_buf(), history);
	});
	assert_announced(&nodes, message);
}

#[test]
fn a_branches_error_is_announced_with_its_text() {
	let message = "fatal: not a git repository";
	let nodes = on(View::Branches, |state, path| {
		let branches = BranchesState {
			error: Some(message.into()),
			..BranchesState::default()
		};
		state.branches.insert(path.to_path_buf(), branches);
	});
	assert_announced(&nodes, message);
}

#[test]
fn a_files_error_is_announced_with_its_reason() {
	let message = "fatal: Not a valid object name HEAD";
	let nodes = on(View::Files, |state, path| {
		let files = FilesState {
			error: Some(message.into()),
			..FilesState::default()
		};
		state.files.insert(path.to_path_buf(), files);
	});
	assert_announced(&nodes, &format!("Files unavailable: {message}"));
}

#[test]
fn the_file_views_error_is_announced_with_its_reason() {
	let message = "fatal: path 'a.txt' does not exist in 'HEAD'";
	let nodes = on(View::Files, |state, path| {
		let content = FileContent::Error(message.into());
		state.file_view = Some(open_file(path, content, None));
	});
	assert_announced(&nodes, &format!("File unavailable: {message}"));
}

#[test]
fn the_file_views_size_line_is_announced() {
	let nodes = on(View::Files, |state, path| {
		let content = FileContent::TooLarge(3 * 1024 * 1024);
		state.file_view = Some(open_file(path, content, None));
	});
	assert_announced(&nodes, "File too large to show (3.0 MB)");
}

#[test]
fn the_file_views_notice_is_announced() {
	let notice = "VS Code could not be started: program not found";
	let nodes = on(View::Files, |state, path| {
		state.file_view = Some(open_file(path, FileContent::Binary, Some(notice)));
	});
	assert_announced(&nodes, notice);
}

#[test]
fn the_diffs_error_is_announced_with_its_reason() {
	let message = "fatal: path 'x.txt' does not exist in 'HEAD'";
	let nodes = on(View::Changes, |state, path| {
		state.diff = Some(open_diff(path, DiffContent::Error(message.into())));
	});
	assert_announced(&nodes, &format!("Diff unavailable: {message}"));
}

#[test]
fn the_diffs_size_line_is_announced() {
	let nodes = on(View::Changes, |state, path| {
		state.diff = Some(open_diff(path, DiffContent::TooLarge(3 * 1024 * 1024)));
	});
	assert_announced(&nodes, "File too large to diff (3.0 MB)");
}
