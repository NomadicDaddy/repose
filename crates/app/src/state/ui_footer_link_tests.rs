//! footer-repository-link: the footer's build line opens repose's project page in the browser,
//! which links on to the repository (Phillip #72950). Its text and place are unchanged; it is
//! muted at rest with no underline and takes the brighter text colour, an underline and the
//! pointing hand on hover, with the destination as its tooltip; a click, Enter or Space opens
//! exactly the one constant page; Tab reaches it after the panes, shows the accent outline and
//! names it a link.

use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::{self, CursorIcon, Event, Key, OutputCommand, Pos2, Rect};
use repose_core::config::Config;

use super::AppState;
use super::ui_frame::{self, screen_input};
use super::ui_harness::{SCREEN, all_rects, click, key, tab, text_at, texts};
use crate::screens::footer::{self, FOOTER_HEIGHT, PROJECT_PAGE};
use crate::theme::{ACCENT, MUTED, TEXT};

fn line() -> String {
	footer::build_info(crate::platform::cached_zone().as_ref())
}

/// One frame at `time`, returning what it painted and what it asked the platform for.
fn run(
	ctx: &egui::Context,
	state: &mut AppState,
	events: Vec<Event>,
	time: f64,
) -> (Vec<ClippedShape>, egui::PlatformOutput) {
	let input = egui::RawInput {
		time: Some(time),
		..screen_input(events)
	};
	let out = ui_frame::run(ctx, state, input);
	(out.shapes, out.platform_output)
}

fn opened(output: &egui::PlatformOutput) -> Vec<String> {
	output
		.commands
		.iter()
		.filter_map(|c| match c {
			OutputCommand::OpenUrl(open) => Some(open.url.clone()),
			_ => None,
		})
		.collect()
}

/// The build line's painted rect and the colour it was painted in.
fn painted(shapes: &[ClippedShape], text: &str) -> Option<(Rect, egui::Color32)> {
	fn walk(shape: &Shape, text: &str) -> Option<(Rect, egui::Color32)> {
		match shape {
			Shape::Vec(inner) => inner.iter().find_map(|s| walk(s, text)),
			Shape::Text(t) if t.galley.text() == text => {
				let colour = t.override_text_color.unwrap_or(t.fallback_color);
				Some((t.galley.rect.translate(t.pos.to_vec2()), colour))
			}
			_ => None,
		}
	}
	shapes.iter().find_map(|c| walk(&c.shape, text))
}

/// Horizontal line segments drawn along the bottom edge of `under`, the underline.
fn underlines(shapes: &[ClippedShape], under: Rect) -> usize {
	fn walk(shape: &Shape, under: Rect, n: &mut usize) {
		match shape {
			Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, under, n)),
			Shape::LineSegment { points, .. } => {
				let [a, b] = *points;
				let flat = (a.y - b.y).abs() < 0.01;
				let along = (a.y - under.bottom()).abs() <= 1.5;
				let spans =
					a.x.min(b.x) <= under.left() + 1.0 && a.x.max(b.x) >= under.right() - 1.0;
				if flat && along && spans {
					*n += 1;
				}
			}
			_ => {}
		}
	}
	let mut n = 0;
	shapes.iter().for_each(|c| walk(&c.shape, under, &mut n));
	n
}

#[test]
fn the_line_keeps_its_text_and_place_and_reads_as_a_link_on_hover() {
	let mut state = AppState::new(Config::default());
	let ctx = egui::Context::default();
	let text = line();
	let (shapes, out) = run(&ctx, &mut state, Vec::new(), 0.0);
	let (rect, colour) =
		painted(&shapes, &text).unwrap_or_else(|| panic!("no build line in {:?}", texts(&shapes)));
	assert!(
		rect.top() >= SCREEN.y - FOOTER_HEIGHT,
		"on the bottom row: {rect:?}"
	);
	assert!(
		rect.right() > SCREEN.x - 20.0,
		"at the right of the row: {rect:?}"
	);
	assert_eq!(colour, MUTED.get(), "muted at rest");
	assert_eq!(underlines(&shapes, rect), 0, "no underline at rest");
	assert_ne!(out.cursor_icon, CursorIcon::PointingHand, "no hand at rest");

	let at = rect.center();
	let mut hand = false;
	let mut tip = false;
	let mut hovered = None;
	// One move onto the line, then frames resting there while time passes, so egui's tooltip
	// delay runs out.
	for i in 1..=20 {
		let events = if i == 1 {
			vec![Event::PointerMoved(at)]
		} else {
			Vec::new()
		};
		let (shapes, out) = run(&ctx, &mut state, events, f64::from(i) * 0.1);
		hand |= out.cursor_icon == CursorIcon::PointingHand;
		tip |= text_at(&shapes, PROJECT_PAGE).is_some();
		if hovered.is_none() {
			hovered = painted(&shapes, &text).map(|(r, c)| (c, underlines(&shapes, r)));
		}
	}
	assert_eq!(
		hovered,
		Some((TEXT.get(), 1)),
		"hover takes the brighter text colour and one underline"
	);
	assert!(hand, "the pointing hand shows over the line");
	assert!(tip, "the tooltip names {PROJECT_PAGE}");
}

