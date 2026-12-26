//! audit-frontend-1793711157 clause 3: the branch row's Copy branch name menu opens from the
//! keyboard (the Menu key on the focused row), not only from a secondary click, and its one
//! action copies the name. Also branches-list clause 5: one arrow press moves one row.

use std::time::SystemTime;

use eframe::egui::{self, Event, Key, OutputCommand};
use repose_core::config::Config;
use repose_core::model::{Branch, Branches, HeadState};

use super::ui_frame::{run, screen_input};
use super::ui_harness::{click, frame, key, repo, tab, text_at, texts};
use super::{AppState, BranchesState, View};

const LABEL: &str = "Copy branch name";

fn branch(name: &str, current: bool) -> Branch {
	Branch {
		name: name.into(),
		short_hash: "0123abc".into(),
		upstream: None,
		ahead: None,
		behind: None,
		current,
	}
}

/// One frame that returns the commands it asked the platform for (the clipboard among them).
fn commands(ctx: &egui::Context, state: &mut AppState, events: Vec<Event>) -> Vec<OutputCommand> {
	run(ctx, state, screen_input(events))
		.platform_output
		.commands
}

/// The Branches tab showing `names`, the first one current and holding keyboard focus.
fn on_first_branch(names: &[&str]) -> (egui::Context, AppState) {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Config::default());
	let row = repo("branches", SystemTime::now());
	let path = row.path.clone();
	state.merge_discovered(vec![row]);
	state.view = View::Branches;
	state.branches.insert(
		path,
		BranchesState {
			branches: Some(Branches {
				head: HeadState::OnBranch(names[0].into()),
				list: names
					.iter()
					.enumerate()
					.map(|(i, name)| branch(name, i == 0))
					.collect(),
			}),
			..BranchesState::default()
		},
	);
	frame(&ctx, &mut state, Vec::new());
	// Tab until a branch row holds focus; the Branches tab marks that with rows_focus each frame.
	for _ in 0..40 {
		frame(&ctx, &mut state, tab());
		if state.rows_focus {
			return (ctx, state);
		}
	}
	panic!("Tab did not reach a branch row in 40 presses");
}

/// The branch whose row holds keyboard focus: the name painted on the focused row's own line.
fn focused_branch(ctx: &egui::Context, state: &mut AppState, names: &[&str]) -> Option<String> {
	let shown = frame(ctx, state, Vec::new());
	let id = ctx.memory(|m| m.focused())?;
	let rect = ctx.read_response(id)?.rect;
	names
		.iter()
		.find(|name| text_at(&shown, name).is_some_and(|at| rect.contains(at)))
		.map(|name| name.to_string())
}

#[test]
fn one_arrow_press_moves_one_branch_and_stops_at_the_ends() {
	let names = ["branch-one", "branch-two", "branch-three", "branch-four"];
	let (ctx, mut state) = on_first_branch(&names);
	let selected = state.selected.clone();
	assert_eq!(
		focused_branch(&ctx, &mut state, &names).as_deref(),
		Some(names[0])
	);
	for (press, want) in [
		(Key::ArrowUp, 0),
		(Key::ArrowDown, 1),
		(Key::ArrowDown, 2),
		(Key::ArrowDown, 3),
		(Key::ArrowDown, 3),
		(Key::ArrowUp, 2),
		(Key::ArrowUp, 1),
		(Key::ArrowUp, 0),
		(Key::ArrowUp, 0),
	] {
		frame(&ctx, &mut state, key(press));
		assert_eq!(
			focused_branch(&ctx, &mut state, &names).as_deref(),
			Some(names[want]),
			"after {press:?}"
		);
		assert!(state.rows_focus, "a branch row still holds focus");
		assert_eq!(state.selected, selected, "the repository stays selected");
	}
}

#[test]
fn the_menu_key_opens_copy_branch_name_on_the_focused_branch() {
	let (ctx, mut state) = on_first_branch(&["main", "topic"]);
	let before = frame(&ctx, &mut state, Vec::new());
	assert!(
		!texts(&before).iter().any(|t| t == LABEL),
		"no menu before the Menu key"
	);
	frame(&ctx, &mut state, key(Key::Menu));
	let open = frame(&ctx, &mut state, Vec::new());
	let at = text_at(&open, LABEL)
		.unwrap_or_else(|| panic!("the Menu key did not open {LABEL:?}: {:?}", texts(&open)));
	let copied = commands(&ctx, &mut state, click(at));
	assert!(
		copied
			.iter()
			.any(|c| matches!(c, OutputCommand::CopyText(t) if t == "main" || t == "topic")),
		"the menu item copied a branch name: {copied:?}"
	);
}
