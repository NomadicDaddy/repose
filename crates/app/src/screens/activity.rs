//! The Activity screen (activity-screen): an "All repositories" card and four tiles for what needs
//! attention, then a grid of each repository's local commits per day over the last 30 days
//! (`activity_grid`). It reads only what repose already reads offline. The cards are in
//! activity_tiles.rs.

use std::cmp::Reverse;
use std::path::PathBuf;

use eframe::egui::{self, RichText, Sense, Ui};
use repose_core::model::{RepoSummary, StatusSummary};

use super::activity_glyphs;
use super::activity_glyphs::step_colour;
use super::activity_grid::{grid, quiet_row};
use super::activity_motion;
use super::activity_tiles::tiles;
use super::focus_scroll;
use crate::state::AppState;
use crate::state::activity::{
	ActivityRead, DAYS, Tile, day_counts, in_tile, local_today, now_secs,
};
use crate::theme::*;

/// What a grid row reads of its repository: its name, branch line and path, the status its pills
/// and accessible name count from, and whether it failed or is a worktree whose folder is gone.
/// Built every paint, so it never copies a repository's file lists, its worktrees or its error
/// text (audit-performance-1795318837).
pub(super) struct GridRepo {
	pub(super) path: PathBuf,
	pub(super) name: String,
	pub(super) branch_line: String,
	pub(super) status: Option<StatusSummary>,
	pub(super) error: bool,
	pub(super) worktree_missing: bool,
}

impl GridRepo {
	pub(super) fn of(repo: &RepoSummary) -> Self {
		Self {
			path: repo.path.clone(),
			name: repo.name.clone(),
			branch_line: repo.branch_line(),
			// The counts alone: nothing in the grid reads the upstream's name.
			status: repo.status.as_ref().map(|s| StatusSummary {
				staged: s.staged,
				unstaged: s.unstaged,
				untracked: s.untracked,
				conflicts: s.conflicts,
				upstream: None,
				ahead: s.ahead,
				behind: s.behind,
			}),
			error: repo.error.is_some(),
			worktree_missing: repo.worktree_missing(),
		}
	}

	/// The row's accessible name, by the same rule as a repository list row's.
	pub(super) fn accessible_name(&self) -> String {
		super::a11y::row_name(super::a11y::RowName {
			name: &self.name,
			branch_line: &self.branch_line,
			path: &self.path,
			missing: self.worktree_missing,
			error: self.error,
			status: self.status.as_ref(),
		})
	}
}

/// One grid row: a repository and its commits per day, or None while its read is pending or
/// failed; `truncated` when the read stopped at its bound, so the counts may be low.
pub(super) struct GridRow {
	pub(super) repo: GridRepo,
	pub(super) counts: Option<[u32; DAYS]>,
	pub(super) failed: bool,
	pub(super) truncated: bool,
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
	let now = now_secs();
	let title = RichText::new("Activity across all repositories");
	let title_rect = ui
		.label(title.size(TEXT_DETAIL_TITLE).color(TEXT_BRIGHT))
		.rect;
	let count = activity_lead(state.repos.len());
	ui.label(RichText::new(count).size(TEXT_META).color(MUTED));
	ui.add_space(12.0);
	tiles(ui, state, now);
	ui.add_space(12.0);
	// Days count from the local date only once the offset is known. It is read beside the scan's
	// walk and lands before the rows; if that read failed, the scan's end settles on UTC, as the
	// clocks do (activity-screen clauses 14 to 16).
	let known = state.utc_offset.is_some() || !state.scanning;
	let today = known.then(|| local_today(now, state.utc_offset.unwrap_or(0)));
	let (mut drawn, quiet) = rows(state, now, today);
	// The pause control is drawn after the tiles, so it follows them in Tab order though it sits on
	// the title's row, and between the glyphs' phase step and their paint, so a press counts at once.
	activity_glyphs::advance(ui, state);
	activity_motion::control(ui, state, title_rect);
	let glyphs = activity_glyphs::begin(ui, state);
	// Under the Quiet tile every row is quiet, so nothing folds; otherwise the closing row opens
	// the quiet repositories into the grid as rows like any other (Roger 5Q-1 on 4051085). While
	// the glyphs show, a row that read as quiet stays in the grid holding its glyphs until all
	// fade together, and folds after (Roger 5Q-5 on 23fdba0).
	let folds = state.activity.filter != Some(Tile::Quiet) && glyphs.is_none();
	let quiet_count = quiet.len();
	let quiet_row_shown = folds && quiet_count > 0;
	// The grid is told when quiet rows sit folded in that row rather than in it, so an empty grid
	// says so instead of that nothing matches (audit-web-design-guidelines-1795327983).
	let folded = quiet_row_shown && !state.activity.quiet_open;
	if !folded {
		drawn.extend(quiet);
	}
	ui.scope(|ui| {
		// A solid bar takes its own lane beside the grid; the default floating bar was drawn over
		// today's column whenever the grid scrolled (captures at a3f5f71, slot EXIT #42532).
		ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
		egui::ScrollArea::vertical()
			.auto_shrink(false)
			.show(ui, |ui| {
				grid(ui, state, &drawn, today, glyphs.as_ref(), folded);
				if quiet_row_shown {
					quiet_row(ui, state, quiet_count);
				}
				legend(ui);
				focus_scroll::reveal(ui, "activity");
			});
	});
}

