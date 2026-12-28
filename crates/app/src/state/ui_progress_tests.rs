//! The Progress screen (progress-screen), driven through the real frame: its button, the time and
//! the finding, what the charts say in words, the version marks and their box, and the keyboard.

use std::collections::BTreeMap;
use std::time::SystemTime;

use eframe::egui::epaint::ClippedShape;
use eframe::egui::{self, Event, Key, Pos2, Rect, Role, pos2, vec2};
use repose_core::config::Config;
use repose_core::git::history::History;
use repose_core::git::versions::{Release, Version};
use repose_core::progress_store::Progress;

use super::progress::{ProgressMsg, Sort};
use super::progress_time::{Span, date};
use super::ui_a11y_tests::{a11y_frame, find};
use super::ui_activity_tests::path_of;
use super::ui_frame::{run, screen_input};
use super::ui_harness::{click, key, repo, tab, text_at, texts};
use super::{AppState, View};

const TITLE: &str = "Progress of all repositories";

/// A frame tall enough for the chart and every lane.
fn frame(ctx: &egui::Context, state: &mut AppState, events: Vec<Event>) -> Vec<ClippedShape> {
	let mut input = screen_input(events);
	input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 900.0)));
	run(ctx, state, input).shapes
}

fn version(text: &str) -> Version {
	Version::parse(text).unwrap_or_else(|| panic!("{text}"))
}

/// `name` with `days` as commits on days before today, and `releases` as versions on such days.
fn read_as(state: &mut AppState, name: &str, days: &[(i64, u32)], releases: &[(&str, i64)]) {
	let today = state.today();
	let days: BTreeMap<i64, u32> = days.iter().map(|(ago, n)| (today - ago, *n)).collect();
	let releases = releases.iter().map(|(v, ago)| Release {
		version: version(v),
		day: today - ago,
	});
	let progress = Progress {
		history: History {
			tips: vec!["tip".into()],
			newest: days.keys().last().map(|d| d * 86_400),
			days,
		},
		files: Default::default(),
		releases: releases.collect(),
	};
	let path = path_of(state, name);
	state.progress.reads.insert(path, Ok(progress));
}

/// Four repositories: `a` with three versions, `b` busy long ago, `c` not readable, `d` unread.
fn shown() -> AppState {
	let mut state = AppState::new(Config::default());
	let t0 = SystemTime::now();
	state.merge_discovered(["a", "b", "c", "d"].map(|n| repo(n, t0)).to_vec());
	state.progress.shown = true;
	let versions = [("0.9.0", 500), ("1.0.0", 200), ("1.0.1", 100)];
	read_as(
		&mut state,
		"a",
		&[(0, 2), (100, 5), (150, 30), (400, 7)],
		&versions,
	);
	read_as(&mut state, "b", &[(300, 40)], &[]);
	let c = path_of(&state, "c");
	state.progress.reads.insert(c, Err("fatal: broken".into()));
	state.progress.answered = (3, 4);
	state
}

/// Paints until the layout has settled and returns what the last frame said.
fn said(ctx: &egui::Context, state: &mut AppState) -> Vec<String> {
	frame(ctx, state, Vec::new());
	texts(&frame(ctx, state, Vec::new()))
}

fn has(texts: &[String], part: &str) -> bool {
	texts.iter().any(|t| t.contains(part))
}

/// Clause 1: the button shows it in Activity's place, and a repository leaves it.
#[test]
fn the_button_shows_progress_and_a_repository_leaves_it() {
	let ctx = egui::Context::default();
	let mut state = shown();
	state.progress.shown = false;
	state.activity.shown = true;
	let shapes = frame(&ctx, &mut state, Vec::new());
	let button = text_at(&shapes, "Progress").unwrap_or_else(|| panic!("no Progress button"));
	frame(&ctx, &mut state, click(button));
	assert!(state.progress.shown && !state.activity.shown);
	assert!(has(&said(&ctx, &mut state), TITLE));
	state.select(path_of(&state, "a"));
	assert!(!state.progress.shown);
	state.show_progress(&ctx);
	state.show_activity(&ctx);
	assert!(state.activity.shown && !state.progress.shown);
}

