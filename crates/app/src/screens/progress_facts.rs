//! What the Progress screen says about a version and a week in words: the box a mark opens, the
//! hover text and the charts' accessible names all read these.

use repose_core::progress_store::Progress;

use super::count_label;
use crate::state::progress_lane::{Column, Lane, LaneLines};
use crate::state::progress_time::{Axis, date, thousands};

fn commits(n: u32) -> String {
	let noun = if n == 1 { "commit" } else { "commits" };
	format!("{} {noun}", thousands(n))
}

/// A version's day, and the commits and days since the one before it.
pub fn facts(progress: &Progress, index: usize) -> String {
	let release = progress.releases[index];
	let day = date(release.day);
	let Some(before) = index.checked_sub(1).map(|i| progress.releases[i]) else {
		return format!("{day} · the first version");
	};
	let since = progress.history.days.range(before.day + 1..=release.day);
	let count = commits(since.map(|(_, n)| n).sum());
	match release.day - before.day {
		0 => format!("{day} · the same day as {}", before.version),
		days => {
			let days = count_label(days as usize, "day", "days");
			format!("{day} · {count} and {days} after {}", before.version)
		}
	}
}

/// "Week of Jul 20, 2026", and that it isn't over yet for the last one.
pub fn week_name(axis: Axis, week: usize) -> String {
	let running = if axis.running == Some(week) {
		", so far"
	} else {
		""
	};
	format!("Week of {}{running}", date(axis.monday(week)))
}

/// All repositories' commits in a week, and the three busiest by name.
pub fn fleet_week(lanes: &[Lane], axis: Axis, week: usize) -> Vec<String> {
	let in_week = |l: &Lane| l.weeks.get(week).copied().unwrap_or(0);
	let mut busiest: Vec<&Lane> = lanes.iter().filter(|l| in_week(l) > 0).collect();
	busiest.sort_by_key(|l| std::cmp::Reverse(in_week(l)));
	let all = commits(busiest.iter().map(|l| in_week(l)).sum());
	let mut lines = vec![week_name(axis, week), format!("Together: {all}")];
	let named = busiest.iter().take(3);
	lines.extend(named.map(|l| format!("{}: {}", l.name, thousands(in_week(l)))));
	lines
}

/// One repository's commits, lines and versions in a week, and the version it stood at.
pub fn lane_week(lane: &Lane, axis: Axis, week: usize) -> Vec<String> {
	let mut lines = vec![format!("{}, {}", lane.name, week_name(axis, week))];
	lines.push(commits(lane.weeks.get(week).copied().unwrap_or(0)));
	if let Some(count) = lane.lines.as_ref().and_then(|l| l.weeks.get(week)) {
		lines.push(lines_of_code(*count));
	}
	let new: Vec<String> = lane
		.on_axis(axis)
		.filter(|(_, r)| axis.week(r.day) == Some(week))
		.map(|(_, r)| r.version.to_string())
		.collect();
	let end = axis.monday(week + 1);
	let stood = lane.releases.iter().rev().find(|r| r.day < end);
	if !new.is_empty() {
		lines.push(format!("New: {}", new.join(", ")));
	} else if let Some(r) = stood {
		lines.push(format!("At {}", r.version));
	}
	lines
}

/// The line under a lane's name.
pub fn lane_note(lane: &Lane) -> String {
	match &lane.read {
		None => return "reading…".into(),
		Some(Err(_)) => return "could not read".into(),
		Some(Ok(())) => {}
	}
	let version = lane.releases.last().map(|r| r.version.to_string());
	let version = version.unwrap_or_else(|| "no version".into());
	let lines = match &lane.lines {
		Some(lines) => lines_of_code(lines.today),
		None if lane.reading => "reading lines…".into(),
		None => "lines could not be read".into(),
	};
	format!("{version} · {lines}")
}

fn lines_of_code(n: i64) -> String {
	let noun = if n == 1 { "line" } else { "lines" };
	format!("{} {noun}", thousands(n.max(0) as u32))
}

/// What stands at a lane's right end, each with its height in the lane: its busiest week, how much
/// its lines grew and its commits, all in the chosen time.
pub fn lane_ends(lane: &Lane) -> Vec<(f32, String)> {
	let mut ends = Vec::new();
	let most = lane.weeks.iter().copied().max().unwrap_or(0);
	if most > 0 {
		ends.push((11.0, format!("most {}/wk", thousands(most))));
		ends.push((46.0, commits(lane.commits())));
	}
	if let Some(growth) = lane.lines.as_ref().map(growth) {
		let noun = if growth.ends_with('%') { " lines" } else { "" };
		ends.push((29.0, format!("{growth}{noun}")));
	}
	ends
}

/// "+52%", "new" for lines that all came in the chosen time, or "no change".
fn growth(lines: &LaneLines) -> String {
	match (lines.growth(), lines.before) {
		(0, _) => "no change".into(),
		(_, ..=0) => "new".into(),
		(growth, before) => {
			let percent = growth as f64 / before as f64 * 100.0;
			let sign = if growth > 0 { "+" } else { "−" };
			// A small change isn't none.
			let digits = usize::from(percent.abs() < 1.0);
			format!("{sign}{:.digits$}%", percent.abs())
		}
	}
}

/// The line above the first chart: how many commits, over which days, and the busiest week.
pub fn fleet_caption(fleet: &[u32], axis: Axis, today: i64) -> String {
	let last = today.min(axis.monday(axis.weeks) - 1);
	let days = format!("{} to {}", date(axis.start), date(last));
	let busiest = fleet
		.iter()
		.copied()
		.enumerate()
		.rev()
		.max_by_key(|(_, n)| *n);
	match busiest.filter(|(_, n)| *n > 0) {
		Some((week, most)) => format!(
			"{}, {days} · busiest week: {} with {}",
			commits(fleet.iter().sum()),
			date(axis.monday(week)),
			thousands(most)
		),
		None => format!("No commits from {days}."),
	}
}

/// How long ago the last version came: "16 days", "today" or "no version".
pub fn since_version(lane: &Lane, today: i64) -> String {
	match lane.releases.last().map(|r| today - r.day) {
		None if lane.read != Some(Ok(())) => String::new(),
		None => "no version".into(),
		Some(..=0) => "today".into(),
		Some(days) => count_label(days as usize, "day", "days"),
	}
}

/// The table's cells beside the name; empty where nothing is known.
pub fn table_cells(lane: &Lane, today: i64) -> Vec<(Column, String)> {
	let version = match (&lane.read, lane.releases.last()) {
		(_, Some(r)) => r.version.to_string(),
		(Some(Ok(())), None) => "none".into(),
		(Some(Err(_)), None) => "unread".into(),
		(None, None) => "reading…".into(),
	};
	let lines = lane.lines.as_ref();
	let growth = lines.map(|l| {
		let sign = if l.growth() < 0 { "−" } else { "+" };
		let count = thousands(l.growth().unsigned_abs() as u32);
		match growth(l) {
			percent if percent.ends_with('%') => format!("{sign}{count} ({percent})"),
			none if l.growth() == 0 => none,
			new => format!("{sign}{count} ({new})"),
		}
	});
	let commits = (lane.read == Some(Ok(()))).then(|| thousands(lane.commits()));
	vec![
		(Column::Version, version),
		(
			Column::Lines,
			lines
				.map(|l| thousands(l.today.max(0) as u32))
				.unwrap_or_default(),
		),
		(Column::Growth, growth.unwrap_or_default()),
		(Column::Commits, commits.unwrap_or_default()),
		(Column::Since, since_version(lane, today)),
	]
}
