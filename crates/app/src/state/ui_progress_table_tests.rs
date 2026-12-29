//! progress-table-and-zoom, driven through the real frame: the table's cells, sorting and keys, and
//! zooming by a drag and by the keyboard with every way back.

use std::collections::BTreeMap;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use repose_core::git::lines::{LineCount, LineHistory};

use super::progress_lane::{Column, View};
use super::progress_time::{Span, date};
use super::ui_activity_tests::path_of;
use super::ui_harness::{click, key, tab, text_at};
use super::ui_progress_tests::{frame, has, said, shown};
use super::{AppState, View as Pane};

fn with_lines(state: &mut AppState, name: &str, changes: &[(i64, i64)]) {
	let today = state.today();
	let day = |&(ago, code): &(i64, i64)| {
		let count = LineCount {
			code,
			..LineCount::default()
		};
		(today - ago, count)
	};
	let days: BTreeMap<i64, LineCount> = changes.iter().map(day).collect();
	let path = path_of(state, name);
	if let Some(Ok(progress)) = state.progress.reads.get_mut(&path) {
		let tip = "tip".into();
		progress.lines = Some(LineHistory { tip, days });
	}
}

/// `a` grew from 2,000 to 3,000 lines and has versions, `b` is new with 5,000, `c` can't be read and
/// `d` isn't yet.
fn table() -> AppState {
	let mut state = shown();
	with_lines(&mut state, "a", &[(400, 2_000), (100, 1_000)]);
	with_lines(&mut state, "b", &[(300, 5_000)]);
	state.progress.view = View::Table;
	state
}

/// The names in the order the table paints them.
fn order(ctx: &egui::Context, state: &mut AppState) -> String {
	frame(ctx, state, Vec::new());
	let shapes = frame(ctx, state, Vec::new());
	let mut names: Vec<(f32, &str)> = Vec::new();
	for shape in &shapes {
		if let egui::Shape::Text(t) = &shape.shape
			&& let Some(name) = ["a", "b", "c", "d"].iter().find(|n| **n == t.galley.text())
			&& (300.0..340.0).contains(&t.pos.x)
		{
			names.push((t.pos.y, name));
		}
	}
	names.sort_by(|a, b| a.0.total_cmp(&b.0));
	names.into_iter().map(|(_, n)| n).collect()
}

/// Clauses 1, 2 and 5: the cells, and each column both ways with the unknown always last.
#[test]
fn the_table_shows_and_sorts_every_column() {
	let ctx = egui::Context::default();
	let mut state = table();
	assert_eq!(order(&ctx, &mut state), "bacd", "growth, highest first");
	let texts = said(&ctx, &mut state);
	for cell in [
		"v1.0.1",
		"none",
		"unread",
		"reading…",
		"3,000",
		"+1,000 (+50%)",
		"+5,000 (new)",
		"37",
		"100 days ago",
		"no version",
	] {
		assert!(texts.iter().any(|t| t == cell), "{cell}: {texts:?}");
	}
	let press = |state: &mut AppState, title: &str| {
		let shapes = frame(&ctx, state, Vec::new());
		let at = text_at(&shapes, title).unwrap_or_else(|| panic!("no title {title}"));
		frame(&ctx, state, click(at));
	};
	press(&mut state, "Growth ▾");
	assert_eq!(state.progress.table_sort, (Column::Growth, false));
	press(&mut state, "Repository");
	assert_eq!(state.progress.table_sort, (Column::Name, false));
	press(&mut state, "Commits");
	assert_eq!(state.progress.table_sort, (Column::Commits, true));
	assert_eq!(order(&ctx, &mut state), "bacd");
	state.progress.table_sort = (Column::Growth, false);
	assert_eq!(order(&ctx, &mut state), "abcd", "the unknown stay last");
	state.progress.find = "a".into();
	assert_eq!(order(&ctx, &mut state), "a");
}

/// Clause 3: a click or Enter opens the History of the row, not of the lane at that place.
#[test]
fn a_row_opens_its_history() {
	let ctx = egui::Context::default();
	let mut state = table();
	let on_rows = |ctx: &egui::Context| {
		let focused = ctx
			.memory(|m| m.focused())
			.and_then(|id| ctx.read_response(id));
		focused.is_some_and(|r| r.rect.height() == 120.0)
	};
	let mut stops = 0;
	while !on_rows(&ctx) {
		stops += 1;
		assert!(stops < 60, "Tab never reaches the rows");
		frame(&ctx, &mut state, tab());
	}
	let shapes = frame(&ctx, &mut state, Vec::new());
	// The pointer resting on another row doesn't take Enter away.
	let first = text_at(&shapes, "5,000").unwrap_or_else(|| panic!("no first row"));
	frame(&ctx, &mut state, vec![Event::PointerMoved(first)]);
	frame(&ctx, &mut state, key(Key::ArrowDown));
	frame(&ctx, &mut state, key(Key::Enter));
	assert_eq!(state.selected, Some(path_of(&state, "a")), "the second row");
	assert!(state.view == Pane::History && !state.progress.shown);
}

