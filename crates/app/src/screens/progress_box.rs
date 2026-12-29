//! The box a version mark opens (progress-screen clause 7): the version, its day, how much came
//! before it, and up to three entries of its changelog section. Escape or a click elsewhere closes
//! it; the focus stays on the lanes.

use eframe::egui::{self, FontFamily, Popup, PopupCloseBehavior, RichText, Ui};

use super::a11y;
use crate::state::AppState;
use crate::theme::*;

const WIDTH: f32 = 320.0;

pub(super) fn show(ui: &Ui, state: &mut AppState) {
	let Some(b) = state.progress.version_box.clone() else {
		return;
	};
	let mut open = true;
	let name = b
		.path
		.file_name()
		.unwrap_or_default()
		.to_string_lossy()
		.into_owned();
	let title = format!("{name} {}", b.version);
	// The click that opened it is still under way on its first frame.
	let id = egui::Id::unique(("version-box", &title));
	Popup::new(
		id,
		ui.ctx().clone(),
		b.at + egui::vec2(0.0, 10.0),
		ui.layer_id(),
	)
	.open_bool(&mut open)
	.close_behavior(PopupCloseBehavior::CloseOnClickOutside)
	.accessible_name(title.clone())
	.width(WIDTH)
	.show(|ui| {
		ui.set_max_width(WIDTH);
		let mut said = vec![title.clone(), b.facts.clone()];
		let heading = RichText::new(&title).family(FontFamily::Monospace);
		let heading = ui.label(heading.color(TEXT_BRIGHT).strong());
		ui.label(RichText::new(&b.facts).size(TEXT_META).color(MUTED));
		ui.separator();
		match &b.notes {
			None => said.push("Reading its changelog…".into()),
			Some(Err(e)) => said.push(format!("Its changelog could not be read: {e}")),
			Some(Ok(notes)) if notes.is_empty() => {
				said.push("Its changelog says nothing about this version.".into());
			}
			Some(Ok(notes)) => {
				for note in notes {
					ui.label(format!("• {note}"));
				}
				said.extend(notes.iter().cloned());
			}
		}
		if !matches!(&b.notes, Some(Ok(notes)) if !notes.is_empty())
			&& let Some(line) = said.last()
		{
			ui.label(RichText::new(line).color(MUTED));
		}
		if let Some(next) = b.next() {
			let line = format!("Click or press Enter again for {next}.");
			ui.label(RichText::new(&line).size(TEXT_META).color(MUTED));
			said.push(line);
		}
		a11y::live(&heading, &said.join(". "));
	});
	if !open {
		state.progress.version_box = None;
	}
}
