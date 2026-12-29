//! Several versions of one day or one week (progress-screen clause 7, Morticia #124879): each can be
//! opened, by the mouse and by the keyboard.

use eframe::egui::{self, Event, Key, vec2};

use super::AppState;
use super::progress_time::date;
use super::ui_harness::{click, key, tab, text_at};
use super::ui_progress_tests::{frame, has, read_as, said, shown, version};

/// "a" with a version of its own, three on one day and one two days later.
fn several() -> AppState {
	let mut state = shown();
	read_as(
		&mut state,
		"a",
		&[(300, 3), (200, 7)],
		&[
			("0.9.0", 300),
			("0.9.1", 200),
			("1.0.0", 200),
			("1.0.1", 200),
		],
	);
	state
}

fn opened(state: &AppState) -> (String, String) {
	let b = state.progress.version_box.clone();
	let b = b.unwrap_or_else(|| panic!("no box"));
	(b.version.to_string(), b.facts)
}

fn hint(state: &AppState) -> String {
	let b = state.progress.version_box.as_ref();
	b.and_then(|b| b.hint()).unwrap_or_default()
}

fn focus_lanes(ctx: &egui::Context, state: &mut AppState) {
	let on_lanes = |ctx: &egui::Context| {
		let focused = ctx
			.memory(|m| m.focused())
			.and_then(|id| ctx.read_response(id));
		focused.is_some_and(|r| r.rect.height() == 232.0)
	};
	for stops in 0.. {
		if on_lanes(ctx) {
			break;
		}
		assert!(stops < 60, "Tab never reaches the lanes");
		frame(ctx, state, tab());
	}
}

#[test]
fn each_version_of_a_day_opens_by_another_click() {
	let ctx = egui::Context::default();
	let mut state = several();
	frame(&ctx, &mut state, Vec::new());
	let shapes = frame(&ctx, &mut state, Vec::new());
	let label = text_at(&shapes, "v1").unwrap_or_else(|| panic!("no label on 1.0.0"));
	let day = date(state.today() - 200);
	for (name, facts) in [
		("v1.0.0", format!("{day} · the same day as v0.9.1")),
		("v1.0.1", format!("{day} · the same day as v1.0.0")),
		(
			"v0.9.1",
			format!("{day} · 7 commits and 100 days after v0.9.0"),
		),
		("v1.0.0", format!("{day} · the same day as v0.9.1")),
	] {
		let mut tap = click(label - vec2(12.0, 0.0));
		tap.push(Event::PointerGone);
		frame(&ctx, &mut state, tap);
		frame(&ctx, &mut state, Vec::new());
		assert_eq!(opened(&state), (name.into(), facts));
	}
	assert!(has(
		&said(&ctx, &mut state),
		"Click or press Enter again for v1.0.1."
	));
	let mut other = click(label + vec2(0.0, 300.0));
	other.push(Event::PointerGone);
	frame(&ctx, &mut state, other);
	assert!(
		state
			.progress
			.version_box
			.is_none_or(|b| b.version != version("1.0.1")),
		"a click elsewhere doesn't go on"
	);
}

#[test]
fn each_version_of_a_week_opens_by_another_enter() {
	let ctx = egui::Context::default();
	let mut state = several();
	frame(&ctx, &mut state, Vec::new());
	focus_lanes(&ctx, &mut state);
	state.progress.week = state.progress_axis().week(state.today() - 200);
	for name in ["v1.0.0", "v1.0.1", "v0.9.1", "v1.0.0"] {
		frame(&ctx, &mut state, key(Key::Enter));
		frame(&ctx, &mut state, Vec::new());
		assert_eq!(opened(&state).0, name);
	}
	state.progress.week = state.progress_axis().week(state.today() - 300);
	frame(&ctx, &mut state, key(Key::Enter));
	assert_eq!(opened(&state).0, "v0.9.0");
	assert!(
		!has(&said(&ctx, &mut state), "again for"),
		"it stands alone"
	);
}

/// Roger #124898 and #124910: what the box promises comes, whichever way it was opened, and the pointer
/// resting on the mark doesn't take Enter away.
#[test]
fn the_box_keeps_its_promise_by_click_and_by_enter() {
	let ctx = egui::Context::default();
	let mut state = several();
	let axis = state.progress_axis();
	let monday = state.today() - axis.monday(20);
	let day = [("1.0.0", monday), ("1.0.1", monday)];
	read_as(&mut state, "a", &[(monday, 7)], &day);
	focus_lanes(&ctx, &mut state);
	let shapes = frame(&ctx, &mut state, Vec::new());
	let label = text_at(&shapes, "v1").unwrap_or_else(|| panic!("no label on 1.0.0"));
	let mark = label - vec2(12.0, 0.0);
	// One more on the Saturday of that week.
	let week = [day[0], day[1], ("1.0.2", monday - 5)];
	read_as(&mut state, "a", &[(monday, 7)], &week);
	let then = |state: &mut AppState, events: Vec<Event>, name: &str, promise: &str| {
		frame(&ctx, state, events);
		frame(&ctx, state, Vec::new());
		assert_eq!(
			(opened(state).0.as_str(), hint(state).as_str()),
			(name, promise)
		);
	};
	let both = |v: &str| format!("Click or press Enter again for {v}.");
	let enter = |v: &str| format!("Press Enter again for {v}.");
	// A click stays with its mark's two versions, and Enter with it.
	then(&mut state, click(mark), "v1.0.0", &both("v1.0.1"));
	then(&mut state, key(Key::Enter), "v1.0.1", &both("v1.0.0"));
	then(&mut state, click(mark), "v1.0.0", &both("v1.0.1"));
	// Enter alone goes through the week, and doesn't promise what a click on a mark would do.
	state.progress.version_box = None;
	then(&mut state, key(Key::Enter), "v1.0.0", &enter("v1.0.2"));
	then(&mut state, key(Key::Enter), "v1.0.2", &enter("v1.0.1"));
	then(&mut state, click(mark), "v1.0.0", &both("v1.0.1"));
}