#[test]
fn a_click_opens_exactly_the_project_page_once() {
	let mut state = AppState::new(Config::default());
	let ctx = egui::Context::default();
	let (shapes, out) = run(&ctx, &mut state, Vec::new(), 0.0);
	assert!(opened(&out).is_empty(), "nothing opens unasked");
	let at: Pos2 = text_at(&shapes, &line())
		.unwrap_or_else(|| panic!("no build line in {:?}", texts(&shapes)));
	let (_, out) = run(&ctx, &mut state, click(at), 0.5);
	assert_eq!(opened(&out), [PROJECT_PAGE], "one click, one page");
	let (_, out) = run(&ctx, &mut state, Vec::new(), 1.0);
	assert!(opened(&out).is_empty(), "nothing more after the click");
}

/// Tabs from a fresh frame until the build line holds focus, returning the Tab presses it took
/// and the frame time reached.
fn tab_to_line(ctx: &egui::Context, state: &mut AppState) -> (usize, f64) {
	let text = line();
	run(ctx, state, Vec::new(), 0.0);
	let mut time = 0.0;
	for presses in 1..=40 {
		time += 0.1;
		let (_, out) = run(ctx, state, tab(), time);
		let focused = out.events.iter().any(|e| {
			matches!(e, egui::output::OutputEvent::FocusGained(w)
				if w.role == egui::Role::Link && w.label.as_deref() == Some(text.as_str()))
		});
		if focused {
			return (presses, time);
		}
	}
	panic!("Tab did not reach the build line in 40 presses");
}

/// One Event::Key for `k`, pressed or released, a repeat or not.
fn key_event(k: Key, pressed: bool, repeat: bool) -> Event {
	Event::Key {
		key: k,
		physical_key: None,
		pressed,
		repeat,
		modifiers: egui::Modifiers::default(),
	}
}

/// Tab reaches the build line after the panes, never first; with focus it shows the accent
/// outline and is named a link, and Enter and Space each open the project page once.
#[test]
fn tab_reaches_the_line_last_and_enter_or_space_opens_it() {
	let mut state = AppState::new(Config::default());
	let ctx = egui::Context::default();
	let text = line();
	let (presses, mut time) = tab_to_line(&ctx, &mut state);
	assert!(presses > 1, "the build line is not the first stop");
	time += 0.1;
	let (shapes, _) = run(&ctx, &mut state, Vec::new(), time);
	let (rect, _) =
		painted(&shapes, &text).unwrap_or_else(|| panic!("no build line in {:?}", texts(&shapes)));
	let accent = ACCENT.get();
	assert!(
		all_rects(&shapes)
			.iter()
			.any(|(r, _, s)| s.color == accent && r.contains_rect(rect)),
		"focus shows the accent outline around the line"
	);
	for (k, t) in [(Key::Enter, 0.1), (Key::Space, 0.2)] {
		let (_, out) = run(&ctx, &mut state, key(k), time + t);
		assert_eq!(opened(&out), [PROJECT_PAGE], "{k:?} on the focused line");
	}
}

/// Roger 5Q-1 on 06e73a8: egui counts a key repeat as a press, so a held Enter or Space must not
/// hand the page off again on each repeat frame. One press, one hand-off.
#[test]
fn holding_enter_or_space_opens_the_project_page_once() {
	let mut state = AppState::new(Config::default());
	let ctx = egui::Context::default();
	let (_, mut time) = tab_to_line(&ctx, &mut state);
	for k in [Key::Enter, Key::Space] {
		time += 0.1;
		let (_, out) = run(&ctx, &mut state, vec![key_event(k, true, false)], time);
		assert_eq!(opened(&out), [PROJECT_PAGE], "{k:?} pressed opens once");
		for _ in 0..5 {
			time += 0.05;
			let (_, out) = run(&ctx, &mut state, vec![key_event(k, true, true)], time);
			assert!(
				opened(&out).is_empty(),
				"{k:?} held: a repeat opens nothing"
			);
		}
		time += 0.1;
		let (_, out) = run(&ctx, &mut state, vec![key_event(k, false, false)], time);
		assert!(opened(&out).is_empty(), "{k:?} released opens nothing");
	}
}

/// A screen reader's Click on the link opens the project page once, with no keyboard focus needed.
#[test]
fn a_screen_reader_click_opens_the_project_page_once() {
	use egui::accesskit::{Action, ActionRequest, TreeId};

	let mut state = AppState::new(Config::default());
	let ctx = egui::Context::default();
	run(&ctx, &mut state, Vec::new(), 0.0);
	let request = ActionRequest {
		action: Action::Click,
		target_tree: TreeId::ROOT,
		target_node: footer::link_id().accesskit_id(),
		data: None,
	};
	let (_, out) = run(
		&ctx,
		&mut state,
		vec![Event::AccessKitActionRequest(request)],
		0.5,
	);
	assert_eq!(opened(&out), [PROJECT_PAGE], "one Click, one page");
	let (_, out) = run(&ctx, &mut state, Vec::new(), 1.0);
	assert!(opened(&out).is_empty(), "nothing more after it");
}