/// The chart's middle line, somewhere on its plot.
fn on_chart(ctx: &egui::Context, state: &mut AppState) -> Pos2 {
	frame(ctx, state, Vec::new());
	let shapes = frame(ctx, state, Vec::new());
	let title = "Commits per week, all repositories";
	let at = text_at(&shapes, title).unwrap_or_else(|| panic!("no chart"));
	Pos2::new(650.0, at.y + 90.0)
}

/// Clause 4: a drag shows only the weeks it passed in every chart; the button and Escape lead back.
#[test]
fn a_drag_zooms_and_there_is_a_way_back() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let from = on_chart(&ctx, &mut state);
	let button = |pos, pressed| Event::PointerButton {
		pos,
		button: PointerButton::Primary,
		pressed,
		modifiers: Modifiers::default(),
	};
	let drag = |state: &mut AppState| {
		let to = from + vec2(120.0, 5.0);
		frame(
			&ctx,
			state,
			vec![Event::PointerMoved(from), button(from, true)],
		);
		frame(
			&ctx,
			state,
			vec![Event::PointerMoved(from + vec2(40.0, 0.0))],
		);
		frame(&ctx, state, vec![Event::PointerMoved(to)]);
		assert!(state.progress.marked.is_some_and(|(a, b)| a < b));
		frame(&ctx, state, vec![button(to, false)]);
	};
	let year = state.progress_axis();
	drag(&mut state);
	let part = state.progress_axis();
	assert!(part.weeks > 1 && part.weeks < 15, "{part:?}");
	assert!(part.start > year.start && part.running.is_none());
	let texts = said(&ctx, &mut state);
	let end = date(part.monday(part.weeks) - 1);
	assert!(
		has(&texts, &format!("{} to {end}", date(part.start))),
		"{texts:?}"
	);
	let shapes = frame(&ctx, &mut state, Vec::new());
	let back = text_at(&shapes, "Back to 1 year").unwrap_or_else(|| panic!("no way back"));
	frame(&ctx, &mut state, click(back));
	assert_eq!(state.progress_axis(), year);
	drag(&mut state);
	frame(&ctx, &mut state, key(Key::Escape));
	assert_eq!(state.progress_axis(), year);
	drag(&mut state);
	let shapes = frame(&ctx, &mut state, Vec::new());
	let whole = text_at(&shapes, "30 days").unwrap_or_else(|| panic!("no 30 days"));
	frame(&ctx, &mut state, click(whole));
	assert!(state.progress.zoom.is_none() && state.progress.span == Span::Days30);
}

/// Clause 4 by keyboard: Shift with the arrows marks, Enter zooms, a move without Shift lets go.
#[test]
fn shift_and_enter_zoom() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let at = on_chart(&ctx, &mut state);
	let mut stops = 0;
	while !ctx
		.memory(|m| m.focused())
		.and_then(|id| ctx.read_response(id))
		.is_some_and(|r| r.rect.contains(at))
	{
		stops += 1;
		assert!(stops < 60, "Tab never reaches the chart");
		frame(&ctx, &mut state, tab());
	}
	let shifted = |state: &mut AppState, k: Key| {
		let mut events = vec![Event::ModifiersChanged(Modifiers::SHIFT)];
		events.extend(key(k));
		frame(&ctx, state, events);
		frame(&ctx, state, vec![Event::ModifiersChanged(Modifiers::NONE)]);
	};
	frame(&ctx, &mut state, Vec::new());
	state.progress.week = Some(20);
	shifted(&mut state, Key::ArrowLeft);
	shifted(&mut state, Key::ArrowLeft);
	let axis = state.progress_axis();
	let marked = (axis.monday(20), axis.monday(18));
	assert_eq!(state.progress.marked, Some(marked));
	frame(&ctx, &mut state, key(Key::ArrowLeft));
	assert_eq!(state.progress.marked, None);
	shifted(&mut state, Key::ArrowRight);
	frame(&ctx, &mut state, key(Key::Enter));
	assert_eq!(state.progress_axis().weeks, 2);
}

/// Morticia #124390: an Escape that leaves the search box is that box's own; the next one leads back.
#[test]
fn escape_in_the_search_box_keeps_the_zoom() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let today = state.today();
	state.progress.zoom = Some((today - 70, today - 35));
	frame(&ctx, &mut state, Vec::new());
	let shapes = frame(&ctx, &mut state, Vec::new());
	let find = text_at(&shapes, "Find in the charts").unwrap_or_else(|| panic!("no search box"));
	frame(&ctx, &mut state, click(find));
	frame(&ctx, &mut state, Vec::new());
	assert!(state.text_focus, "the box has the focus");
	frame(&ctx, &mut state, key(Key::Escape));
	assert!(
		state.progress.zoom.is_some(),
		"the first Escape leaves the box"
	);
	frame(&ctx, &mut state, Vec::new());
	frame(&ctx, &mut state, key(Key::Escape));
	assert!(state.progress.zoom.is_none(), "the second leads back");
}
