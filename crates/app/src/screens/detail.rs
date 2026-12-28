//! The right pane: the selected repository's header (name, branch line, path, the configured
//! remotes when there are any), the Changes | History | Files | Branches switch, and the pane
//! chosen. Diffs and files arrive with their own records. The header's path and remotes lines are
//! in detail_header.rs.

use eframe::egui::{self, FontFamily, RichText, Ui};

use super::detail_header::{path_line, remotes};
use super::{
	a11y, activity, branches, changes, close_guard, commit_box, confirm, diff, fetch, file_view,
	files, focus_scroll, history, progress, settings,
};
use crate::platform::Platform;
use crate::state::{AppState, View};
use crate::theme::*;

pub fn show(root: &mut Ui, state: &mut AppState, platform: &dyn Platform) {
	let ctx = root.ctx().clone();
	egui::CentralPanel::default()
		.frame(egui::Frame::new().fill(BG_APP.get()).inner_margin(16.0))
		.show(root, |ui| {
			if state.activity.shown {
				activity::show(ui, state);
				return;
			}
			if state.progress.shown {
				progress::show(ui, state);
				return;
			}
			let Some(repo) = state.selected_repo().cloned() else {
				ui.label(RichText::new("Choose a repository to inspect it.").color(MUTED));
				return;
			};
			ui.label(
				RichText::new(&repo.name)
					.size(TEXT_DETAIL_TITLE)
					.color(ACCENT)
					.family(FontFamily::Monospace),
			);
			// The selection stays when the filter hides its row; say so, or this pane shows a
			// repository the list does not (design-polish clause 4).
			let filter = state.filter.trim();
			if !filter.is_empty() && !state.visible_paths().contains(&repo.path) {
				ui.label(
					RichText::new(format!("Hidden from the list by the filter \"{filter}\""))
						.size(TEXT_SMALL)
						.color(WARN),
				);
			}
			ui.label(
				RichText::new(format!(
					"{} · {}",
					repo.branch_line(),
					fetch::refs_note(state, &repo.path)
				))
				.size(TEXT_META)
				.color(MUTED),
			);
			path_line(ui, &repo.path.display().to_string());
			// A worktree whose folder is gone gets one line in place of the remotes and the status
			// (missing-worktree-folder-says-so clause 3); a main repository's gone folder keeps
			// "Status unavailable" with its line, and neither reads the remotes.
			if repo.worktree_missing() {
				let line =
					"This worktree's folder no longer exists. Refresh to remove it from the list.";
				let shown = ui.label(RichText::new(line).color(WARN));
				a11y::live(&shown, line);
				return;
			}
			if !repo.missing {
				state.ensure_remote(&repo.path, &ctx);
				remotes(ui, state.remotes.get(&repo.path));
			}
			super::visibility::badge(ui, state, &repo.path);
			if let Some(n) = &state.notice {
				a11y::notice(ui, RichText::new(n.as_str()).size(TEXT_SMALL).color(WARN));
			}
			fetch::outcome(ui, state, &repo.path);
			ui.add_space(8.0);
			match (&repo.status, &repo.error) {
				(_, Some(e)) => {
					let shown = ui.label(RichText::new("Status unavailable").color(DANGER));
					a11y::live(&shown, &a11y::announced("Status unavailable", e));
					ui.label(RichText::new(e).size(TEXT_SMALL).color(MUTED));
					return;
				}
				(Some(s), None) => {
					let upstream = match (&s.upstream, s.ahead, s.behind) {
						(Some(u), Some(a), Some(b)) => {
							format!("↑{a} ↓{b} against {u} (saved refs)")
						}
						// A gone upstream keeps its name and has no counts: porcelain v2 prints
						// branch.upstream without branch.ab (core git/parse/porcelain.rs).
						(Some(u), None, None) => format!("{u} · upstream gone"),
						_ => "No upstream".to_string(),
					};
					ui.label(RichText::new(upstream).size(TEXT_META).color(MUTED));
				}
				(None, None) => {
					let shown = ui.label(RichText::new("Reading status…").color(MUTED));
					a11y::live(&shown, "Reading status…");
					return;
				}
			}
			ui.add_space(10.0);
			if state.diff.is_some() {
				diff::show(ui, state, platform);
				return;
			}
			if state.file_view.is_some() {
				file_view::show(ui, state, platform);
				return;
			}
			ui.horizontal(|ui| {
				for (view, label) in [
					(View::Changes, "Changes"),
					(View::History, "History"),
					(View::Files, "Files"),
					(View::Branches, "Branches"),
				] {
					let selected = state.view == view;
					if ui.selectable_label(selected, label).clicked() {
						state.view = view;
					}
				}
			});
			let scrolled = egui::ScrollArea::vertical()
				.auto_shrink([false, false])
				.show(ui, |ui| {
					match state.view {
						View::Changes => {
							commit_box::show(ui, state);
							changes::show(ui, state, platform);
						}
						View::History => history::show(ui, state, platform),
						View::Files => files::show(ui, state, platform),
						View::Branches => branches::show(ui, state),
					}
					focus_scroll::reveal(ui, "detail");
				});
			// `--measure-lanes` counts only the frames in which this offset moved.
			ui.data_mut(|d| d.insert_temp(offset_key(), scrolled.state.clamped_offset().y));
		});
	confirm::show(&ctx, state);
	settings::show(&ctx, state);
	close_guard::show(&ctx, state);
	super::tray_notice::show(&ctx, state);
}

pub(crate) fn offset_key() -> egui::Id {
	egui::Id::unique("detail-pane-scroll-offset")
}

/// The detail pane's vertical scroll offset as the last frame left it.
pub fn scroll_offset(ctx: &egui::Context) -> Option<f32> {
	ctx.data(|d| d.get_temp(offset_key()))
}
