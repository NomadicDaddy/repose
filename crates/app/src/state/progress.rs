//! The Progress screen's state (progress-screen): what is shown and how, and each repository's
//! commits, versions and lines of code, read on two background threads under a serial so a stale read is dropped.
//! What was read before comes from its file, and only what is new from git.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use repose_core::git::commands::Cancel;
use repose_core::git::release_notes::read_notes;
use repose_core::git::versions::Version;
use repose_core::progress_store::{Progress, folder, load, prune, save};

use super::activity::{ActivityRead, local_today, now_secs};
use super::progress_lane::{Column, LineKinds, Sort, View};
use super::progress_time::Span;
use super::{AppState, Msg};

/// Histories read at once (clause 10): they are long, and the read pool has other work.
const WORKERS: usize = 2;

pub enum ProgressMsg {
	/// What an earlier run kept, or this reading has so far, shown until the repository is read.
	Early { path: PathBuf, progress: Progress },
	Read {
		serial: u64,
		path: PathBuf,
		result: Result<Progress, String>,
	},
	Notes {
		path: PathBuf,
		version: Version,
		result: Result<Vec<String>, String>,
	},
}

/// The box a version mark opens.
#[derive(Debug, Clone)]
pub struct VersionBox {
	pub path: PathBuf,
	pub version: Version,
	/// "Mar 3, 2026 · 42 commits and 58 days after v1.3.0".
	pub facts: String,
	/// The versions that open one after the other: a clicked mark's, or for Enter those of a week.
	pub group: Vec<Version>,
	/// Whether the group is a mark's, so that another click on it goes on as well.
	pub by_click: bool,
	pub at: egui::Pos2,
	/// The changelog's entries; None while they are read.
	pub notes: Option<Result<Vec<String>, String>>,
}

impl VersionBox {
	/// What opens the next version, in words; none for one that stands alone. After a click it names
	/// the click alone, because the lanes needn't have the keyboard then (Morticia #124924).
	pub fn hint(&self) -> Option<String> {
		let next = after(&self.group, self.version).filter(|v| *v != self.version)?;
		let how = if self.by_click {
			"Click"
		} else {
			"Press Enter"
		};
		Some(format!("{how} again for {next}."))
	}
}

/// The version that follows `version` in its group, the first after the last.
pub fn after(group: &[Version], version: Version) -> Option<Version> {
	let now = group.iter().position(|v| *v == version)?;
	Some(group[(now + 1) % group.len()])
}

pub struct ProgressState {
	pub shown: bool,
	pub span: Span,
	pub view: View,
	pub sort: Sort,
	/// The table's column and whether its highest stand first.
	pub table_sort: (Column, bool),
	/// Bars and lines of code scaled alike for every lane instead of each to its own most.
	pub same_scale: bool,
	pub line_kinds: LineKinds,
	pub hide_idle: bool,
	pub find: String,
	pub reads: HashMap<PathBuf, Result<Progress, String>>,
	/// The repositories the present reading has answered for, and how many it asks.
	pub answered: HashSet<PathBuf>,
	pub asked: usize,
	/// The week the pointer or the keyboard is on, drawn through every chart.
	pub week: Option<usize>,
	/// The Mondays of the weeks being marked for a closer look, from where the mark began to where it
	/// is. Days, because the axis can move under it while repositories are read.
	pub marked: Option<(i64, i64)>,
	/// The first and last Monday of the part looked at instead of `span`.
	pub zoom: Option<(i64, i64)>,
	/// The lane the keyboard is on.
	pub row: usize,
	pub version_box: Option<VersionBox>,
	serial: u64,
	walk: Cancel,
}

impl Default for ProgressState {
	fn default() -> Self {
		Self {
			shown: false,
			span: Span::default(),
			view: View::default(),
			sort: Sort::default(),
			table_sort: (Column::Growth, true),
			same_scale: false,
			line_kinds: LineKinds::default(),
			hide_idle: false,
			find: String::new(),
			reads: HashMap::new(),
			answered: HashSet::new(),
			asked: 0,
			week: None,
			marked: None,
			zoom: None,
			row: 0,
			version_box: None,
			serial: 0,
			walk: Cancel::new(),
		}
	}
}

impl AppState {
	/// Shows Progress and reads every repository on from what is known; during a scan the read
	/// waits for the scan's end.
	pub fn show_progress(&mut self, ctx: &egui::Context) {
		self.activity.shown = false;
		self.progress.shown = true;
		if !self.scanning {
			self.read_progress(ctx);
		}
	}

	/// Leaves the screen. What has been read stays; no further reading starts.
	pub(super) fn leave_progress(&mut self) {
		self.progress.shown = false;
		self.progress.version_box = None;
		self.progress.marked = None;
		self.stop_progress();
	}

