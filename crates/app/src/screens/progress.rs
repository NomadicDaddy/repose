//! The Progress screen (progress-screen): every repository's commits, versions and lines of code over months or
//! its whole life. This file has the title and the choices above the charts; the chart of all
//! commits is in progress_chart.rs, the lanes in progress_lanes.rs.

use eframe::egui::{self, RichText, Ui};

use super::{
	a11y, count_label, focus_scroll, progress_box, progress_chart, progress_lanes, progress_table,
	progress_zoom,
};
use crate::state::AppState;
use crate::state::progress_lane::{LineKinds, Sort, View};
use crate::state::progress_time::Span;
use crate::theme::*;

/// What "Lines" counts.
const LINES_HELP: &str = "The lines of all text files on the main branch, blank ones included. Files \
	git treats as binary, lock files, minified files and the folders node_modules, vendor and dist \
	don't count. Tests are files in a test, spec or e2e folder, or named like login.test.ts, \
	login.spec.ts, test_login.py or login_test.go. Documents are .md, .mdx, .txt, .rst and .adoc \
	files and everything in the top folder docs or doc.";

pub fn show(ui: &mut Ui, state: &mut AppState) {
	let title = RichText::new("Progress of all repositories");
	ui.label(title.size(TEXT_DETAIL_TITLE).color(TEXT_BRIGHT));
	reading_line(ui, state);
	ui.add_space(8.0);
	choices(ui, state);
	ui.add_space(12.0);
	// The local date is known a moment after the start, as in Activity; weeks wait for it.
	if state.utc_offset.is_none() && state.scanning {
		return;
	}
	let axis = state.progress_axis();
	let lanes = state.progress_lanes(axis);
	// Each chart that has the pointer or the focus says which week it is on; the line through all
	// charts follows on the same frame it was said, or the next for a chart drawn before it.
	let week = state.progress.week.take().filter(|w| *w < axis.weeks);
	ui.scope(|ui| {
		// A solid bar takes its own lane beside the charts, as in Activity.
		ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
		egui::ScrollArea::vertical()
			.auto_shrink(false)
			.show(ui, |ui| {
				let columns = progress_lanes::Columns::new(ui.available_width());
				progress_chart::show(ui, state, &lanes, axis, columns, week);
				ui.add_space(12.0);
				lane_choices(ui, state);
				if lanes.is_empty() {
					nothing(ui, state);
				} else if state.progress.view == View::Table {
					progress_table::show(ui, state, &lanes);
				} else {
					progress_lanes::show(ui, state, &lanes, axis, columns, week);
				}
				focus_scroll::reveal(ui, "progress");
			});
	});
	if state.progress.week != week {
		ui.ctx().request_repaint();
	}
	progress_box::show(ui, state);
}

/// Why there is no lane and no row.
fn nothing(ui: &mut Ui, state: &AppState) {
	let text = if state.repos.is_empty() {
		"No repositories listed yet."
	} else {
		"No repository matches."
	};
	ui.label(RichText::new(text).color(MUTED));
}

/// How far the reading is, and what couldn't be read, with a way to try again.
fn reading_line(ui: &mut Ui, state: &mut AppState) {
	let (answered, asked) = (state.progress.answered.len(), state.progress.asked);
	let failed = state.progress.reads.values().filter(|r| r.is_err()).count();
	let text = if state.scanning || answered < asked {
		format!(
			"Reading history, {answered} of {}",
			asked.max(state.repos.len())
		)
	} else {
		let repos = count_label(asked, "repository", "repositories");
		format!("{repos} · Saved refs; no fetch")
	};
	ui.horizontal_wrapped(|ui| {
		let shown = ui.label(RichText::new(&text).size(TEXT_META).color(MUTED));
		a11y::live(&shown, &text);
		if failed > 0 && answered == asked {
			let note = format!("{failed} could not be read");
			ui.label(RichText::new(note).size(TEXT_META).color(WARN));
			if ui.button("Read again").clicked() {
				let ctx = ui.ctx().clone();
				state.read_progress(&ctx);
			}
		}
	});
}

fn choices(ui: &mut Ui, state: &mut AppState) {
	ui.horizontal_wrapped(|ui| {
		let spans = [
			(Span::Days30, "30 days"),
			(Span::Days90, "90 days"),
			(Span::Year, "1 year"),
			(Span::All, "Everything"),
		];
		// A look at a part ends with a choice of the whole, also of the one it is a part of.
		if pick(ui, &mut state.progress.span, &spans) {
			state.progress.zoom = None;
			state.progress.marked = None;
		}
		progress_zoom::back(ui, state);
		ui.separator();
		let edit = egui::TextEdit::singleline(&mut state.progress.find)
			.hint_text("Find in the charts")
			.desired_width(150.0);
		let find = ui.add(edit).accessible_name("Find in the charts");
		// It gives focus up at Escape before this runs, and that Escape is its own.
		if find.has_focus() || find.lost_focus() {
			state.text_focus = true;
		}
		ui.checkbox(&mut state.progress.hide_idle, "Hide those without commits");
		ui.separator();
		heading(ui, "Lines").on_hover_text(LINES_HELP);
		let kinds = [
			(LineKinds::All, "All"),
			(LineKinds::WithoutTests, "Without tests"),
			(LineKinds::WithoutDocuments, "Without documents"),
		];
		pick(ui, &mut state.progress.line_kinds, &kinds);
	});
}

/// Lanes or table, and how the lanes are sorted and scaled; the table sorts by its titles.
fn lane_choices(ui: &mut Ui, state: &mut AppState) {
	ui.horizontal_wrapped(|ui| {
		let views = [(View::Lanes, "Lanes"), (View::Table, "Table")];
		pick(ui, &mut state.progress.view, &views);
		if state.progress.view == View::Table {
			return;
		}
		ui.separator();
		heading(ui, "Sort by");
		let sorts = [
			(Sort::Newest, "Newest activity"),
			(Sort::Size, "Size"),
			(Sort::Growth, "Growth"),
			(Sort::Versions, "Versions"),
			(Sort::Name, "Name"),
		];
		pick(ui, &mut state.progress.sort, &sorts);
		ui.separator();
		ui.checkbox(&mut state.progress.same_scale, "One scale for all")
			.on_hover_text(
				"Lines and bars are as high in every row, instead of up to the row's own most.",
			);
	});
}

/// A choice's name, as tall as the choices beside it so that their texts stand on one line.
fn heading(ui: &mut Ui, text: &str) -> egui::Response {
	let height =
		ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y;
	let text = egui::Button::new(RichText::new(text).color(MUTED)).frame(false);
	ui.add(
		text.sense(egui::Sense::hover())
			.min_size(egui::vec2(0.0, height)),
	)
}

/// Whether one of the options was pressed.
fn pick<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
	let mut pressed = false;
	for (option, label) in options {
		if ui.selectable_label(*value == *option, *label).clicked() {
			*value = *option;
			pressed = true;
		}
	}
	pressed
}
