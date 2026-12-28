//! How many lines of code a repository has had on each day (progress-lines-of-code): the lines added
//! less those removed along the first parents of its main branch, which for the newest commit is the
//! number its files have. Tests and documents are counted apart. Read offline.

use std::collections::BTreeMap;
use std::path::Path;

use super::activity::days_from_date;
use super::commands::{Cancel, GitError, Verb, run_long};

/// Folders whose files somebody else wrote or a program made.
const NOT_OWN: [&str; 3] = ["dist", "node_modules", "vendor"];
const TEST_FOLDERS: [&str; 6] = ["__tests__", "e2e", "spec", "specs", "test", "tests"];

/// Lines by what they are for; the difference on a day, or the sum up to one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineCount {
	pub code: i64,
	pub tests: i64,
	pub documents: i64,
}

impl std::ops::AddAssign for LineCount {
	fn add_assign(&mut self, other: Self) {
		self.code += other.code;
		self.tests += other.tests;
		self.documents += other.documents;
	}
}

/// What each local day (days since 1970-01-01) added or removed, and the commit it was read at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineHistory {
	pub tip: String,
	pub days: BTreeMap<i64, LineCount>,
}

/// The lines of the main branch up to `tip`. With `known` only the commits since are read, if they
/// follow it directly.
pub fn read_lines(
	repo: &Path,
	tip: &str,
	known: Option<&LineHistory>,
	cancel: &Cancel,
) -> Result<LineHistory, GitError> {
	if let Some(known) = known {
		if known.tip == tip {
			return Ok(known.clone());
		}
		let range = format!("{}..{tip}", known.tip);
		match walk(repo, &range, cancel) {
			// The first parents must lead back to the known commit itself. After a merge that made
			// the old main branch a second parent they pass it by, and the sum would be wrong.
			Ok(Walked { days, from }) if from.as_deref() == Some(&known.tip) => {
				let mut all = known.days.clone();
				for (day, change) in days {
					*all.entry(day).or_default() += change;
				}
				return Ok(LineHistory {
					tip: tip.to_string(),
					days: all,
				});
			}
			// A commit git no longer has fails.
			Ok(_) | Err(GitError::Failed { .. }) => {}
			Err(e) => return Err(e),
		}
	}
	let Walked { days, .. } = walk(repo, tip, cancel)?;
	Ok(LineHistory {
		tip: tip.to_string(),
		days,
	})
}

struct Walked {
	days: BTreeMap<i64, LineCount>,
	/// The first parent of the oldest commit walked.
	from: Option<String>,
}

fn walk(repo: &Path, range: &str, cancel: &Cancel) -> Result<Walked, GitError> {
	let args = [
		"--first-parent",
		"--diff-merges=first-parent",
		"--root",
		"--numstat",
		"--no-renames",
		"--no-ext-diff",
		"--no-textconv",
		"--date=format-local:%Y-%m-%d",
		"--format=%x01%cd %P",
		range,
		"--",
	];
	Ok(parse(&run_long(repo, Verb::Log, &args, cancel)?))
}

fn parse(bytes: &[u8]) -> Walked {
	let text = String::from_utf8_lossy(bytes);
	let mut days: BTreeMap<i64, LineCount> = BTreeMap::new();
	let (mut day, mut from) = (None, None);
	for line in text.lines() {
		if let Some(commit) = line.strip_prefix('\u{1}') {
			let mut words = commit.split(' ');
			day = words.next().and_then(days_from_date);
			from = words.next().filter(|p| !p.is_empty()).map(str::to_string);
			continue;
		}
		let mut parts = line.splitn(3, '\t');
		// A binary file has "-" for both numbers.
		let mut number = || parts.next()?.parse::<i64>().ok();
		let (Some(added), Some(removed)) = (number(), number()) else {
			continue;
		};
		let (Some(day), Some(path)) = (day, parts.next()) else {
			continue;
		};
		if let Some(change) = count_of(path.trim_matches('"'), added - removed) {
			*days.entry(day).or_default() += change;
		}
	}
	days.retain(|_, change| *change != LineCount::default());
	Walked { days, from }
}

/// `lines` counted for what `path` is; None for a file that nobody here wrote.
fn count_of(path: &str, lines: i64) -> Option<LineCount> {
	let path = path.to_ascii_lowercase();
	let (folders, name) = path.rsplit_once('/').unwrap_or(("", &path));
	let mut folders = folders.split('/');
	let is_lock = name.ends_with(".lock") || matches!(name, "package-lock.json" | "pnpm-lock.yaml");
	if is_lock || name.contains(".min.") || folders.clone().any(|f| NOT_OWN.contains(&f)) {
		return None;
	}
	let mut count = LineCount::default();
	let stem = name.split('.').next().unwrap_or_default();
	let extension = name.rsplit('.').next().unwrap_or_default();
	let is_document = matches!(extension, "adoc" | "md" | "mdx" | "rst" | "txt");
	if is_document || matches!(folders.clone().next(), Some("doc" | "docs")) {
		count.documents = lines;
	} else if folders.any(|f| TEST_FOLDERS.contains(&f) || f.ends_with(".tests"))
		|| [".test.", ".spec."].iter().any(|part| name.contains(part))
		|| stem.starts_with("test_")
		|| stem.starts_with("test-")
		|| stem.ends_with("_test")
		|| stem.ends_with("_tests")
	{
		count.tests = lines;
	} else {
		count.code = lines;
	}
	Some(count)
}

#[cfg(test)]
mod tests {
	use super::{LineCount, count_of};

	#[test]
	fn a_path_says_what_its_lines_are() {
		let kind = |path: &str| {
			count_of(path, 1).map(|c| match c {
				LineCount { code: 1, .. } => "code",
				LineCount { tests: 1, .. } => "tests",
				_ => "documents",
			})
		};
		for path in [
			"src/app.ts",
			"Cargo.toml",
			"src/latest.rs",
			"src/contest/a.ts",
		] {
			assert_eq!(kind(path), Some("code"), "{path}");
		}
		for path in [
			"test/a.ts",
			"src/a.test.ts",
			"crates/x/tests/a.rs",
			"src/ui_tests.rs",
			"scripts/test-login.ts",
		] {
			assert_eq!(kind(path), Some("tests"), "{path}");
		}
		for path in ["README.md", "docs/reference/api.json", "test/notes.txt"] {
			assert_eq!(kind(path), Some("documents"), "{path}");
		}
		for path in [
			"bun.lock",
			"web/package-lock.json",
			"a/node_modules/b.js",
			"x/jquery.min.js",
		] {
			assert_eq!(kind(path), None, "{path}");
		}
	}
}
