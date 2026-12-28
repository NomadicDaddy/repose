//! The Activity grid's per-row pieces (activity-screen clauses 4, 6 and 7): a row's second line,
//! the names and tooltips of its cells, the arrow keys that move the focused cell, opening History
//! and the change pills. activity_grid.rs lays the grid out and calls these.

use std::path::Path;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{self, FontId, Key, Pos2, Ui, pos2};
use repose_core::git::activity::MAX_WALK;
use repose_core::model::StatusSummary;

use super::activity::GridRow;
use super::{count_label, row};
use crate::state::activity::DAYS;
use crate::state::{AppState, View};
use crate::theme::*;

/// A row's second line: its branch (clause 4), then, for a failed or cut read, why. The status is
/// laid out first and its width kept, and the branch is cut with an ellipsis to the room left, so
/// no branch is long enough to hide it (Roger 5Q-1 on 5c2b7f0 and 72644e1).
pub(super) fn note_line(
	painter: &egui::Painter,
	at: Pos2,
	right: f32,
	branch: &str,
	status: Option<String>,
	font: &FontId,
) {
	let colour = MUTED.get();
	let status = status.map(|s| painter.layout_no_wrap(format!(" · {s}"), font.clone(), colour));
	let room = right - at.x - status.as_ref().map_or(0.0, |g| g.size().x);
	let mut job = LayoutJob::simple_singleline(branch.to_string(), font.clone(), colour);
	job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
	let branch = painter.layout_job(job);
	let after = at.x + branch.size().x;
	painter.galley(pos2(at.x, at.y - branch.size().y / 2.0), branch, colour);
	if let Some(status) = status {
		painter.galley(pos2(after, at.y - status.size().y / 2.0), status, colour);
	}
}

/// Why a row's counts may be low: its read stopped at the walk's bound (Roger 5Q-1 on 4431bdb).
pub(super) fn truncated_note() -> String {
	format!("newest {MAX_WALK} commits only")
}

/// A cell's tooltip and accessible name: "ledger-api, Tue 4 Nov, 6 commits", or "at least 6
/// commits" on a row whose read was cut short, since the true count can only be higher.
pub(super) fn describe_cell(r: &GridRow, when: &str, d: usize) -> String {
	match r.counts {
		Some(c) => {
			let commits = count_label(c[d] as usize, "commit", "commits");
			let floor = if r.truncated { "at least " } else { "" };
			format!("{}, {when}, {floor}{commits}", r.repo.name)
		}
		None if r.failed => format!("{}, could not read", r.repo.name),
		None => format!("{}, reading", r.repo.name),
	}
}

/// Left from the first day reaches the row's name and Right from the name its first day; Home and
/// End go to the first and last day.
pub(super) fn move_cell(ui: &Ui, state: &mut AppState, rows: usize) {
	let (mut r, mut d) = state.activity.cell;
	ui.input(|i| {
		if i.key_pressed(Key::ArrowUp) {
			r = r.saturating_sub(1);
		}
		if i.key_pressed(Key::ArrowDown) {
			r += 1;
		}
		if i.key_pressed(Key::ArrowLeft) {
			d = d.and_then(|d| d.checked_sub(1));
		}
		if i.key_pressed(Key::ArrowRight) {
			d = Some(d.map_or(0, |d| (d + 1).min(DAYS - 1)));
		}
		if i.key_pressed(Key::Home) {
			d = Some(0);
		}
		if i.key_pressed(Key::End) {
			d = Some(DAYS - 1);
		}
	});
	state.activity.cell = (r.min(rows - 1), d);
}

pub(super) fn open_history(state: &mut AppState, path: &Path) {
	state.select(path.to_path_buf());
	state.view = View::History;
}

/// The change count and ahead/behind pills, right-aligned at `right`, as on the list rows.
/// Returns the left edge of the leftmost pill, or `right` when there is none, so the name and
/// branch can stop short of them.
pub(super) fn badges(
	painter: &egui::Painter,
	status: Option<&StatusSummary>,
	right: f32,
	cy: f32,
) -> f32 {
	let Some(s) = status else { return right };
	let mut left = right;
	if let Some(b) = s.behind.filter(|n| *n > 0) {
		left = row::pill(painter, left, cy, &format!("↓{b}"), INFO) - 4.0;
	}
	if let Some(a) = s.ahead.filter(|n| *n > 0) {
		left = row::pill(painter, left, cy, &format!("↑{a}"), ACCENT) - 4.0;
	}
	if s.changed() > 0 {
		left = row::pill(painter, left, cy, &s.changed().to_string(), WARN) - 4.0;
	}
	left
}

/// A row's name, cut with an ellipsis where it would reach `right` (the pills or the column's
/// end); the row's tooltip and accessible name carry it whole.
pub(super) fn name_line(painter: &egui::Painter, at: Pos2, right: f32, name: &str, font: &FontId) {
	name_line_in(painter, at, right, name, font, TEXT);
}

/// [`name_line`] in another colour.
pub(super) fn name_line_in(
	painter: &egui::Painter,
	at: Pos2,
	right: f32,
	name: &str,
	font: &FontId,
	colour: Colour,
) {
	let mut job = LayoutJob::simple_singleline(name.to_string(), font.clone(), colour.get());
	job.wrap = TextWrapping::truncate_at_width((right - at.x).max(0.0));
	let galley = painter.layout_job(job);
	painter.galley(
		pos2(at.x, at.y - galley.size().y / 2.0),
		galley,
		colour.get(),
	);
}
