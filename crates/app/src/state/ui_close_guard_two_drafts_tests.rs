//! The close question with drafts in two repositories (testing scenario S26), beside the one-draft
//! cases in ui_close_guard_tests.rs.

use std::time::SystemTime;

use eframe::egui::{self, Key, ViewportCommand};
use repose_core::config::Config;

use super::AppState;
use super::ui_close_guard_tests::{TITLE, has, run};
use super::ui_harness::{key, repo, text_at, texts};

/// Two drafts: the plural lead and both names, and Keep editing holds the focus from the frame the
/// question opens, so Enter keeps both drafts and the window.
#[test]
fn two_drafts_are_both_named_and_enter_keeps_editing() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let rows = ["first-draft", "second-draft"].map(|name| repo(name, SystemTime::now()));
	let paths = rows.clone().map(|row| row.path);
	state.merge_discovered(rows.to_vec());
	run(&ctx, &mut state, false, Vec::new());
	for path in &paths {
		state
			.commit_messages
			.insert(path.clone(), "half a message".into());
	}

	// The focus is taken on the frame the question opens; egui paints a new dialog on the next
	// and puts it in its place on the one after.
	run(&ctx, &mut state, true, Vec::new());
	let opened_on = ctx.memory(|m| m.focused());
	run(&ctx, &mut state, false, Vec::new());
	let (shown, _) = run(&ctx, &mut state, false, Vec::new());
	let all = texts(&shown);
	let title_at = all.iter().position(|t| t == TITLE).unwrap_or(all.len());
	let dialog = &all[title_at..];
	assert!(
		dialog
			.iter()
			.any(|t| t.starts_with("These repositories have ")),
		"{all:?}"
	);
	for name in ["first-draft", "second-draft"] {
		assert!(dialog.iter().any(|t| t == name), "{name}: {all:?}");
	}
	let focused = opened_on.and_then(|id| ctx.read_response(id));
	let keep = text_at(&shown, "Keep editing");
	assert!(
		focused
			.zip(keep)
			.is_some_and(|(control, at)| control.rect.contains(at)),
		"Keep editing holds the focus: {opened_on:?}, {keep:?}"
	);

	let (_, commands) = run(&ctx, &mut state, false, key(Key::Enter));
	assert!(!has(&commands, &ViewportCommand::Close), "{commands:?}");
	assert!(state.close_prompt.is_none(), "Enter answered the question");
	for path in &paths {
		assert_eq!(
			state.commit_messages.get(path).map(String::as_str),
			Some("half a message")
		);
	}
}
