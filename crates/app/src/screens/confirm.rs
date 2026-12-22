//! The discard confirmation: every affected path, listed, before anything runs.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::state::{AppState, View, WriteKind};
use crate::theme::*;

/// The control focus goes back to once the dialog has closed, the repository and pane it was
/// drawn in, and the frames left before focus is asked for again.
#[derive(Clone)]
struct Refocus {
	id: egui::Id,
	repo: PathBuf,
	view: View,
	frames: u8,
}

fn refocus_key() -> egui::Id {
	egui::Id::unique("discard-return-focus")
}

/// egui takes which modal is on top from the frame before, so in the frame after the dialog
/// closes the control behind it still cannot hold focus, and egui drops the focus it was just
/// given. It is asked for again the frame after that, when the dialog is gone; but only while the
/// same repository and pane are shown, since a row's id is allocated by position, and only while
/// nothing else has taken focus in between (Roger on f74eb6f).
fn refocus(ctx: &egui::Context, state: &AppState) {
	let Some(target) = ctx.data(|d| d.get_temp::<Refocus>(refocus_key())) else {
		return;
	};
	if target.frames > 0 {
		let next = Refocus {
			frames: target.frames - 1,
			..target
		};
		ctx.data_mut(|d| d.insert_temp(refocus_key(), next));
		ctx.request_repaint();
		return;
	}
	ctx.data_mut(|d| d.remove::<Refocus>(refocus_key()));
	let same_pane = state.selected.as_ref() == Some(&target.repo) && state.view == target.view;
	let unclaimed = ctx.memory(|m| m.focused().is_none_or(|id| id == target.id));
	if same_pane && unclaimed {
		ctx.memory_mut(|memory| memory.request_focus(target.id));
	}
}

pub fn show(ctx: &egui::Context, state: &mut AppState) {
	refocus(ctx, state);
	let Some(pending) = state.pending_discard.clone() else {
		return;
	};
	let total = pending.tracked.len() + pending.untracked.len();
	let mut decision: Option<bool> = None;
	// A modal, so nothing behind it takes a click or a key while the question stands; Escape or
	// a click on the backdrop is Cancel (stage-and-commit: the confirm window was not modal).
	let modal = egui::Modal::new(egui::Id::unique("discard-confirm")).show(ctx, |ui| {
		ui.set_max_width(640.0);
		ui.label(
			RichText::new("Discard changes?")
				.size(TEXT_TITLE)
				.color(TEXT_BRIGHT)
				.strong(),
		);
		ui.add_space(6.0);
		ui.label(
			RichText::new(format!(
				"This cannot be undone. {} in {}:",
				super::count_label(total, "path", "paths"),
				pending.repo.display()
			))
			.color(TEXT),
		);
		ui.add_space(6.0);
		egui::ScrollArea::vertical()
			.max_height(260.0)
			.show(ui, |ui| {
				for p in &pending.tracked {
					ui.label(
						RichText::new(format!("restore  {p}"))
							.family(egui::FontFamily::Monospace)
							.size(TEXT_SMALL),
					);
				}
				for p in &pending.untracked {
					ui.label(
						RichText::new(format!("remove   {p}"))
							.family(egui::FontFamily::Monospace)
							.size(TEXT_SMALL)
							.color(DANGER),
					);
				}
			});
		ui.add_space(10.0);
		ui.horizontal(|ui| {
			let cancel = ui.push_id("discard-cancel", |ui| ui.button("Cancel")).inner;
			if pending.focus_cancel {
				cancel.request_focus();
			}
			if cancel.clicked() {
				decision = Some(false);
			}
			let discard = egui::Button::new(RichText::new("Discard").color(BG_APP)).fill(DANGER);
			if ui.add(discard).clicked() {
				decision = Some(true);
			}
		});
	});
	if let Some(current) = state.pending_discard.as_mut() {
		current.focus_cancel = false;
	}
	if decision.is_none() && modal.should_close() {
		decision = Some(false);
	}
	if decision.is_some()
		&& state
			.selected_repo()
			.is_some_and(|repo| repo.path == pending.repo)
		&& let Some(id) = pending.return_focus
	{
		ctx.memory_mut(|memory| memory.request_focus(id));
		let target = Refocus {
			id,
			repo: pending.repo.clone(),
			view: state.view,
			frames: 1,
		};
		ctx.data_mut(|d| d.insert_temp(refocus_key(), target));
		ctx.request_repaint();
	}
	match decision {
		Some(true) => {
			state.pending_discard = None;
			state.request_write(
				pending.repo,
				WriteKind::Discard {
					tracked: pending.tracked,
					untracked: pending.untracked,
				},
				ctx,
			);
		}
		Some(false) => state.pending_discard = None,
		None => {}
	}
}
