//! Why the folder repose was just asked to open opened nothing, in a bar across the top of the
//! window, apart from the scan's own status text (refused-folder-open-is-easy-to-miss). It stays
//! until Dismiss or another repository is selected, and never takes the keyboard focus.

use eframe::egui::{self, Align, Layout, RichText, Ui};

use super::a11y;
use crate::state::AppState;
use crate::theme::*;

pub fn show(root: &mut Ui, state: &mut AppState) {
	let Some(why) = &state.refused else {
		// The bar takes one of the window's automatic ids. Skipping it here keeps every other
		// control's id, and so the keyboard focus, the same as the bar comes and goes.
		root.skip_ahead_auto_ids(1);
		return;
	};
	let frame = egui::Frame::new()
		.fill(BG_RAISED.get())
		.stroke(egui::Stroke::new(1.0, WARN))
		.inner_margin(egui::Margin::symmetric(12, 8));
	let dismissed = egui::Panel::top("refused-notice")
		.resizable(false)
		.frame(frame)
		.show(root, |ui| {
			// The button first, at the right, so a long folder name wraps in the room it leaves.
			ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
				let dismiss = ui.button("Dismiss").clicked();
				ui.add_space(8.0);
				ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
					// The first line sits level with the button's own text.
					ui.add_space(ui.spacing().button_padding.y);
					a11y::notice(ui, RichText::new(why).size(TEXT_BASE).color(WARN));
				});
				dismiss
			})
			.inner
		})
		.inner;
	if dismissed {
		state.refused = None;
	}
}
