//! The settings screen (settings-screen): a modal over the window, opened by Settings in the
//! repository list header, for the roots, the folder names to skip, the scan depth, the theme,
//! the tray options, message suggestions and the editor and terminal commands, pre-filled from the
//! config in use. A new root that does not exist, a folder name with a slash or a command that is
//! not a program name or absolute path is marked under its box and keeps Save disabled until fixed; a saved root that is missing now
//! is only noted, since the load tolerates an unplugged drive. Text typed in a New box but never
//! added also holds Save. Save writes config.toml and applies the settings at once; Cancel and
//! Escape drop the edits. A click outside does nothing, so a stray click never throws away a
//! half-made change. The form inside the modal is settings_form.rs.

use eframe::egui::{self, Key, RichText};

use super::settings_form::fields;
use crate::state::AppState;
use crate::theme::*;

/// What the buttons asked for this frame.
enum Outcome {
	Save,
	Cancel,
}

pub fn show(ctx: &egui::Context, state: &mut AppState) {
	let Some(draft) = state.settings.as_mut() else {
		return;
	};
	let mut outcome = None;
	let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(16.0);
	let height = (ctx.content_rect().height() - 180.0).max(160.0);
	egui::Modal::new(egui::Id::unique("settings-screen"))
		.frame(frame)
		.show(ctx, |ui| {
			ui.set_width(600.0);
			ui.label(
				RichText::new("Settings")
					.size(TEXT_TITLE)
					.color(TEXT_BRIGHT)
					.strong(),
			);
			ui.add_space(8.0);
			egui::ScrollArea::vertical()
				.max_height(height)
				.auto_shrink([false, true])
				.show(ui, |ui| {
					fields(ui, draft);
					super::focus_scroll::reveal(ui, "settings");
				});
			draft.fresh = false;
			if let Some(error) = &draft.error {
				ui.add_space(6.0);
				super::a11y::notice(ui, RichText::new(error).color(DANGER));
			}
			ui.add_space(10.0);
			ui.horizontal(|ui| {
				let save = egui::Button::new(RichText::new("Save").color(BG_APP)).fill(ACCENT);
				if ui.add_enabled(draft.ready(), save).clicked() {
					outcome = Some(Outcome::Save);
				}
				if ui.button("Cancel").clicked() {
					outcome = Some(Outcome::Cancel);
				}
			});
		});
	if outcome.is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) {
		outcome = Some(Outcome::Cancel);
	}
	match outcome {
		Some(Outcome::Save) => state.save_settings(ctx),
		Some(Outcome::Cancel) => state.close_settings(),
		None => {}
	}
}
