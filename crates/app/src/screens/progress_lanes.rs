//! The Progress lanes (progress-screen clauses 4, 7, 8, 11 and 12): one row per repository on the
//! time axis above them, which stays while they scroll: its name and version, a mark for each
//! version, its lines of code and a bar for each week's commits. All lanes are one Tab stop: Up and
//! Down move the lane, Left and Right the week, and Enter opens the week's version, or the
//! repository's History.

use eframe::egui::{
	self, Key, PointerButton, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::activity_grid_row::open_history;
use super::progress_chart::{lock_arrows, week_at, week_line};
use super::progress_facts::{facts, lane_note, lane_week};
use super::progress_lane_paint::{Scale, legend, paint_lane, time_axis};
use super::progress_marks::{in_order, marks};
use super::progress_zoom::{drag, move_week, paint_marked, sense, zoom};
use super::{a11y, focus_scroll};
use crate::state::AppState;
use crate::state::progress::{VersionBox, after};
use crate::state::progress_lane::Lane;
use crate::state::progress_time::Axis;
use crate::theme::*;

const LANE: f32 = 58.0;
const AXIS: f32 = 22.0;

/// The widths beside the plots, the same for every chart so that their weeks line up.
#[derive(Clone, Copy)]
pub(super) struct Columns {
	pub(super) name: f32,
	/// The room at the right for a line's name or a lane's busiest week.
	pub(super) end: f32,
}

impl Columns {
	pub(super) fn new(width: f32) -> Self {
		let name = (width * 0.24).clamp(110.0, 210.0);
		Self { name, end: 84.0 }
	}

	pub(super) fn plot(self, lane: Rect) -> Rect {
		let left = lane.left() + self.name;
		Rect::from_min_max(
			pos2(left, lane.top()),
			pos2(lane.right() - self.end, lane.bottom()),
		)
	}
}

pub(super) fn show(
	ui: &mut Ui,
	state: &mut AppState,
	lanes: &[Lane],
	axis: Axis,
	columns: Columns,
	week: Option<usize>,
) {
	legend(ui, &mut state.progress.same_scale);
	let size = vec2(ui.available_width(), AXIS);
	let (place, _) = ui.allocate_exact_size(size, Sense::hover());
	rows(ui, state, lanes, axis, columns, week);
	// Painted last and never above the scrolled part's edge, so the months stay in view over the
	// lanes that scroll under them.
	let top = place.top().max(ui.clip_rect().top());
	time_axis(
		ui,
		Rect::from_min_size(pos2(place.left(), top), size),
		axis,
		columns,
	);
}

fn rows(
	ui: &mut Ui,
	state: &mut AppState,
	lanes: &[Lane],
	axis: Axis,
	columns: Columns,
	week: Option<usize>,
) {
	let size = vec2(ui.available_width(), LANE * lanes.len() as f32);
	let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
	let id = ui.make_persistent_id("progress-lanes");
	let response = ui.interact(rect, id, sense(ui));
	drag(ui, state, &response, columns.plot(rect), axis);
	let lane_rect = |i: usize| {
		let top = rect.top() + LANE * i as f32;
		Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LANE))
	};
	let focused = response.has_focus();
	let last = lanes.len() - 1;
	state.progress.row = state.progress.row.min(last);
	if focused {
		state.rows_focus = true;
		lock_arrows(ui, &response);
		state.progress.week = Some(move_week(ui, state, axis, week));
		ui.input(|i| {
			if i.key_pressed(Key::ArrowUp) {
				state.progress.row = state.progress.row.saturating_sub(1);
			}
			if i.key_pressed(Key::ArrowDown) {
				state.progress.row = (state.progress.row + 1).min(last);
			}
		});
		let row = state.progress.row;
		focus_scroll::focus_part(ui.ctx(), id, (row, None), lane_rect(row));
	}
	let row = state.progress.row;
	let all = Scale::of_all(lanes);
	// A finger is gone from the screen by the time its tap counts, so a click brings its own place.
	let pointer = response.hover_pos().or(response
		.interact_pointer_pos()
		.filter(|_| response.clicked()));
	let mut hit = None;
	let clip = ui.clip_rect();
	for (i, lane) in lanes.iter().enumerate() {
		let area = lane_rect(i);
		// Every lane is named for assistive technology, and only those in view are painted.
		let named = ui.interact(area, id.with(i), Sense::hover());
		let summary = format!("{}, {}", lane.name, lane_note(lane));
		a11y::text(ui, named.id, area, Role::RowHeader, &summary);
		if !area.intersects(clip) {
			continue;
		}
		let plot = columns.plot(area);
		let scale = if state.progress.same_scale {
			all
		} else {
			Scale::of(lane)
		};
		let painter = ui.painter_at(area);
		paint_marked(&painter, plot, axis, state.progress.marked);
		paint_lane(&painter, area, plot, lane, axis, scale);
		week_line(&painter, plot, axis, week);
		let found = marks(&painter, plot, lane, axis);
		if let Some(p) = pointer.filter(|p| area.contains(*p)) {
			hit = Some((i, week_at(plot, axis, p), found.nearest(p)));
		}
		if focused && i == row {
			let ring = Stroke::new(2.0, ACCENT.get());
			painter.rect_stroke(area, RADIUS, ring, StrokeKind::Inside);
		}
	}
	let at_week = |week: usize| {
		let x = super::progress_chart::week_centre(columns.plot(rect), axis, week);
		pos2(x, lane_rect(row).center().y)
	};
	let keyed = state.progress.week.unwrap_or(axis.weeks - 1);
	a11y::control(
		&response,
		Role::Grid,
		None,
		&lane_week(&lanes[row], axis, keyed).join(", "),
	);
	if let Some((i, week, mark)) = hit {
		let lane = &lanes[i];
		let text = match week {
			Some(week) => lane_week(lane, axis, week).join("\n"),
			None => failure_or_name(lane),
		};
		state.progress.week = week;
		// Enter counts as a click in egui, but here it means the keyboard's own lane and week, below.
		let told = response.clone().on_hover_text_at_pointer(text);
		if told.clicked_by(PointerButton::Primary) {
			state.progress.row = i;
			match mark {
				Some((versions, at)) => open(ui, state, lane, versions, at, true),
				None => open_history(state, &lane.path),
			}
		}
	} else if focused {
		let tip = egui::Tooltip::always_open(
			ui.ctx().clone(),
			ui.layer_id(),
			id.with("week"),
			Rect::from_center_size(at_week(keyed), vec2(8.0, LANE)),
		);
		if state.progress.version_box.is_none() {
			tip.show(|ui| ui.label(lane_week(&lanes[row], axis, keyed).join("\n")));
		}
	}
	if focused && ui.input(|i| i.key_pressed(Key::Enter)) {
		if state.progress.marked.is_some() {
			zoom(state);
		} else {
			let in_week = |r: &repose_core::git::versions::Release| axis.week(r.day) == Some(keyed);
			let releases = lanes[row].releases.iter().enumerate();
			let versions: Vec<usize> = releases
				.filter(|(_, r)| in_week(r))
				.map(|(i, _)| i)
				.collect();
			if versions.is_empty() {
				open_history(state, &lanes[row].path);
			} else {
				open(ui, state, &lanes[row], versions, at_week(keyed), false);
			}
		}
	}
}

