//! The version marks of a Progress lane (progress-screen clause 7): a diamond for a new first
//! number, a triangle for a second and a short stroke for a third, and which of them have room for
//! their number beside them.

use std::ops::RangeInclusive;

use eframe::egui::{self, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};
use repose_core::git::versions::Version;

use crate::state::progress_lane::Lane;
use crate::state::progress_time::Axis;
use crate::theme::*;

/// Half a mark's width.
const HALF: f32 = 4.5;
/// How far below a lane's top the marks' middle lies.
const LINE: f32 = 11.0;
/// How far from a mark a click still opens it.
const REACH: f32 = 8.0;

/// Which number of a version is new, the most important first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mark {
	Major,
	Minor,
	Patch,
}

impl Mark {
	fn of(v: Version) -> Self {
		match (v.major, v.minor, v.patch) {
			(1.., 0, 0) => Self::Major,
			(_, _, 0) => Self::Minor,
			_ => Self::Patch,
		}
	}

	/// The number written beside it: "v2" or "2.1", and none for a third number.
	fn label(self, v: Version) -> Option<String> {
		match self {
			Self::Major => Some(format!("v{}", v.major)),
			Self::Minor => Some(format!("{}.{}", v.major, v.minor)),
			Self::Patch => None,
		}
	}
}

pub(super) fn paint_mark(painter: &egui::Painter, at: Pos2, mark: Mark) {
	let colour = WARN.get();
	let points = match mark {
		Mark::Major => vec![
			vec2(0.0, -HALF),
			vec2(HALF, 0.0),
			vec2(0.0, HALF),
			vec2(-HALF, 0.0),
		],
		Mark::Minor => vec![
			vec2(0.0, -HALF + 1.0),
			vec2(HALF - 0.5, 3.5),
			vec2(-HALF + 0.5, 3.5),
		],
		Mark::Patch => {
			painter.vline(at.x, at.y - 3.5..=at.y + 3.5, Stroke::new(1.5, colour));
			return;
		}
	};
	let points = points.into_iter().map(|p| at + p).collect();
	painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
}

/// The marks painted in one lane: each one's place, and its version's in `Lane::releases`.
pub(super) struct Marks(Vec<(usize, Pos2)>);

impl Marks {
	/// The marks a click at `at` means, if some are near enough: those of one day share a place.
	pub(super) fn nearest(&self, at: Pos2) -> Option<(Vec<usize>, Pos2)> {
		let near = self.0.iter().filter(|(_, p)| p.distance(at) <= REACH);
		let (_, place) = near.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))?;
		let there = self.0.iter().filter(|(_, p)| p == place);
		Some((there.map(|(i, _)| *i).collect(), *place))
	}
}

/// Which of the versions at one place to open, and the one another click or Enter opens then: the
/// most important first, then newer ones, each after the `open` one in turn.
pub(super) fn in_turn(
	lane: &Lane,
	mut versions: Vec<usize>,
	open: Option<Version>,
) -> Option<(usize, Option<usize>)> {
	let version = |i: usize| lane.releases[i].version;
	versions.sort_by_key(|i| (Mark::of(version(*i)), std::cmp::Reverse(*i)));
	let shown = versions.iter().position(|i| Some(version(*i)) == open);
	let mut turn = versions.iter().cycle().skip(shown.map_or(0, |n| n + 1));
	let first = *turn.next()?;
	Some((first, turn.next().copied().filter(|i| *i != first)))
}

/// Paints the lane's versions and as many of their numbers as fit.
pub(super) fn marks(painter: &egui::Painter, plot: Rect, lane: &Lane, axis: Axis) -> Marks {
	let font = FontId::proportional(TEXT_SMALL);
	// The middle of its day.
	let day = plot.width() / (7 * axis.weeks) as f32;
	let place = |d| plot.left() + axis.share(d) * plot.width() + day / 2.0;
	let mut found = Vec::new();
	let mut labels = Vec::new();
	for (index, release) in lane.on_axis(axis) {
		let at = pos2(place(release.day), plot.top() + LINE);
		let mark = Mark::of(release.version);
		paint_mark(painter, at, mark);
		found.push((index, at));
		let text = mark.label(release.version);
		let galley = text.map(|t| painter.layout_no_wrap(t, font.clone(), WARN.get()));
		labels.push((at.x, mark, galley));
	}
	let widths: Vec<(f32, Mark, Option<f32>)> = labels
		.iter()
		.map(|(x, mark, galley)| (*x, *mark, galley.as_ref().map(|g| g.size().x)))
		.collect();
	for (fits, (x, _, galley)) in fitting(&widths, plot.right()).into_iter().zip(labels) {
		if let Some(galley) = galley.filter(|_| fits) {
			let top = plot.top() + LINE - galley.size().y / 2.0;
			painter.galley(pos2(x + HALF + 2.0, top), galley, WARN.get());
		}
	}
	Marks(found)
}

/// Which labels, given as mark place, kind and label width, can stand at the right of their mark
/// without touching a mark or another label; first numbers choose first, then newer ones.
fn fitting(marks: &[(f32, Mark, Option<f32>)], right: f32) -> Vec<bool> {
	let mut order: Vec<usize> = (0..marks.len()).collect();
	order.sort_by_key(|i| (marks[*i].1, std::cmp::Reverse(*i)));
	let mut taken: Vec<(usize, RangeInclusive<f32>)> = marks
		.iter()
		.enumerate()
		.map(|(i, (x, _, _))| (i, x - HALF..=x + HALF))
		.collect();
	let mut fits = vec![false; marks.len()];
	for i in order {
		let (x, _, Some(width)) = marks[i] else {
			continue;
		};
		let span = x + HALF..=x + HALF + 4.0 + width;
		let free = |(j, t): &(usize, RangeInclusive<f32>)| {
			*j == i || t.end() <= span.start() || t.start() > span.end()
		};
		if *span.end() <= right && taken.iter().all(free) {
			taken.push((usize::MAX, span));
			fits[i] = true;
		}
	}
	fits
}

#[cfg(test)]
mod tests {
	use super::{Mark, Version, fitting};

	fn mark(text: &str) -> (Mark, Option<String>) {
		let v = Version::parse(text).unwrap_or_else(|| panic!("{text}"));
		(Mark::of(v), Mark::of(v).label(v))
	}

	#[test]
	fn the_new_number_decides_the_mark() {
		assert!(mark("2.0.0") == (Mark::Major, Some("v2".into())));
		assert!(mark("1.12.0") == (Mark::Minor, Some("1.12".into())));
		assert!(mark("0.1.0") == (Mark::Minor, Some("0.1".into())));
		assert!(mark("1.2.3") == (Mark::Patch, None));
	}

	#[test]
	fn a_first_number_keeps_its_label_before_a_second_one() {
		let (major, minor) = ((Mark::Major, Some(12.0)), (Mark::Minor, Some(20.0)));
		let at = |x: f32, (mark, width): (Mark, Option<f32>)| (x, mark, width);
		let apart = [at(0.0, minor), at(100.0, major), at(200.0, minor)];
		assert_eq!(fitting(&apart, 300.0), [true, true, true]);
		let close = [
			at(0.0, minor),
			at(15.0, major),
			at(60.0, minor),
			at(75.0, (Mark::Patch, None)),
		];
		assert_eq!(fitting(&close, 300.0), [false, true, false, false]);
		assert_eq!(
			fitting(&[at(290.0, major)], 300.0),
			[false],
			"past the plot's end"
		);
	}
}
