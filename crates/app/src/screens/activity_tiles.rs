//! The Activity screen's five filter cards (activity-all-repositories-card): "All repositories"
//! and four tiles for what needs attention. A tile filters the grid to its repositories;
//! activating it again, or the All card, shows them all. Where the pane cannot give each card its
//! widest word, the cards become a compact list, one row per card (activity-fits-at-150-percent-
//! scale: at 150% scale on a 150% display the pane is about 300 points wide).

use eframe::egui::{self, FontId, Rect, Response, RichText, Role, Sense, Stroke, TextStyle, Ui};

use super::a11y;
use crate::state::AppState;
use crate::state::activity::{DAYS, Tile, in_tile};
use crate::theme::*;

/// A card: the filter it selects (None for every repository), its label, the note under it, and
/// its number's colour.
struct TileSpec {
	tile: Option<Tile>,
	label: &'static str,
	note: &'static str,
	colour: Colour,
}

const TILES: [TileSpec; 5] = [
	TileSpec {
		tile: None,
		label: "All repositories",
		note: "Every listed repository",
		colour: TEXT_BRIGHT,
	},
	TileSpec {
		tile: Some(Tile::Uncommitted),
		label: "Uncommitted changes",
		note: "Changed or staged files",
		colour: WARN,
	},
	TileSpec {
		tile: Some(Tile::Ahead),
		label: "Ahead of upstream",
		note: "From saved refs; no fetch",
		colour: ACCENT,
	},
	TileSpec {
		tile: Some(Tile::Behind),
		label: "Behind upstream",
		note: "From saved refs; no fetch",
		colour: INFO,
	},
	TileSpec {
		tile: Some(Tile::Quiet),
		label: "Quiet for 60+ days",
		note: "No local commit in 60 days",
		colour: MUTED,
	},
];

/// A card's inner margin, and a list row's.
const CARD_MARGIN: f32 = 12.0;
const ROW_MARGIN: egui::Margin = egui::Margin::symmetric(8, 4);
/// A card's count.
const CARD_COUNT: f32 = 28.0;

pub(super) fn tiles(ui: &mut Ui, state: &mut AppState, now: i64) {
	let reads = &state.activity.reads;
	let counts: Vec<usize> = TILES
		.iter()
		.map(|spec| match spec.tile {
			None => state.repos.len(),
			Some(tile) => {
				let repos = state.repos.iter();
				repos
					.filter(|r| in_tile(tile, r, reads.get(&r.path), now))
					.count()
			}
		})
		.collect();
	// The cards sit above the grid's scroll area, so the width they are given here is the width
	// they get, whether or not the grid shows a bar; the layout never depends on its own height.
	if fits_across(ui, &counts) {
		cards(ui, state, &counts);
	} else {
		list(ui, state, &counts);
	}
}

/// Whether five cards side by side can each hold their widest unbreakable piece: the count, the
/// longest word of the label, or the longest word of the note.
fn fits_across(ui: &Ui, counts: &[usize]) -> bool {
	let body = TextStyle::Body.resolve(ui.style());
	let small = FontId::proportional(TEXT_SMALL);
	let painter = ui.painter();
	let wide = |text: &str, font: &FontId| {
		let words = text.split_whitespace();
		let width = |w: &str| painter.layout_no_wrap(w.to_string(), font.clone(), TEXT.get());
		words.map(|w| width(w).size().x).fold(0.0, f32::max)
	};
	let widest = TILES
		.iter()
		.zip(counts)
		.map(|(spec, n)| {
			let count = wide(&n.to_string(), &FontId::proportional(CARD_COUNT));
			count
				.max(wide(spec.label, &body))
				.max(wide(spec.note, &small))
		})
		.fold(0.0, f32::max);
	let card = widest + 2.0 * CARD_MARGIN + 2.0;
	let gaps = ui.spacing().item_spacing.x * (TILES.len() - 1) as f32;
	card * TILES.len() as f32 + gaps <= ui.available_width()
}

