//! audit-performance-1795318837: Activity's history walks start only once the status pass is done,
//! at start-up and after Refresh, so they never hold read permits the status reads need. Every
//! walk goes through read_activity, which raises the serial before it spawns anything, so the
//! serial counts the walks started. Driven through the real pump with the scan's own messages.
//! The fixture's paths are under %TEMP%\repose-ui, which no test creates, so a walk's spawn fails
//! on the missing folder before any git runs; nothing here asserts what a walk returns.

use std::time::SystemTime;

use eframe::egui;

use super::ui_activity_tests::fleet;
use super::ui_harness::repo;
use super::{AppState, Msg};

/// Shown on Activity with three repositories listed, a scan under way at a new generation.
fn scanning_on_activity() -> AppState {
	let mut state = fleet();
	state.activity.shown = true;
	begin_scan(&mut state);
	state
}

/// What start_scan does to the state, without starting the threads.
fn begin_scan(state: &mut AppState) {
	state.generation += 1;
	state.scanning = true;
}

/// Sends one scan message at the current generation and pumps it; returns the serial after.
fn deliver(ctx: &egui::Context, state: &mut AppState, msg: Msg) -> u64 {
	assert!(
		state.tx.send(msg).is_ok(),
		"the state holds its own receiver"
	);
	state.pump(ctx);
	state.activity.serial
}

fn discovered(state: &AppState) -> Msg {
	let t0 = SystemTime::now();
	let repos = ["a", "b", "c"].map(|n| repo(n, t0)).to_vec();
	Msg::Discovered(state.generation, repos)
}

/// Discovered starts no walk, Done starts exactly one, and the backstop's PassDone none.
fn walks_start_on_done_only(ctx: &egui::Context, state: &mut AppState) {
	let before = state.activity.serial;
	let msg = discovered(state);
	assert_eq!(
		deliver(ctx, state, msg),
		before,
		"no walk while statuses read"
	);
	let g = state.generation;
	assert_eq!(deliver(ctx, state, Msg::Done(g, Some(0))), before + 1);
	assert!(!state.scanning);
	assert_eq!(deliver(ctx, state, Msg::PassDone(g, Some(0))), before + 1);
}

#[test]
fn start_up_walks_activity_once_the_status_pass_is_done() {
	let ctx = egui::Context::default();
	let mut state = scanning_on_activity();
	walks_start_on_done_only(&ctx, &mut state);
}

#[test]
fn refresh_walks_activity_once_its_status_pass_is_done() {
	let ctx = egui::Context::default();
	let mut state = scanning_on_activity();
	walks_start_on_done_only(&ctx, &mut state);
	begin_scan(&mut state);
	walks_start_on_done_only(&ctx, &mut state);
}

/// A Done that arrives while a repository is shown instead walks nothing (Morticia build-in 2).
#[test]
fn done_walks_nothing_while_activity_is_hidden() {
	let ctx = egui::Context::default();
	let mut state = fleet();
	begin_scan(&mut state);
	let before = state.activity.serial;
	let g = state.generation;
	assert_eq!(deliver(&ctx, &mut state, Msg::Done(g, Some(0))), before);
	assert!(!state.scanning);
}

/// A Done from a scan a newer one has replaced (a settings change mid-scan) is dropped: no walk,
/// and the newer scan is still running (Morticia build-in 3).
#[test]
fn a_stale_done_walks_nothing() {
	let ctx = egui::Context::default();
	let mut state = scanning_on_activity();
	let stale = state.generation;
	begin_scan(&mut state);
	let before = state.activity.serial;
	assert_eq!(deliver(&ctx, &mut state, Msg::Done(stale, Some(0))), before);
	assert!(state.scanning);
	let g = state.generation;
	assert_eq!(deliver(&ctx, &mut state, Msg::Done(g, Some(0))), before + 1);
}

/// The Activity button mid-scan shows the screen and leaves the walk to the scan's Done; with no
/// scan running it walks at once.
#[test]
fn the_activity_button_waits_for_a_scan_in_progress() {
	let ctx = egui::Context::default();
	let mut state = fleet();
	begin_scan(&mut state);
	let before = state.activity.serial;
	state.show_activity(&ctx);
	assert!(state.activity.shown);
	assert_eq!(state.activity.serial, before, "no walk during the scan");
	let g = state.generation;
	assert_eq!(deliver(&ctx, &mut state, Msg::Done(g, Some(0))), before + 1);
	state.show_activity(&ctx);
	assert_eq!(
		state.activity.serial,
		before + 2,
		"a walk at once when idle"
	);
}