/// The rows to draw, filtered by the tile, newest activity first; and the quiet ones (read, with
/// no commit in the grid's days) apart, for the folded closing row. Without a `today` every row
/// is still counting, as if reading.
fn rows(state: &AppState, now: i64, today: Option<i64>) -> (Vec<GridRow>, Vec<GridRow>) {
	let reads = &state.activity.reads;
	let filter = state.activity.filter;
	let mut all: Vec<(Option<i64>, GridRow)> = state
		.repos
		.iter()
		.filter(|r| filter.is_none_or(|t| in_tile(t, r, reads.get(&r.path), now)))
		.map(|r| {
			let read = reads.get(&r.path);
			let (newest, counts) = match read {
				Some(ActivityRead::Read(a)) => (a.newest, today.map(|t| day_counts(&a.commits, t))),
				_ => (None, None),
			};
			let failed = matches!(read, Some(ActivityRead::Failed(_)));
			let truncated = matches!(read, Some(ActivityRead::Read(a)) if a.truncated);
			(
				newest,
				GridRow {
					repo: GridRepo::of(r),
					counts,
					failed,
					truncated,
				},
			)
		})
		.collect();
	all.sort_by_key(|(newest, _)| Reverse(*newest));
	let (quiet, active): (Vec<_>, Vec<_>) = all
		.into_iter()
		.map(|(_, row)| row)
		.partition(|r| r.counts.is_some_and(|c| c.iter().all(|n| *n == 0)));
	(active, quiet)
}

/// A legend swatch's height: a little shorter than a grid cell's 28 points, and still tall enough
/// for the four marks of the top step.
const LEGEND_CELL: f32 = 26.0;

/// The grid's five steps, from "Less" to "More", with the commits per day each one stands for.
/// Each swatch is painted as a day cell in that step, outline and marks included (Phillip #65461).
fn legend(ui: &mut Ui) {
	ui.add_space(8.0);
	ui.horizontal(|ui| {
		ui.label(RichText::new("Less").size(TEXT_SMALL).color(MUTED));
		for s in 0..5 {
			let size = egui::vec2(12.0, LEGEND_CELL);
			let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
			let fill = step_colour(s);
			activity_glyphs::paint_cell(ui.painter(), rect, None, (0, 0, 0), fill, Some(s));
		}
		let scale = "More · per day: 0, 1–3, 4–7, 8–15, 16+ commits";
		ui.label(RichText::new(scale).size(TEXT_SMALL).color(MUTED));
	});
}

/// The line under the title: how many repositories, and that the counts come from saved refs.
pub(super) fn activity_lead(count: usize) -> String {
	let repos = super::count_label(count, "repository", "repositories");
	format!("{repos} · Saved refs; no fetch")
}

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use repose_core::model::{BranchState, RepoKind, RepoSummary, StatusSummary};

	use super::{GridRepo, GridRow, activity_lead};
	use crate::screens::a11y::repo_name;

	#[test]
	fn the_lead_counts_one_repository_in_the_singular() {
		assert_eq!(activity_lead(1), "1 repository · Saved refs; no fetch");
		assert_eq!(activity_lead(2), "2 repositories · Saved refs; no fetch");
	}

	fn on_main(name: &str, kind: RepoKind) -> RepoSummary {
		let mut r = RepoSummary::new(PathBuf::from(format!("D:/src/{name}")), kind);
		r.branch = BranchState::Branch("main".into());
		r.short_hash = Some("0123abc".into());
		r.status = Some(StatusSummary {
			unstaged: 1,
			ahead: Some(2),
			..StatusSummary::default()
		});
		r
	}

	/// audit-performance-1795318837: a grid row holds a GridRepo, not a RepoSummary (this stops
	/// compiling if it goes back), and its accessible name is the list row's, word for word, for
	/// an error, a conflict and a worktree whose folder is gone.
	#[test]
	fn a_grid_row_names_itself_as_the_list_row_does() {
		let mut error = on_main("error", RepoKind::Repository);
		error.error = Some("fatal: unsafe repository".into());
		let mut conflicted = on_main("conflicted", RepoKind::Repository);
		if let Some(s) = conflicted.status.as_mut() {
			s.conflicts = 2;
		}
		let mut gone = on_main("gone", RepoKind::Worktree);
		gone.missing = true;
		for repo in [&error, &conflicted, &gone] {
			let row = GridRow {
				repo: GridRepo::of(repo),
				counts: None,
				failed: false,
				truncated: false,
			};
			assert_eq!(row.repo.accessible_name(), repo_name(repo));
		}
		// The names as main gave them before the grid had its own row type, written out, so a
		// change to row_name cannot pass by changing both sides (Morticia #110271).
		let named = |r: &RepoSummary| GridRepo::of(r).accessible_name();
		assert_eq!(
			named(&error),
			format!("error, main at 0123abc, {}, error", error.path.display())
		);
		assert_eq!(
			named(&conflicted),
			format!(
				"conflicted, main at 0123abc, {}, 2 ahead, 2 conflicts, 1 changed",
				conflicted.path.display()
			)
		);
		assert_eq!(
			named(&gone),
			format!("gone, main at 0123abc, {}, missing", gone.path.display())
		);
	}
}