/// Clauses 2, 3, 10 and 11: the chosen time decides the sum, and each repository has its words.
#[test]
fn the_charts_follow_the_time_and_every_state_has_words() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let year = said(&ctx, &mut state);
	assert!(has(&year, "77 commits, "), "{year:?}");
	assert!(has(&year, "busiest week: "), "{year:?}");
	assert!(has(&year, "Reading history, 3 of 4"), "{year:?}");
	for words in [
		"v1.0.1",
		"no version",
		"could not read",
		"reading…",
		"40/wk",
	] {
		assert!(has(&year, words), "{words}: {year:?}");
	}
	state.progress.span = Span::All;
	assert!(has(&said(&ctx, &mut state), "84 commits, "));
	state.progress.span = Span::Days30;
	let month = said(&ctx, &mut state);
	assert!(has(&month, "2 commits, "), "{month:?}");
	assert!(has(&month, "No commits in this time"), "{month:?}");
	state.progress.answered = (4, 4);
	let done = said(&ctx, &mut state);
	assert!(has(&done, "1 could not be read") && has(&done, "Read again"));
}

/// Clauses 9 and 10: what an earlier run kept shows at once and never replaces a newer read, and an
/// answer from a reading that was started over doesn't count.
#[test]
fn kept_numbers_show_until_the_repository_is_read() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let (a, d) = (path_of(&state, "a"), path_of(&state, "d"));
	let kept = |path| ProgressMsg::Kept {
		path,
		progress: Progress::default(),
	};
	state.merge_progress(kept(a.clone()));
	state.merge_progress(kept(d.clone()));
	assert!(
		state.progress.reads[&a]
			.as_ref()
			.is_ok_and(|p| p.releases.len() == 3)
	);
	assert!(state.progress.reads[&d].is_ok());
	assert!(has(&said(&ctx, &mut state), "Reading history, 3 of 4"));
	state.merge_progress(ProgressMsg::Read {
		serial: u64::MAX,
		path: a.clone(),
		result: Err("stale".into()),
	});
	assert!(state.progress.reads[&a].is_ok());
	// Leaving, or a scan, ends the reading: a read that gave up is no failure (Morticia #124311).
	let answer = |serial| ProgressMsg::Read {
		serial,
		path: a.clone(),
		result: Err("canceled".into()),
	};
	state.stop_progress();
	state.merge_progress(answer(0));
	assert!(state.progress.reads[&a].is_ok());
	state.merge_progress(answer(1));
	assert!(
		state.progress.reads[&a].is_err(),
		"the present reading's does count"
	);
}

/// Clause 2 and 4: finding, hiding and sorting; an unread or unreadable one is never hidden.
#[test]
fn lanes_are_found_hidden_and_sorted() {
	let mut state = shown();
	let names = |state: &AppState| -> String {
		let lanes = state.progress_lanes(state.progress_axis());
		lanes.into_iter().map(|l| l.name).collect()
	};
	assert_eq!(names(&state), "abcd", "newest first, the unread last");
	state.progress.span = Span::Days30;
	state.progress.hide_idle = true;
	assert_eq!(names(&state), "acd");
	state.progress.hide_idle = false;
	read_as(&mut state, "b", &[(300, 1)], &[("1.0.0", 3), ("1.0.1", 2)]);
	state.progress.sort = Sort::Versions;
	assert_eq!(names(&state), "bacd");
	state.progress.sort = Sort::Name;
	state.progress.find = " B ".into();
	assert_eq!(names(&state), "b");
	state.progress.span = Span::All;
	let first = state.progress_axis().week(state.today() - 300);
	assert_eq!(first, Some(0), "everything begins with what was found");
	let ctx = egui::Context::default();
	assert!(has(&said(&ctx, &mut state), "Commits per week, 1 found"));
}