/// Five cards in a row, each the tallest card's height.
fn cards(ui: &mut Ui, state: &mut AppState, counts: &[usize]) {
	// Every card takes the tallest card's content height, measured on the previous frame, so a card
	// whose label fits one line is not shorter than its wrapped neighbours (1440x900 capture at
	// 07b268e). The measure is each card's own text, so it shrinks again when the pane widens.
	let tall_id = ui.scope_id().with("activity-tile-height");
	let tallest: f32 = ui.data(|d| d.get_temp(tall_id)).unwrap_or(0.0);
	let mut measured: f32 = 0.0;
	ui.columns(TILES.len(), |cols| {
		for (i, (spec, col)) in TILES.iter().zip(cols.iter_mut()).enumerate() {
			let on = state.activity.filter == spec.tile;
			let inner = frame(on, egui::Margin::same(CARD_MARGIN as i8)).show(col, |ui| {
				ui.set_min_width(ui.available_width());
				ui.set_min_height(tallest);
				// Left-aligned and unjustified: `columns` hands each column a justified layout, and a
				// wrapped label there spaces its letters out to the full width (seen at 1440x900).
				let text = ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
					let number = RichText::new(counts[i].to_string());
					ui.label(number.size(CARD_COUNT).color(spec.colour));
					ui.label(RichText::new(spec.label).color(TEXT_BRIGHT).strong());
					ui.label(RichText::new(spec.note).size(TEXT_SMALL).color(MUTED));
				});
				measured = measured.max(text.response.rect.height());
			});
			let rect = inner.response.rect;
			activate(col, state, spec, counts[i], rect, i);
		}
	});
	if (measured - tallest).abs() > 0.5 {
		ui.data_mut(|d| d.insert_temp(tall_id, measured));
		ui.ctx().request_repaint();
	}
}

/// One full-width row per card: the count, then the label, then the note, wrapping only between
/// words. Each row selects, lights and reads as its card does.
fn list(ui: &mut Ui, state: &mut AppState, counts: &[usize]) {
	ui.spacing_mut().item_spacing.y = 4.0;
	for (i, spec) in TILES.iter().enumerate() {
		let on = state.activity.filter == spec.tile;
		let inner = frame(on, ROW_MARGIN).show(ui, |ui| {
			ui.set_min_width(ui.available_width());
			ui.horizontal_wrapped(|ui| {
				let number = RichText::new(counts[i].to_string()).size(TEXT_ROW_NAME);
				ui.label(number.color(spec.colour).strong());
				ui.label(RichText::new(spec.label).color(TEXT_BRIGHT).strong());
				ui.label(RichText::new(spec.note).size(TEXT_SMALL).color(MUTED));
			});
		});
		let rect = inner.response.rect;
		activate(ui, state, spec, counts[i], rect, i);
	}
}

fn frame(on: bool, margin: egui::Margin) -> egui::Frame {
	let line = if on { ACCENT_LINE.get() } else { LINE.get() };
	egui::Frame::new()
		.fill(if on { ACCENT_BG.get() } else { BG_PANEL.get() })
		.stroke(Stroke::new(1.0, line))
		.corner_radius(RADIUS)
		.inner_margin(margin)
}

/// A card's click, focus ring and accessible name, in either layout.
fn activate(
	ui: &mut Ui,
	state: &mut AppState,
	spec: &TileSpec,
	count: usize,
	rect: Rect,
	i: usize,
) {
	let id = ui.scope_id().with(("activity-tile", i));
	let response: Response = ui.interact(rect, id, Sense::click());
	// Keyboard focus draws the one-pixel accent outline every focused row uses (row::frame), over
	// the card's own border, so a lit card that also has focus reads as both
	// (audit-frontend-1795315864, audit-web-design-guidelines-1795327983).
	if response.has_focus() {
		let ring = Stroke::new(1.0, ACCENT.get());
		ui.painter()
			.rect_stroke(rect, RADIUS, ring, egui::StrokeKind::Inside);
	}
	let on = state.activity.filter == spec.tile;
	let name = format!("{}: {count}. {}", spec.label, spec.note);
	a11y::control(&response, Role::Button, Some(on), &name);
	// A lit filter card clears back to all; the All card always means all, so clicking it while
	// lit changes nothing.
	let next = if on { None } else { spec.tile };
	if response.clicked() && next != state.activity.filter {
		state.activity.filter = next;
		state.activity.cell = (0, Some(DAYS - 1));
	}
}
