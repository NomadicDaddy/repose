//! `--file` and `--open`, held for the repository they were asked for until a scan selects it
//! (open-in-repose-from-explorer clauses 2 and 4, Roger #111735). A request names its repository
//! when it is made, so a later `--select` elsewhere drops it rather than opening it on the wrong
//! repository, and it survives the second scan that a newly added root needs.

use std::path::{Path, PathBuf};

use eframe::egui;
use repose_core::model::{DiffSource, path_key};

use super::{AppState, FileRev, OpenDiff, OpenFile};

/// A diff and a file to open on `repo` once a scan has selected it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRequest {
	pub repo: PathBuf,
	/// `--file` and whether `--inline` came with it.
	pub diff: Option<(String, bool)>,
	pub file: Option<String>,
}

impl AppState {
	/// Holds `diff` and `file` for the repository this launch is opening on: the one waiting for
	/// a scan, or the one selected. With neither, there is no repository to open them on, so they
	/// are dropped.
	pub fn request_open(&mut self, diff: Option<(String, bool)>, file: Option<String>) {
		if diff.is_none() && file.is_none() {
			return;
		}
		let repo = self.opening_on().cloned();
		self.open_request = repo.map(|repo| OpenRequest { repo, diff, file });
	}

	/// The repository this window is opening on: the one waiting for a scan, else the selected.
	fn opening_on(&self) -> Option<&PathBuf> {
		self.requested_selection.as_ref().or(self.selected.as_ref())
	}

	/// Whether `repo` is the repository this window is opening on, whatever its spelling.
	pub(super) fn opens_on(&self, repo: &Path) -> bool {
		self.opening_on()
			.is_some_and(|p| path_key(p) == path_key(repo))
	}

	/// After a scan lands: opens the request if its repository is now selected. If that
	/// repository is what the next scan is for (its root was just added), the request waits for
	/// that scan. Otherwise the selection is some other row, and the request is dropped.
	pub(super) fn open_requested(&mut self, ctx: &egui::Context) {
		let Some(request) = self.open_request.take() else {
			return;
		};
		let key = path_key(&request.repo);
		let is = |p: &Option<PathBuf>| p.as_deref().is_some_and(|p| path_key(p) == key);
		if is(&self.requested_selection) {
			self.open_request = Some(request);
			return;
		}
		if !is(&self.selected) {
			return;
		}
		let repo = self.selected.clone().unwrap_or(request.repo);
		if let Some((path, inline)) = request.diff {
			let diff = OpenDiff {
				repo: repo.clone(),
				source: DiffSource::Working,
				paths: vec![path.clone()],
				display: path,
			};
			self.open_diff_in(diff, inline, ctx);
		}
		if let Some(path) = request.file {
			let file = OpenFile {
				repo,
				rev: FileRev::Head,
				path,
				size: None,
			};
			self.open_file(file, ctx);
		}
	}
}
