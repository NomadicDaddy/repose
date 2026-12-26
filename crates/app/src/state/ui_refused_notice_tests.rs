//! refused-folder-open-is-easy-to-miss: a folder repose was asked to open and could not gets a
//! notice across the top of the window, which stays through a scan, leaves the focus alone, and
//! goes on Dismiss or when another repository is selected.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::accesskit::Role;
use eframe::egui::{self, Key};
use repose_core::config::Config;

use super::AppState;
use super::ui_a11y_tests::{a11y_frame, find};
use super::ui_harness::{click, frame, key, repo, tab, text_at, texts};

/// Two repositories, the first selected, after a folder in no repository was asked for.
fn refused() -> (egui::Context, AppState, String) {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let rows = ["one", "two"].map(|name| repo(name, SystemTime::now()));
	state.select(rows[0].path.clone());
	state.merge_discovered(rows.to_vec());
	let folder = plain_folder();
	assert!(!state.ask_for(&ctx, folder.clone()), "nothing opens");
	let why = format!("{} is not inside a Git repository.", folder.display());
	(ctx, state, why)
}

/// A folder in no repository; it need not exist.
fn plain_folder() -> PathBuf {
	std::env::temp_dir().join("repose-ui-no-repository-here")
}

#[test]
fn the_reason_is_at_the_top_apart_from_the_status_text_and_a_scan_keeps_it() {
	let (ctx, mut state, why) = refused();
	frame(&ctx, &mut state, Vec::new());
	let shown = frame(&ctx, &mut state, Vec::new());
	let notice = text_at(&shown, &why).unwrap_or_else(|| panic!("{:?}", texts(&shown)));
	let title = text_at(&shown, "Repositories").unwrap_or_else(|| panic!("the list's title"));
	assert!(
		notice.y < title.y,
		"above both panes: {notice:?}, {title:?}"
	);
	let said = texts(&shown).iter().filter(|t| t.contains(&why)).count();
	assert_eq!(said, 1, "the status text does not repeat it");

	let same = state.repos.clone();
	state.merge_discovered(same);
	assert_eq!(state.refused, Some(why), "a scan leaves it");
}

#[test]
fn it_is_announced_once_and_takes_no_focus() {
	let (ctx, mut state, why) = refused();
	let asked = state.refused.take();
	frame(&ctx, &mut state, tab());
	let before = ctx.memory(|m| m.focused());
	assert!(before.is_some(), "Tab focuses a control");
	state.refused = asked;
	for _ in 0..2 {
		let nodes = a11y_frame(&ctx, &mut state);
		let node = find(&nodes, Role::Status, &why);
		assert!(node.polite && !node.focusable, "{node:?}");
		let live = nodes
			.iter()
			.filter(|n| n.polite && n.name.contains(&why))
			.count();
		assert_eq!(live, 1, "one live region says it");
		assert_eq!(ctx.memory(|m| m.focused()), before, "the focus stays");
	}
	state.refused = None;
	frame(&ctx, &mut state, Vec::new());
	assert_eq!(ctx.memory(|m| m.focused()), before, "and as it goes");
}

#[test]
fn dismiss_answers_the_keyboard_and_the_pointer() {
	let (ctx, mut state, _) = refused();
	frame(&ctx, &mut state, Vec::new());
	// Its button comes first in the Tab order.
	frame(&ctx, &mut state, tab());
	frame(&ctx, &mut state, key(Key::Enter));
	assert!(state.refused.is_none(), "Enter on Dismiss");

	let (ctx, mut state, _) = refused();
	frame(&ctx, &mut state, Vec::new());
	let shown = frame(&ctx, &mut state, Vec::new());
	let at = text_at(&shown, "Dismiss").unwrap_or_else(|| panic!("the Dismiss button"));
	frame(&ctx, &mut state, click(at));
	assert!(state.refused.is_none(), "a click on Dismiss");
}

#[test]
fn selecting_another_repository_clears_it() {
	let (_, mut state, why) = refused();
	let [one, two] = ["one", "two"].map(|name| repo(name, SystemTime::now()).path);
	state.select(one);
	assert_eq!(state.refused, Some(why), "the same repository keeps it");
	state.select(two);
	assert!(state.refused.is_none(), "another repository clears it");
}
