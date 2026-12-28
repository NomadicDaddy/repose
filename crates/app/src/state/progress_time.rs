//! The Progress screen's one time axis (progress-screen clauses 2, 3 and 8): whole weeks from a
//! Monday, the last of them the running one, and how days and counts are written.

pub(super) const MONTHS: [&str; 12] = [
	"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// How far back the charts reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Span {
	Days30,
	Days90,
	#[default]
	Year,
	All,
}

/// `weeks` whole weeks from the Monday `start`, both as days since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axis {
	pub start: i64,
	pub weeks: usize,
	/// The week that isn't over yet, if it is on the axis.
	pub running: Option<usize>,
}

impl Axis {
	/// The axis for `span` ending in the week of `today`; everything begins at `first`, the oldest
	/// commit's day.
	pub fn new(span: Span, today: i64, first: Option<i64>) -> Self {
		let from = match span {
			Span::Days30 => today - 29,
			Span::Days90 => today - 89,
			Span::Year => today - 364,
			Span::All => first.unwrap_or(today).min(today),
		};
		Self::between(from, today, today)
	}

	/// The whole weeks from the one of `first` to the one of `last`.
	pub fn between(first: i64, last: i64, today: i64) -> Self {
		let start = monday(first);
		let weeks = (monday(last) - start) / 7 + 1;
		let mut axis = Self {
			start,
			weeks: weeks.max(1) as usize,
			running: None,
		};
		axis.running = axis.week(today);
		axis
	}

	/// The week `day` lies in; None before the axis or after it.
	pub fn week(&self, day: i64) -> Option<usize> {
		let week = usize::try_from((day - self.start).div_euclid(7)).ok()?;
		(week < self.weeks).then_some(week)
	}

	/// The Monday of `week`.
	pub fn monday(&self, week: usize) -> i64 {
		self.start + 7 * week as i64
	}

	/// Where the beginning of `day` lies between the axis' ends, from 0 to 1.
	pub fn share(&self, day: i64) -> f32 {
		(day - self.start) as f32 / (7 * self.weeks) as f32
	}

	/// The days the axis names, with their labels: the first of each month, on a longer axis of
	/// each quarter, and beyond three years of each year. January's label has the year.
	pub fn ticks(&self) -> Vec<(i64, String)> {
		let every = match self.weeks {
			..=66 => 1,
			67..=157 => 3,
			_ => 12,
		};
		let end = self.start + 7 * self.weeks as i64;
		(self.start..end)
			.filter_map(|day| match civil(day) {
				(year, 1, 1) if every == 12 => Some((day, year.to_string())),
				(year, 1, 1) => Some((day, format!("Jan {year}"))),
				(_, month, 1) if (month - 1).is_multiple_of(every) => {
					Some((day, MONTHS[month - 1].to_string()))
				}
				_ => None,
			})
			.collect()
	}
}

/// The Monday of the week `day` lies in; 1970-01-01 was a Thursday.
fn monday(day: i64) -> i64 {
	day - (day + 3).rem_euclid(7)
}

/// Days since 1970-01-01 as year, month and day (Howard Hinnant's civil_from_days).
pub(super) fn civil(days: i64) -> (i64, usize, u32) {
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z - era * 146_097;
	let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let month = if mp < 10 { mp + 3 } else { mp - 9 };
	let year = yoe + era * 400 + i64::from(month <= 2);
	(year, month as usize, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

/// "Dec 28, 2026".
pub fn date(day: i64) -> String {
	let (year, month, day) = civil(day);
	format!("{} {day}, {year}", MONTHS[month - 1])
}

/// "17,737".
pub fn thousands(n: u32) -> String {
	let digits = n.to_string();
	let mut out = String::new();
	for (i, c) in digits.chars().enumerate() {
		if i > 0 && (digits.len() - i).is_multiple_of(3) {
			out.push(',');
		}
		out.push(c);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::{Axis, Span, date, thousands};

	/// 2026-12-28, a Monday.
	const TODAY: i64 = 20_815;

	#[test]
	fn an_axis_is_whole_weeks_from_a_monday_to_the_running_one() {
		assert_eq!(date(TODAY), "Dec 28, 2026");
		let month = Axis::new(Span::Days30, TODAY, None);
		assert_eq!((date(month.start), month.weeks), ("Nov 23, 2026".into(), 6));
		assert_eq!(month.week(TODAY), Some(5));
		assert_eq!(month.week(TODAY + 6), Some(5), "the running week's Sunday");
		assert_eq!(month.week(TODAY + 7), None);
		assert_eq!(month.week(month.start - 1), None);
		assert_eq!(month.monday(5), TODAY);
		let year = Axis::new(Span::Year, TODAY, None);
		assert_eq!((date(year.start), year.weeks), ("Dec 29, 2025".into(), 53));
		let all = Axis::new(Span::All, TODAY, Some(TODAY - 1));
		assert_eq!(all.weeks, 2);
		assert_eq!(Axis::new(Span::All, TODAY, None).weeks, 1);
		assert_eq!(all.running, Some(1));
		let part = Axis::between(TODAY - 21, TODAY - 7, TODAY);
		assert_eq!((part.weeks, part.running), (3, None));
	}

	#[test]
	fn months_quarters_or_years_are_named_by_the_axis_length() {
		let axis = Axis::new(Span::Days90, TODAY + 10, None);
		let labels =
			|axis: Axis| -> Vec<String> { axis.ticks().into_iter().map(|(_, l)| l).collect() };
		assert_eq!(labels(axis), ["Nov", "Dec", "Jan 2027"]);
		let since = |days| labels(Axis::new(Span::All, TODAY, Some(TODAY - days)));
		assert_eq!(
			since(540),
			["Jul", "Oct", "Jan 2026", "Apr", "Jul", "Oct", "Jan 2027"]
		);
		assert_eq!(since(1_200), ["2024", "2025", "2026", "2027"]);
		assert_eq!(axis.share(axis.start), 0.0);
	}

	#[test]
	fn thousands_are_set_apart() {
		assert_eq!(
			[0, 999, 1_000, 1_234_567].map(thousands),
			["0", "999", "1,000", "1,234,567"]
		);
	}
}
