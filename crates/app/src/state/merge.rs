//! Merging scan results into the rows by repository path, so a refresh never resets the selection
//! or scroll, and the lookups the screens share.

use std::path::Path;

use repose_core::model::{RepoSummary, StatusSummary};

use super::AppState;

/// What a status merge did.
pub(super) struct Merged {
	/// The read was accepted (not older than the row's).
	pub applied: bool,
	/// Something on the row differs from before: branch, hash, counts, file list or error. A
	/// second edit to an already-modified file changes none of these.
	pub changed: bool,
	pub head_changed: bool,
}

impl AppState {
	/// Replaces the rows with a fresh discovery. Returns false when a command-line selection was
	/// asked for and not found. An open diff or file follows the same rule as `select`: it closes
	/// when the selection moves to another repository or its own repository is gone, so a file
	/// from a vanished repository is never drawn under another one's header (Roger on e176de4).
	pub(super) fn merge_discovered(&mut self, fresh: Vec<RepoSummary>) -> bool {
		let before = self.selected.clone();
		let landed = self.replace_rows(fresh);
		let orphaned = |repo: &Path| {
			self.selected != before && self.selected.as_deref() != Some(repo)
				|| find(&self.repos, repo).is_none()
		};
		let close_diff = self.diff.as_ref().is_some_and(|d| orphaned(&d.open.repo));
		let close_file = self
			.file_view
			.as_ref()
			.is_some_and(|v| orphaned(&v.open.repo));
		if close_diff {
			self.close_diff();
		}
		if close_file {
			self.close_file();
		}
		// A removed row takes its discard question and waiting writes with it, so a folder that
		// comes back never has an old discard or stage run on whatever is there by then
		// (missing-worktree-folder-says-so clause 4, Roger #106456). Other rows' work stays.
		let gone = |repo: &Path| find(&self.repos, repo).is_none();
		if self.pending_discard.as_ref().is_some_and(|d| gone(&d.repo)) {
			self.pending_discard = None;
		}
		let repos = &self.repos;
		self.writes
			.waiting
			.retain(|w| find(repos, &w.repo).is_some());
		landed
	}

	fn replace_rows(&mut self, mut fresh: Vec<RepoSummary>) -> bool {
		// A selected worktree that drops out of the list hands the selection to its main
		// repository, not the first row (missing-worktree-folder-says-so clause 4).
		let heir = self
			.selected
			.as_ref()
			.and_then(|p| find(&self.repos, p))
			.and_then(|r| r.main_path.clone());
		// Keep statuses already known for paths that are still present.
		for row in &mut fresh {
			if let Some(old) = find(&self.repos, &row.path) {
				row.status = old.status.clone();
				row.changes = old.changes.clone();
				row.error = old.error.clone();
				row.missing = old.missing;
				row.checked_at = old.checked_at;
			}
			for wt in &mut row.worktrees {
				if let Some(old) = find(&self.repos, &wt.path) {
					wt.status = old.status.clone();
					wt.changes = old.changes.clone();
					wt.error = old.error.clone();
					wt.missing = old.missing;
					wt.checked_at = old.checked_at;
				}
			}
		}
		self.repos = fresh;
		self.order_pinned();
		let mut landed = true;
		if let Some(wanted) = self.requested_selection.take() {
			let key = repose_core::model::path_key;
			let hit = self.repos.iter().find_map(|r| {
				if key(&r.path) == key(&wanted) {
					return Some((r.path.clone(), None));
				}
				r.worktrees
					.iter()
					.find(|w| key(&w.path) == key(&wanted))
					.map(|w| (w.path.clone(), Some(r.path.clone())))
			});
			landed = hit.is_some();
			if let Some((path, parent)) = hit {
				// A linked worktree's row is drawn only under an expanded parent, so a start
				// from inside one opens the parent too (Morticia Low on dd01d61).
				if let Some(parent) = parent {
					self.expanded.insert(parent, true);
				}
				self.selected = Some(path);
				self.reveal_selected = true;
			}
		}
		if self
			.selected
			.as_ref()
			.is_none_or(|p| find(&self.repos, p).is_none())
		{
			let main = heir.filter(|m| find(&self.repos, m).is_some());
			self.selected = main.or_else(|| self.repos.first().map(|r| r.path.clone()));
			self.reveal_selected = true;
		}
		landed
	}

	/// Merges a status read into its row and says whether it applied and whether HEAD, the
	/// upstream or the ahead count changed, which is when a loaded history is stale.
	pub(super) fn merge_status(&mut self, fresh: RepoSummary) -> Merged {
		let none = Merged {
			applied: false,
			changed: false,
			head_changed: false,
		};
		let Some(row) = find_mut(&mut self.repos, &fresh.path) else {
			return none;
		};
		// A full Refresh can overlap a post-write re-read; the one that started reading later
		// wins, so an older scan result never overwrites a newer status.
		if row.checked_at > fresh.checked_at {
			return none;
		}
		let tracking =
			|s: &Option<StatusSummary>| s.as_ref().map(|s| (s.upstream.clone(), s.ahead));
		let head_changed = fresh.short_hash.is_some() && fresh.short_hash != row.short_hash
			|| tracking(&fresh.status) != tracking(&row.status);
		let changed = fresh.branch != row.branch
			|| (fresh.short_hash.is_some() && fresh.short_hash != row.short_hash)
			|| fresh.status != row.status
			|| fresh.changes != row.changes
			|| fresh.error != row.error
			|| fresh.missing != row.missing;
		row.branch = fresh.branch;
		row.short_hash = fresh.short_hash.or(row.short_hash.take());
		row.status = fresh.status;
		row.changes = fresh.changes;
		row.error = fresh.error;
		row.missing = fresh.missing;
		row.checked_at = fresh.checked_at;
		Merged {
			applied: true,
			changed,
			head_changed,
		}
	}
}

pub fn find<'a>(repos: &'a [RepoSummary], path: &Path) -> Option<&'a RepoSummary> {
	for r in repos {
		if r.path == path {
			return Some(r);
		}
		if let Some(w) = r.worktrees.iter().find(|w| w.path == path) {
			return Some(w);
		}
	}
	None
}

fn find_mut<'a>(repos: &'a mut [RepoSummary], path: &Path) -> Option<&'a mut RepoSummary> {
	for r in repos.iter_mut() {
		if r.path == path {
			return Some(r);
		}
		if let Some(w) = r.worktrees.iter_mut().find(|w| w.path == path) {
			return Some(w);
		}
	}
	None
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