fn failure_or_name(lane: &Lane) -> String {
	match &lane.read {
		Some(Err(reason)) => format!("{}: {reason}", lane.name),
		_ => format!("{}, open History", lane.name),
	}
}

/// Opens the first version of a clicked mark or, for Enter, of a week; if one of them is open already,
/// the one after it. Enter stays with a clicked mark's versions as long as there are several.
fn open(ui: &Ui, state: &mut AppState, lane: &Lane, places: Vec<usize>, at: Pos2, clicked: bool) {
	let Some(Ok(progress)) = state.progress.reads.get(&lane.path) else {
		return;
	};
	let mut group = in_order(lane, places);
	let shown = state.progress.version_box.as_ref();
	let shown = shown.filter(|b| b.path == lane.path && group.contains(&b.version));
	let stays = shown.filter(|b| !clicked && b.by_click && b.group.len() > 1);
	if let Some(b) = stays {
		group.clone_from(&b.group);
	}
	let version = match shown {
		Some(b) => after(&group, b.version),
		None => group.first().copied(),
	};
	let Some(version) = version else {
		return;
	};
	let Some(index) = lane.releases.iter().position(|r| r.version == version) else {
		return;
	};
	let version_box = VersionBox {
		path: lane.path.clone(),
		version,
		facts: facts(progress, index),
		group,
		by_click: clicked || stays.is_some(),
		at,
		notes: None,
	};
	state.open_version(ui.ctx(), version_box);
}
