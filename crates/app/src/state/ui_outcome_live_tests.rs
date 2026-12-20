//! audit-frontend-1795315864 (failure text announced), the repository header and the writes: a
//! failure's live region names git's reason, not only the heading, and says it once; a notice,
//! a leftover lock, a hook's warning, a settings error and Suggest's left-out files are
//! announced as painted.

use std::path::Path;
use std::time::SystemTime;

use eframe::egui;
use eframe::egui::accesskit::Role;
use repose_core::config::{Config, SuggestMessages};

use super::ui_a11y_tests::{A11yNode, a11y_frame};
use super::ui_failure_live_tests::{assert_announced, on};
use super::ui_harness::{frame, repo};
use super::{AppState, SuggestNote, View, WriteKind, WriteOutcome};

fn outcome(path: &Path, kind: WriteKind, error: Option<&str>) -> WriteOutcome {
	WriteOutcome {
		repo: path.to_path_buf(),
		kind,
		error: error.map(String::from),
		leftover_lock: None,
		notice: None,
		cancelled: false,
		unknown: false,
	}
}

fn after(last: impl FnOnce(&Path) -> WriteOutcome) -> Vec<A11yNode> {
	on(View::Changes, |state, path| {
		state.writes.last.insert(path.to_path_buf(), last(path));
	})
}

/// `message` is announced by exactly one polite node, and the painted copy of it (the scrolling
/// output) is in the tree as plain text, not a second live region.
fn announced_once(nodes: &[A11yNode], message: &str) {
	let live: Vec<_> = nodes
		.iter()
		.filter(|n| n.polite && n.name.contains(message))
		.collect();
	assert_eq!(live.len(), 1, "one live node says {message:?}: {live:?}");
	let painted: Vec<_> = nodes
		.iter()
		.filter(|n| n.role == Role::Label && n.name == message)
		.collect();
	assert_eq!(painted.len(), 1, "the output itself is in the tree once");
	assert!(
		!painted[0].polite,
		"the output is not live: {:?}",
		painted[0]
	);
}

/// Control for [`announced_once`]: output made live beside its heading is refused.
#[test]
#[should_panic(expected = "one live node says")]
fn announced_once_refuses_a_live_copy_of_the_output() {
	let node = |role, name: &str| A11yNode {
		role,
		name: name.into(),
		selected: None,
		focusable: false,
		polite: true,
	};
	let nodes = [node(Role::Status, "Pull failed: m"), node(Role::Label, "m")];
	announced_once(&nodes, "m");
}

#[test]
fn a_failed_fetch_is_announced_once_with_gits_message() {
	let message = "fatal: Cannot prompt because user interactivity has been disabled.";
	let nodes = after(|path| outcome(path, WriteKind::Fetch, Some(message)));
	assert_announced(&nodes, &format!("Fetch failed: {message}"));
	announced_once(&nodes, message);
}

#[test]
fn a_failed_pull_is_announced_once_with_gits_message() {
	let message = "fatal: Not possible to fast-forward, aborting.";
	let nodes = after(|path| outcome(path, WriteKind::Pull, Some(message)));
	assert_announced(&nodes, &format!("Pull failed: {message}"));
	announced_once(&nodes, message);
}

#[test]
fn a_failed_commit_is_announced_once_with_the_whole_hook_output() {
	let message = "pre-commit: lint failed\nsrc/main.rs:3: unused import";
	let commit = WriteKind::Commit("Fix it".into());
	let nodes = after(|path| outcome(path, commit, Some(message)));
	assert_announced(&nodes, &format!("Commit failed: {message}"));
	announced_once(&nodes, message);
}

#[test]
fn a_leftover_lock_is_announced() {
	let lock = std::env::temp_dir().join("repose-ui").join("index.lock");
	let nodes = after(|path| {
		let mut last = outcome(path, WriteKind::Commit("Fix it".into()), Some("cancelled"));
		last.cancelled = true;
		last.leftover_lock = Some(lock.clone());
		last
	});
	assert_announced(
		&nodes,
		&format!(
			"A lock file remains at {}. repose does not remove it; check nothing else is using the repository, then delete it yourself.",
			lock.display()
		),
	);
}

#[test]
fn a_hooks_warning_after_a_commit_is_announced() {
	let warning = "warning: the hook left a note";
	let nodes = after(|path| {
		let mut last = outcome(path, WriteKind::Commit("Fix it".into()), None);
		last.notice = Some(warning.into());
		last
	});
	assert_announced(&nodes, warning);
}

#[test]
fn status_unavailable_is_announced_with_the_git_error() {
	let message = "fatal: unsafe repository";
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let mut row = repo("status-unavailable", SystemTime::now());
	row.error = Some(message.into());
	state.selected = Some(row.path.clone());
	state.merge_discovered(vec![row]);
	frame(&ctx, &mut state, Vec::new());
	let nodes = a11y_frame(&ctx, &mut state);
	assert_announced(&nodes, &format!("Status unavailable: {message}"));
}

#[test]
fn the_headers_notice_is_announced() {
	let notice = "Explorer could not be started: access denied";
	let nodes = on(View::Changes, |state, _| state.notice = Some(notice.into()));
	assert_announced(&nodes, notice);
}

#[test]
fn a_settings_error_is_announced() {
	let nodes = on(View::Changes, |state, _| {
		state.open_settings();
		if let Some(draft) = state.settings.as_mut() {
			draft.error = Some("The settings were not saved: access denied".into());
		}
	});
	assert_announced(&nodes, "The settings were not saved: access denied");
}

#[test]
fn suggests_left_out_files_are_announced() {
	let nodes = on(View::Changes, |state, path| {
		state.config.suggest_messages = SuggestMessages::Claude;
		let note = SuggestNote::LeftOut(vec!["big.bin".into()]);
		state.suggest.notes.insert(path.to_path_buf(), note);
	});
	assert_announced(
		&nodes,
		"Suggested without the diffs of 1 large staged file: big.bin",
	);
}