	/// Stops the reading. A repository in the middle of it gives up before its next git command, and
	/// that isn't a failure of its own, so its answer no longer counts (Morticia #124311).
	pub(super) fn stop_progress(&mut self) {
		self.progress.serial += 1;
		self.progress.walk.cancel();
		self.progress.walk = Cancel::new();
	}

	/// Reads every top-level repository, the ones with the newest known commit first.
	pub fn read_progress(&mut self, ctx: &egui::Context) {
		self.stop_progress();
		let newest = |path: &PathBuf| match self.activity.reads.get(path) {
			Some(ActivityRead::Read(a)) => a.newest,
			_ => None,
		};
		let mut paths: Vec<PathBuf> = self.repos.iter().map(|r| r.path.clone()).collect();
		paths.sort_by_key(|p| std::cmp::Reverse(newest(p)));
		self.progress.answered.clear();
		self.progress.asked = paths.len();
		// Without a config file, as in the tests, nothing is kept.
		let kept = self.config_path.as_deref().map(folder);
		if let Some(kept) = kept.clone() {
			let (listed, today) = (paths.clone(), self.today());
			let (tx, ctx) = (self.sender(), ctx.clone());
			std::thread::spawn(move || {
				for path in &listed {
					if let Some(progress) = load(&kept, path) {
						let path = path.clone();
						let _ = tx.send(Msg::Progress(ProgressMsg::Early { path, progress }));
					}
				}
				ctx.request_repaint();
				// A file that can't be removed now is tried again the next time.
				let _ = prune(&kept, &listed, today);
			});
		}
		let queue = Arc::new(Mutex::new(VecDeque::from(paths)));
		for _ in 0..WORKERS {
			let (queue, kept) = (Arc::clone(&queue), kept.clone());
			let (serial, walk) = (self.progress.serial, self.progress.walk.clone());
			let (tx, ctx) = (self.sender(), ctx.clone());
			std::thread::spawn(move || {
				while !walk.is_cancelled() {
					let next = queue.lock().ok().and_then(|mut q| q.pop_front());
					let Some(path) = next else { break };
					let early = |progress: &Progress| {
						let (path, progress) = (path.clone(), progress.clone());
						let _ = tx.send(Msg::Progress(ProgressMsg::Early { path, progress }));
						ctx.request_repaint();
					};
					let result = read_on(&path, kept.as_deref(), &walk, early);
					let _ = tx.send(Msg::Progress(ProgressMsg::Read {
						serial,
						path,
						result,
					}));
					ctx.request_repaint();
				}
			});
		}
	}

	pub(super) fn merge_progress(&mut self, msg: ProgressMsg) {
		match msg {
			ProgressMsg::Early { path, progress } => {
				self.progress.reads.entry(path).or_insert(Ok(progress));
			}
			ProgressMsg::Read {
				serial,
				path,
				result,
			} => {
				if serial == self.progress.serial {
					self.progress.answered.insert(path.clone());
					self.progress.reads.insert(path, result);
				}
			}
			ProgressMsg::Notes {
				path,
				version,
				result,
			} => {
				let open = self.progress.version_box.as_mut();
				if let Some(b) = open.filter(|b| b.path == path && b.version == version) {
					b.notes = Some(result);
				}
			}
		}
	}

	/// Today's local date; UTC until the offset is known.
	pub fn today(&self) -> i64 {
		local_today(now_secs(), self.utc_offset.unwrap_or(0))
	}

	/// Shows the box of a version and reads its changelog entries for it.
	pub fn open_version(&mut self, ctx: &egui::Context, version_box: VersionBox) {
		let (path, version) = (version_box.path.clone(), version_box.version);
		self.progress.version_box = Some(version_box);
		let (tx, ctx) = (self.sender(), ctx.clone());
		std::thread::spawn(move || {
			let result = read_notes(&path, version, &Cancel::new()).map_err(|e| e.to_string());
			let _ = tx.send(Msg::Progress(ProgressMsg::Notes {
				path,
				version,
				result,
			}));
			ctx.request_repaint();
		});
	}
}

/// Reads `path` on from its kept file and keeps what is new. A file that can't be written costs
/// only a full read the next time.
fn read_on(
	path: &Path,
	kept: Option<&Path>,
	walk: &Cancel,
	early: impl FnOnce(&Progress),
) -> Result<Progress, String> {
	let known = kept.and_then(|k| load(k, path));
	let progress = Progress::read(path, known.as_ref(), walk, early).map_err(|e| e.to_string())?;
	if let Some(kept) = kept.filter(|_| known.as_ref() != Some(&progress)) {
		let _ = save(kept, path, &progress);
	}
	Ok(progress)
}
