//! The Changes view: Merge Changes, Staged Changes and Changes groups with counts, letter badges,
//! and hover actions that queue writes.

use eframe::egui::{self, RichText, Sense, Ui, vec2};
use repose_core::model::{FileChange, RepoSummary};

use super::a11y;
use crate::platform::Platform;
use crate::state::{AppState, WriteKind};
use crate::theme::*;

#[path = "change_actions.rs"]
mod actions;
pub(crate) use actions::ACTIONS_LEFT;
#[cfg(test)]
pub(crate) use actions::{MARKERS_PRESENT, MARKERS_UNCHECKED, WRITE_RUNNING};

#[path = "changes_header.rs"]
mod header;
use header::{count_pill, disclosure};

#[path = "changes_row.rs"]
mod rows;
use rows::file_row;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
	Conflicts,
	Staged,
	Working,
}

/// What every row in one group shares.
struct GroupCtx<'a> {
	repo: &'a RepoSummary,
	which: Group,
	/// False while a write for this repository is running or waiting.
	enabled: bool,
	platform: &'a dyn Platform,
}

pub fn show(ui: &mut Ui, state: &mut AppState, platform: &dyn Platform) {
	let Some(repo) = state.selected_repo().cloned() else {
		return;
	};
	let Some(changes) = repo.changes.clone() else {
		return;
	};
	if changes.is_empty() {
		ui.label(
			RichText::new(format!("No changes on {}", repo.branch_line()))
				.color(MUTED)
				.size(TEXT_BASE),
		);
		return;
	}
	let busy = state.writes.busy_for(&repo.path);
	let ctx = |which| GroupCtx {
		repo: &repo,
		which,
		enabled: busy.is_none(),
		platform,
	};
	if !changes.conflicts.is_empty() {
		group(
			ui,
			state,
			&ctx(Group::Conflicts),
			"Merge Changes",
			&changes.conflicts,
			busy,
		);
	}
	group(
		ui,
		state,
		&ctx(Group::Staged),
		"Staged Changes",
		&changes.staged,
		busy,
	);
	let working: Vec<FileChange> = changes.working().cloned().collect();
	group(ui, state, &ctx(Group::Working), "Changes", &working, busy);
}

fn group(
	ui: &mut Ui,
	state: &mut AppState,
	g: &GroupCtx<'_>,
	title: &str,
	files: &[FileChange],
	busy: Option<&'static str>,
) {
	ui.add_space(10.0);
	// Each group folds to its header, for this repository and this session; the count, the busy
	// label and the group action stay on the header (audit-frontend-1793999566).
	let fold_id = ui.make_persistent_id(("changes-group", title, g.repo.path.as_os_str()));
	let mut open = ui.data(|d| d.get_temp::<bool>(fold_id)).unwrap_or(true);
	ui.horizontal(|ui| {
		// Clickable but not a Tab stop: the header button beside it is the keyboard path, and an
		// unnamed stop before it would only confuse (Morticia Low on c505d7a).
		let (tri, tri_response) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::CLICK);
		disclosure(ui.painter(), tri.center(), open);
		let header = ui.add(
			egui::Button::new(
				RichText::new(title)
					.size(TEXT_BASE)
					.color(TEXT_BRIGHT)
					.strong(),
			)
			.frame(false),
		);
		let state_word = if open { "expanded" } else { "collapsed" };
		a11y::control(
			&header,
			egui::Role::DisclosureTriangle,
			None,
			&format!("{title}, {state_word}"),
		);
		if header.clicked() || tri_response.clicked() {
			open = !open;
			ui.data_mut(|d| d.insert_temp(fold_id, open));
		}
		count_pill(ui, files.len());
		if let Some(label) = busy {
			ui.label(
				RichText::new(format!("{label}…"))
					.size(TEXT_SMALL)
					.color(MUTED),
			);
		}
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			let enabled = g.enabled && !files.is_empty();
			let all = match g.which {
				Group::Staged => Some(("Unstage all", WriteKind::UnstageAll)),
				Group::Working => Some(("Stage all", WriteKind::StageAll)),
				Group::Conflicts => None,
			};
			if let Some((label, kind)) = all
				&& ui.add_enabled(enabled, egui::Button::new(label)).clicked()
			{
				let ctx = ui.ctx().clone();
				state.request_write(g.repo.path.clone(), kind, &ctx);
			}
		});
	});
	if !open {
		return;
	}
	if files.is_empty() {
		ui.label(RichText::new("Nothing here").size(TEXT_SMALL).color(MUTED));
		return;
	}
	for file in files {
		file_row(ui, state, g, file);
	}
}
