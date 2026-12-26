//! `--select` on any folder, at start-up and from a hand-off alike (open-in-repose-from-explorer
//! clauses 1 to 3 and 7 to 11): the folder resolves to the row that holds it; a row discovery
//! hasn't listed has its folder added to the roots, which the status line says; and a folder that
//! opens nothing gets a notice across the top of the window (screens/refused_notice.rs).

use std::path::{Path, PathBuf};

use eframe::egui;
use repose_core::discovery::{Holding, holding};
use repose_core::model::path_key;

use super::AppState;

impl AppState {
	/// The start-up route for `--select`: Activity stays shown unless the folder opens a
	/// repository, since there is no earlier selection to keep (clause 3). A hand-off already
	/// waiting when the window starts is read by the listener's first poll, after this, so when
	/// both name a folder the hand-off's ends up selected: it is the later request (Morticia
	/// #111506).
	pub fn start_select(&mut self, ctx: &egui::Context, folder: PathBuf) {
		self.start_on(None);
		self.ask_for(ctx, folder);
	}

	/// Opens on the repository or worktree that holds `folder`. Returns false when nothing was
	/// selected or asked for: the folder is in no repository, or its `.git` can't be read. An
	/// earlier --file or --open for another repository is dropped when this one succeeds, even
	/// while that repository's row is still selected (Roger #111843).
	pub fn ask_for(&mut self, ctx: &egui::Context, folder: PathBuf) -> bool {
		let earlier = self.open_request.take();
		let asked = self.resolve(ctx, folder);
		self.open_request = earlier.filter(|request| !asked || self.opens_on(&request.repo));
		asked
	}

	fn resolve(&mut self, ctx: &egui::Context, folder: PathBuf) -> bool {
		self.select_note = None;
		self.refused = None;
		if self.land(&folder) {
			return true;
		}
		let target = match holding(&folder) {
			Holding::Row(row) => row,
			Holding::Submodule { checkout, parent } => {
				self.select_note = Some(format!(
					"{} is a submodule of {}; showing {}.",
					checkout.display(),
					parent.display(),
					parent.display()
				));
				parent
			}
			Holding::Malformed(dir) => {
				return self.refuse(format!(
					"{} has a .git repose can't read, so nothing was added.",
					dir.display()
				));
			}
			Holding::Outside => {
				return self.refuse(format!(
					"{} is not inside a Git repository.",
					folder.display()
				));
			}
		};
		if self.land(&target) {
			return true;
		}
		// Refused here, before either route waits for a scan, so nothing is left asked for. A
		// drive that is already a root may still be listed when the scan lands, so it goes on.
		let key = path_key(&target);
		if target.parent().is_none() && !self.config.roots.iter().any(|r| path_key(r) == key) {
			return self.refuse(whole_drive(&target));
		}
		if self.discovering {
			// The scan under way may still list it: wait for its result, and add the root only
			// if it still isn't there (`add_unlisted`). Earlier requests waiting on the same scan
			// stay in the list, so none of their roots is lost (clause 2). Once that result has
			// landed, the scan's statuses are still being read, but its rows are known, so the
			// root is added now (Morticia #111741).
			self.start_on(Some(target.clone()));
			self.unlisted.push(target);
			return true;
		}
		self.add_roots(ctx, vec![target.clone()], Some(target))
	}

	/// Nothing opens, for the reason `why`: the notice says it, in place of any earlier note.
	/// Always false, as `ask_for` answers for a folder that opened nothing.
	fn refuse(&mut self, why: String) -> bool {
		self.select_note = None;
		self.refused = Some(why);
		false
	}

	/// After a scan lands: every folder asked for during it that the scan didn't list has its
	/// folder added to the roots, in one save (clauses 2 and 7). `landed` is false when the latest
	/// request was not listed; it is then the last one waiting, and is selected after the rescan.
	/// A later request that landed at once keeps its selection.
	pub(super) fn add_unlisted(&mut self, ctx: &egui::Context, landed: bool) {
		let waiting = std::mem::take(&mut self.unlisted);
		let missing: Vec<PathBuf> = waiting
			.into_iter()
			.filter(|p| self.listed(p).is_none())
			.collect();
		let select = if landed {
			None
		} else {
			missing.last().cloned()
		};
		if !missing.is_empty() {
			self.add_roots(ctx, missing, select);
		}
	}

	/// The listed row or worktree at `path` whatever its spelling, with a worktree's main row.
	fn listed(&self, path: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
		let key = path_key(path);
		self.repos.iter().find_map(|r| {
			if path_key(&r.path) == key {
				return Some((r.path.clone(), None));
			}
			let wt = r.worktrees.iter().find(|w| path_key(&w.path) == key)?;
			Some((wt.path.clone(), Some(r.path.clone())))
		})
	}

	/// Selects the listed row or worktree at `path`, expanding a worktree's main row (clause 8).
	/// A later request wins over one still waiting for a scan.
	fn land(&mut self, path: &Path) -> bool {
		let Some((row, parent)) = self.listed(path) else {
			return false;
		};
		if let Some(parent) = parent {
			self.expanded.insert(parent, true);
		}
		self.requested_selection = None;
		self.select(row);
		self.reveal_selected = true;
		true
	}

	/// Adds `repos` to the roots with the save the Settings screen uses, then rescans, selecting
	/// `select` when the scan lands. A failed save changes nothing and says so in the notice (clause 9).
	/// Every addition starts from the config the last one left, on the one UI thread, so requests
	/// arriving together keep every root (clause 2). A repository that is a whole drive or share
	/// (`D:\`, `\\server\share\`) is never added: as a root, every scan would walk all of that
	/// drive to `depth` and list each repository under it (Morticia #111506). `ask_for` refuses
	/// one that isn't a root; this catches a drive root the scan didn't list.
	fn add_roots(
		&mut self,
		ctx: &egui::Context,
		repos: Vec<PathBuf>,
		mut select: Option<PathBuf>,
	) -> bool {
		let (whole, repos): (Vec<PathBuf>, Vec<PathBuf>) =
			repos.into_iter().partition(|r| r.parent().is_none());
		if let Some(drive) = whole.first() {
			self.refuse(whole_drive(drive));
			if select.as_deref().is_some_and(|s| s.parent().is_none()) {
				select = None;
			}
		}
		if repos.is_empty() {
			return false;
		}
		let mut next = self.config.clone();
		for repo in &repos {
			let key = path_key(repo);
			if !next.roots.iter().any(|r| path_key(r) == key) {
				next.roots.push(repo.clone());
			}
		}
		let names: Vec<String> = repos.iter().map(|r| r.display().to_string()).collect();
		let names = names.join(", ");
		if let Some(file) = &self.config_path
			&& let Err(e) = repose_core::settings::save(file, &self.config, &next)
		{
			return self.refuse(format!("{names} not added to the roots: {e}"));
		}
		self.config = next;
		let added = format!("Added {names} to the roots.");
		self.select_note = Some(match self.select_note.take() {
			Some(note) => format!("{note} {added}"),
			None => added,
		});
		if select.is_some() {
			self.start_on(select);
		}
		self.start_scan(ctx);
		true
	}
}

/// Why a repository that is a whole drive or share was refused.
fn whole_drive(drive: &Path) -> String {
	format!(
		"{} is a whole drive or share, so it was not added to the roots.",
		drive.display()
	)
}
