//! Which Progress lanes are drawn and with what (progress-screen clauses 2, 4, 9 and 10,
//! progress-lines-of-code): what was kept and read, lines of code, finding, hiding and sorting.

use eframe::egui;
use repose_core::git::lines::{LineCount, LineHistory};
use repose_core::progress_store::Progress;

use super::AppState;
use super::progress::ProgressMsg;
use super::progress_lane::{LineKinds, Sort};
use super::progress_time::Span;
use super::ui_activity_tests::path_of;
use super::ui_progress_tests::{has, read_as, said, shown};

/// progress-lines-of-code clauses 1, 4 and 5: the lines now, their growth in the chosen time, which
/// kinds count, and the two sorts; a repository whose lines are unread says so.
#[test]
fn lines_of_code_are_shown_counted_and_sorted() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let today = state.today();
	let lines = |state: &mut AppState, name: &str, changes: &[(i64, i64, i64, i64)]| {
		let days = changes.iter().map(|&(ago, code, tests, documents)| {
			let count = LineCount {
				code,
				tests,
				documents,
			};
			(today - ago, count)
		});
		let days = days.collect();
		let path = path_of(state, name);
		let Some(Ok(progress)) = state.progress.reads.get_mut(&path) else {
			panic!("{name} is not read");
		};
		progress.lines = Some(LineHistory {
			tip: "tip".into(),
			days,
		});
	};
	lines(
		&mut state,
		"a",
		&[(400, 1_000, 0, 1_000), (100, -500, 1_500, 0)],
	);
	let texts = said(&ctx, &mut state);
	assert!(has(&texts, "v1.0.1 · 3,000 lines"), "{texts:?}");
	assert!(
		has(&texts, "+50% lines") && has(&texts, "37 commits"),
		"{texts:?}"
	);
	assert!(
		has(&texts, "no version · lines could not be read"),
		"{texts:?}"
	);
	state.progress.line_kinds = LineKinds::WithoutTests;
	let texts = said(&ctx, &mut state);
	assert!(
		has(&texts, "1,500 lines") && has(&texts, "−25% lines"),
		"{texts:?}"
	);
	state.progress.line_kinds = LineKinds::WithoutDocuments;
	assert!(has(&said(&ctx, &mut state), "2,000 lines"));
	lines(&mut state, "b", &[(300, 4_000, 0, 0)]);
	assert!(has(&said(&ctx, &mut state), "4,000 lines"));
	let names = |state: &AppState| -> String {
		let lanes = state.progress_lanes(state.progress_axis());
		lanes.into_iter().map(|l| l.name).collect()
	};
	state.progress.sort = Sort::Size;
	assert_eq!(names(&state), "bacd");
	read_as(&mut state, "b", &[(500, 1)], &[]);
	assert_eq!(names(&state), "abcd", "without its lines it comes after");
	state.progress.sort = Sort::Growth;
	assert_eq!(names(&state), "abcd");
	let b = path_of(&state, "b");
	state.progress.answered.remove(&b);
	assert!(has(&said(&ctx, &mut state), "reading lines…"));
}

/// Clauses 9 and 10: what an earlier run kept shows at once and never replaces a newer read, and an
/// answer from a reading that was started over doesn't count.
#[test]
fn kept_numbers_show_until_the_repository_is_read() {
	let ctx = egui::Context::default();
	let mut state = shown();
	let (a, d) = (path_of(&state, "a"), path_of(&state, "d"));
	let kept = |path| ProgressMsg::Early {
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

/// progress-screen clause 13, measured by hand and never in the gate: how long a frame takes to lay
/// out and paint 82 lanes over three years, without the graphics card's part.
/// `cargo test --release -p repose measure_a_frame -- --ignored --nocapture`
#[test]
#[ignore = "measures, and asserts nothing"]
fn measure_a_frame_of_82_lanes() {
	let ctx = egui::Context::default();
	let mut state = AppState::new(Default::default());
	let now = std::time::SystemTime::now();
	let names: Vec<String> = (0..82).map(|i| format!("repo-{i}")).collect();
	let rows = names.iter().map(|n| super::ui_harness::repo(n, now));
	state.merge_discovered(rows.collect());
	state.progress.shown = true;
	state.progress.span = Span::All;
	let days: Vec<(i64, u32)> = (0..1_095).map(|d| (d, 1 + d as u32 % 9)).collect();
	let texts: Vec<(String, i64)> = (0..100)
		.map(|i| (format!("1.{i}.0"), 1_090 - i * 10))
		.collect();
	let releases: Vec<(&str, i64)> = texts.iter().map(|(v, d)| (v.as_str(), *d)).collect();
	for name in &names {
		read_as(&mut state, name, &days, &releases);
	}
	for _ in 0..5 {
		said(&ctx, &mut state);
	}
	let start = std::time::Instant::now();
	for _ in 0..50 {
		said(&ctx, &mut state);
	}
	// Each `said` draws two frames.
	println!("{:.2} ms a frame", start.elapsed().as_secs_f64() * 10.0);
}
