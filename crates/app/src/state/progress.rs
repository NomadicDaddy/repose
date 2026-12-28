//! The Progress screen's state (progress-screen): what is shown and how, and each repository's
//! commits and versions, read on two background threads under a serial so a stale read is dropped.
//! What was read before comes from its file, and only what is new from git.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use repose_core::git::commands::Cancel;
use repose_core::git::release_notes::read_notes;
use repose_core::git::versions::{Release, Version};
use repose_core::model::RepoSummary;
use repose_core::progress_store::{Progress, folder, load, prune, save};

use super::activity::{ActivityRead, local_today, now_secs};
use super::progress_time::{Axis, Span};
use super::{AppState, Msg};

/// Histories read at once (clause 10): they are long, and the read pool has other work.
const WORKERS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
	#[default]
	Newest,
	Versions,
	Name,
}

pub enum ProgressMsg {
	/// What an earlier run kept, shown until the repository has been read on.
	Kept { path: PathBuf, progress: Progress },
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
	pub at: egui::Pos2,
	/// The changelog's entries; None while they are read.
	pub notes: Option<Result<Vec<String>, String>>,
}

#[derive(Default)]
pub struct ProgressState {
	pub shown: bool,
	pub span: Span,
	pub sort: Sort,
	/// Bars scaled alike for every lane instead of each to its own busiest week.
	pub same_scale: bool,
	pub hide_idle: bool,
	pub find: String,
	pub reads: HashMap<PathBuf, Result<Progress, String>>,
	/// How many repositories the present reading has answered for, and how many it asks.
	pub answered: (usize, usize),
	/// The week the pointer or the keyboard is on, drawn through every chart.
	pub week: Option<usize>,
	/// The lane the keyboard is on.
	pub row: usize,
	pub version_box: Option<VersionBox>,
	serial: u64,
	walk: Cancel,
}

/// One repository as the lanes draw it.
pub struct Lane {
	pub path: PathBuf,
	pub name: String,
	/// Commits per week of the axis; empty while it is unread.
	pub weeks: Vec<u32>,
	/// Every version, oldest first, those before the axis included.
	pub releases: Vec<Release>,
	pub newest: Option<i64>,
	/// None while it is being read, else whether that worked.
	pub read: Option<Result<(), String>>,
}

impl Lane {
	pub fn commits(&self) -> u32 {
		self.weeks.iter().sum()
	}

	/// The versions on the axis, each with its place in `releases`.
	pub fn on_axis(&self, axis: Axis) -> impl DoubleEndedIterator<Item = (usize, &Release)> {
		let all = self.releases.iter().enumerate();
		all.filter(move |(_, r)| axis.week(r.day).is_some())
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
		self.progress.answered = (0, paths.len());
		// Without a config file, as in the tests, nothing is kept.
		let kept = self.config_path.as_deref().map(folder);
		if let Some(kept) = kept.clone() {
			let (listed, today) = (paths.clone(), self.today());
			let (tx, ctx) = (self.sender(), ctx.clone());
			std::thread::spawn(move || {
				for path in &listed {
					if let Some(progress) = load(&kept, path) {
						let path = path.clone();
						let _ = tx.send(Msg::Progress(ProgressMsg::Kept { path, progress }));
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
					let result = read_on(&path, kept.as_deref(), &walk);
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
			ProgressMsg::Kept { path, progress } => {
				self.progress.reads.entry(path).or_insert(Ok(progress));
			}
			ProgressMsg::Read {
				serial,
				path,
				result,
			} => {
				if serial == self.progress.serial {
					self.progress.answered.0 += 1;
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

	/// The repositories whose name has what was typed.
	fn found(&self) -> impl Iterator<Item = &RepoSummary> {
		let needle = self.progress.find.trim().to_lowercase();
		let named = move |r: &&RepoSummary| r.name.to_lowercase().contains(&needle);
		self.repos.iter().filter(named)
	}

	/// The time the charts cover; everything begins with the oldest commit of what was found.
	pub fn progress_axis(&self) -> Axis {
		let read = self
			.found()
			.filter_map(|r| self.progress.reads.get(&r.path));
		let first = read
			.flatten()
			.filter_map(|p| p.history.days.keys().next().copied())
			.min();
		Axis::new(self.progress.span, self.today(), first)
	}

	/// The lanes to draw, filtered and sorted.
	pub fn progress_lanes(&self, axis: Axis) -> Vec<Lane> {
		let mut lanes: Vec<Lane> = self
			.found()
			.map(|r| {
				let read = self.progress.reads.get(&r.path);
				let mut lane = Lane {
					path: r.path.clone(),
					name: r.name.clone(),
					weeks: Vec::new(),
					releases: Vec::new(),
					newest: None,
					read: read.map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone)),
				};
				if let Some(Ok(p)) = read {
					lane.weeks = vec![0; axis.weeks];
					for (day, count) in p.history.days.range(axis.start..) {
						if let Some(week) = axis.week(*day) {
							lane.weeks[week] += count;
						}
					}
					lane.releases.clone_from(&p.releases);
					lane.newest = p.history.newest;
				}
				lane
			})
			// One still being read, or that failed, stays: hiding it would claim something.
			.filter(|l| !self.progress.hide_idle || l.read != Some(Ok(())) || l.commits() > 0)
			.collect();
		match self.progress.sort {
			Sort::Newest => lanes.sort_by_key(|l| std::cmp::Reverse(l.newest)),
			Sort::Versions => lanes.sort_by_key(|l| std::cmp::Reverse(l.on_axis(axis).count())),
			Sort::Name => lanes.sort_by_key(|l| l.name.to_lowercase()),
		}
		lanes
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
fn read_on(path: &Path, kept: Option<&Path>, walk: &Cancel) -> Result<Progress, String> {
	let known = kept.and_then(|k| load(k, path));
	let progress = Progress::read(path, known.as_ref(), walk).map_err(|e| e.to_string())?;
	if let Some(kept) = kept.filter(|_| known.as_ref() != Some(&progress)) {
		let _ = save(kept, path, &progress);
	}
	Ok(progress)
}