/// Clause 7: a click on a mark opens the version with its facts; the changelog's entries follow,
/// an answer for another version is dropped, and Escape closes the box.
#[test]
fn a_mark_opens_its_version() {
	let ctx = egui::Context::default();
	let mut state = shown();
	frame(&ctx, &mut state, Vec::new());
	let shapes = frame(&ctx, &mut state, Vec::new());
	let label = text_at(&shapes, "v1").unwrap_or_else(|| panic!("no label on 1.0.0"));
	// As a finger does, the pointer leaves with the click.
	let mut tap = click(label - vec2(12.0, 0.0));
	tap.push(Event::PointerGone);
	frame(&ctx, &mut state, tap);
	let b = state.progress.version_box.clone();
	let b = b.unwrap_or_else(|| panic!("no box"));
	assert_eq!(b.version, version("1.0.0"));
	let day = date(state.today() - 200);
	assert_eq!(
		b.facts,
		format!("{day} · 7 commits and 300 days after v0.9.0")
	);
	let mut answer = |of: &str, note: &str| {
		state.merge_progress(ProgressMsg::Notes {
			path: b.path.clone(),
			version: version(of),
			result: Ok(vec![note.into()]),
		});
	};
	answer("1.0.0", "First real one");
	answer("1.0.1", "Not this");
	let texts = said(&ctx, &mut state);
	assert!(
		has(&texts, "a v1.0.0") && has(&texts, "• First real one"),
		"{texts:?}"
	);
	assert!(!has(&texts, "Not this"));
	frame(&ctx, &mut state, key(Key::Escape));
	assert!(state.progress.version_box.is_none());
	assert!(state.progress.shown, "Escape closes the box alone");
}

/// Clause 8: the pointer on a lane names that week there, and the line runs through all charts.
#[test]
fn the_pointer_names_its_week() {
	let ctx = egui::Context::default();
	let mut state = shown();
	frame(&ctx, &mut state, Vec::new());
	let shapes = frame(&ctx, &mut state, Vec::new());
	let label = text_at(&shapes, "v1").unwrap_or_else(|| panic!("no label on 1.0.0"));
	let moved = vec![Event::PointerMoved(label - vec2(12.0, 0.0))];
	frame(&ctx, &mut state, moved);
	let axis = state.progress_axis();
	assert_eq!(state.progress.week, axis.week(state.today() - 200));
	frame(&ctx, &mut state, vec![Event::PointerMoved(pos2(5.0, 5.0))]);
	frame(&ctx, &mut state, Vec::new());
	assert_eq!(state.progress.week, None, "it goes with the pointer");
}

/// Clause 12: the lanes are one Tab stop named by the lane and week; arrows move both without
/// touching the repository selection, and Enter opens a version or else the History.
#[test]
fn the_keyboard_walks_the_lanes() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let selected = state.selected.clone();
	frame(&ctx, &mut state, Vec::new());
	// The lanes are the one control as tall as four of them.
	let on_lanes = |ctx: &egui::Context| {
		let focused = ctx
			.memory(|m| m.focused())
			.and_then(|id| ctx.read_response(id));
		focused.is_some_and(|r| r.rect.height() == 200.0)
	};
	let mut stops = 0;
	while !on_lanes(&ctx) {
		stops += 1;
		assert!(stops < 60, "Tab never reaches the lanes");
		frame(&ctx, &mut state, tab());
	}
	find(&a11y_frame(&ctx, &mut state), Role::Grid, "a, Week of ");
	let last = state.progress_axis().weeks - 1;
	frame(&ctx, &mut state, key(Key::ArrowLeft));
	assert_eq!(state.progress.week, Some(last - 1));
	frame(&ctx, &mut state, key(Key::Home));
	assert_eq!(state.progress.week, Some(0));
	frame(&ctx, &mut state, key(Key::ArrowDown));
	assert_eq!(state.progress.row, 1);
	frame(&ctx, &mut state, key(Key::ArrowUp));
	assert_eq!((state.progress.row, &state.selected), (0, &selected));
	state.progress.week = state.progress_axis().week(state.today() - 100);
	frame(&ctx, &mut state, key(Key::Enter));
	let opened = state.progress.version_box.take().map(|b| b.version);
	assert_eq!(opened, Some(version("1.0.1")));
	frame(&ctx, &mut state, key(Key::Home));
	frame(&ctx, &mut state, key(Key::Enter));
	assert!(!state.progress.shown && state.view == View::History);
	assert_eq!(state.selected, Some(path_of(&state, "a")));
}
