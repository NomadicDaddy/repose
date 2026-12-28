//! One repository as the Progress lanes draw it: its commits and lines of code per week of the
//! axis and its versions, and how the lanes are found, hidden and sorted.

use std::cmp::Reverse;
use std::path::PathBuf;

use repose_core::git::lines::{LineCount, LineHistory};
use repose_core::git::versions::Release;
use repose_core::model::RepoSummary;
use repose_core::progress_store::Progress;

use super::AppState;
use super::progress_time::Axis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
	#[default]
	Newest,
	Size,
	Growth,
	Versions,
	Name,
}

/// What stands below the chart of all commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
	#[default]
	Lanes,
	Table,
}

/// A column of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
	Name,
	Version,
	Lines,
	Growth,
	Commits,
	/// The days since the last version.
	Since,
}

/// Which lines of code count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineKinds {
	#[default]
	All,
	WithoutTests,
	WithoutDocuments,
}

impl LineKinds {
	fn of(self, count: LineCount) -> i64 {
		let LineCount {
			code,
			tests,
			documents,
		} = count;
		match self {
			Self::All => code + tests + documents,
			Self::WithoutTests => code + documents,
			Self::WithoutDocuments => code + tests,
		}
	}
}

/// The lines of code at the end of each week of the axis, just before it, and today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneLines {
	pub weeks: Vec<i64>,
	pub before: i64,
	pub today: i64,
}

impl LaneLines {
	fn new(history: &LineHistory, kinds: LineKinds, axis: Axis) -> Self {
		let sum = |changes: &mut dyn Iterator<Item = (&i64, &LineCount)>| -> i64 {
			changes.map(|(_, c)| kinds.of(*c)).sum()
		};
		let before = sum(&mut history.days.range(..axis.start));
		let mut now = before;
		let weeks = (0..axis.weeks).map(|week| {
			let days = axis.monday(week)..axis.monday(week + 1);
			now += sum(&mut history.days.range(days));
			now
		});
		Self {
			weeks: weeks.collect(),
			before,
			today: sum(&mut history.days.iter()),
		}
	}

	pub fn growth(&self) -> i64 {
		self.weeks.last().map_or(0, |end| end - self.before)
	}
}

pub struct Lane {
	pub path: PathBuf,
	pub name: String,
	/// Commits per week of the axis; empty while it is unread.
	pub weeks: Vec<u32>,
	/// Every version, oldest first, those before the axis included.
	pub releases: Vec<Release>,
	/// None until the lines are read, and when they can't be.
	pub lines: Option<LaneLines>,
	pub newest: Option<i64>,
	/// None while it is being read, else whether that worked.
	pub read: Option<Result<(), String>>,
	/// The present reading hasn't answered for it yet; what is shown is from before, or a part.
	pub reading: bool,
}

impl Lane {
	fn new(repo: &RepoSummary, state: &AppState, axis: Axis) -> Self {
		let read = state.progress.reads.get(&repo.path);
		let mut lane = Self {
			path: repo.path.clone(),
			name: repo.name.clone(),
			weeks: Vec::new(),
			releases: Vec::new(),
			lines: None,
			newest: None,
			read: read.map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone)),
			reading: !state.progress.answered.contains(&repo.path),
		};
		if let Some(Ok(progress)) = read {
			lane.fill(progress, state.progress.line_kinds, axis);
		}
		lane
	}

	fn fill(&mut self, progress: &Progress, kinds: LineKinds, axis: Axis) {
		self.weeks = vec![0; axis.weeks];
		for (day, count) in progress.history.days.range(axis.start..) {
			if let Some(week) = axis.week(*day) {
				self.weeks[week] += count;
			}
		}
		self.releases.clone_from(&progress.releases);
		self.newest = progress.history.newest;
		let lines = progress.lines.as_ref();
		self.lines = lines.map(|l| LaneLines::new(l, kinds, axis));
	}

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
	/// The repositories whose name has what was typed.
	fn found(&self) -> impl Iterator<Item = &RepoSummary> {
		let needle = self.progress.find.trim().to_lowercase();
		let named = move |r: &&RepoSummary| r.name.to_lowercase().contains(&needle);
		self.repos.iter().filter(named)
	}

	/// The time the charts cover; everything begins with the oldest commit of what was found.
	pub fn progress_axis(&self) -> Axis {
		if let Some((first, last)) = self.progress.zoom {
			return Axis::between(first, last, self.today());
		}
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
		let lanes = self.found().map(|r| Lane::new(r, self, axis));
		// One still being read, or that failed, stays: hiding it would claim something.
		let stays =
			|l: &Lane| !self.progress.hide_idle || l.read != Some(Ok(())) || l.commits() > 0;
		let mut lanes: Vec<Lane> = lanes.filter(stays).collect();
		let lines = |l: &Lane, of: fn(&LaneLines) -> i64| Reverse(l.lines.as_ref().map(of));
		match self.progress.sort {
			Sort::Newest => lanes.sort_by_key(|l| Reverse(l.newest)),
			Sort::Size => lanes.sort_by_key(|l| lines(l, |l| l.today)),
			Sort::Growth => lanes.sort_by_key(|l| lines(l, LaneLines::growth)),
			Sort::Versions => lanes.sort_by_key(|l| Reverse(l.on_axis(axis).count())),
			Sort::Name => lanes.sort_by_key(|l| l.name.to_lowercase()),
		}
		lanes
	}
}
