//! How many commits a repository has on each local day, over its whole life (progress-screen): every
//! commit reachable from a local branch or a saved remote-tracking branch, each once. Activity's
//! read (activity.rs) looks at 30 days and stops at a bound; this one has none, so what it found is
//! kept by `progress_store` and the next read asks git only for the commits since.

use std::collections::BTreeMap;
use std::path::Path;

use super::activity::parse_commits;
use super::commands::{Cancel, GitError, Verb, run_long};

/// The commits per local day (days since 1970-01-01), the newest commit's time, and the branch tips
/// they were read at, sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
	pub tips: Vec<String>,
	pub days: BTreeMap<i64, u32>,
	pub newest: Option<i64>,
}

/// Reads `repo`'s history. `known` is what an earlier read found; only newer commits are read then,
/// unless one of its commits has left the branches since (a rewritten or deleted branch).
pub fn read_history(
	repo: &Path,
	known: Option<&History>,
	cancel: &Cancel,
) -> Result<History, GitError> {
	let tips = read_tips(repo, cancel)?;
	let known = known.filter(|k| !k.tips.is_empty());
	if let Some(known) = known {
		if known.tips == tips {
			return Ok(known.clone());
		}
		if holds(repo, &known.tips, &["--branches", "--remotes"], cancel)? {
			let mut next = walk(repo, &known.tips, cancel)?;
			for (day, count) in &known.days {
				*next.days.entry(*day).or_default() += count;
			}
			next.newest = next.newest.max(known.newest);
			next.tips = tips;
			return Ok(next);
		}
	}
	Ok(History {
		tips,
		..walk(repo, &[], cancel)?
	})
}

/// The commits every local and saved remote branch points at, sorted, each once.
fn read_tips(repo: &Path, cancel: &Cancel) -> Result<Vec<String>, GitError> {
	let args = ["--format=%(objectname)", "refs/heads", "refs/remotes"];
	let bytes = run_long(repo, Verb::ForEachRef, &args, cancel)?;
	let text = String::from_utf8_lossy(&bytes);
	let mut tips: Vec<String> = text.lines().map(str::to_string).collect();
	tips.sort();
	tips.dedup();
	Ok(tips)
}

/// Whether `now` still reaches every commit that `old` reached. A commit git no longer has at all
/// answers no.
pub(super) fn holds(
	repo: &Path,
	old: &[String],
	now: &[&str],
	cancel: &Cancel,
) -> Result<bool, GitError> {
	let mut args = vec!["--format=%H", "--max-count=1"];
	args.extend(old.iter().map(String::as_str));
	args.push("--not");
	args.extend(now);
	args.push("--");
	match run_long(repo, Verb::Log, &args, cancel) {
		Ok(bytes) => Ok(bytes.is_empty()),
		Err(GitError::Failed { .. }) => Ok(false),
		Err(e) => Err(e),
	}
}

/// Every commit the branches reach and the `known` tips don't.
fn walk(repo: &Path, known: &[String], cancel: &Cancel) -> Result<History, GitError> {
	let mut args = vec![
		"--format=%H %ct %cd",
		"--date=format-local:%Y-%m-%d",
		"--branches",
		"--remotes",
	];
	if !known.is_empty() {
		args.push("--not");
		args.extend(known.iter().map(String::as_str));
	}
	args.push("--");
	let mut out = History::default();
	for commit in parse_commits(&run_long(repo, Verb::Log, &args, cancel)?) {
		*out.days.entry(commit.local_day).or_default() += 1;
		out.newest = out.newest.max(Some(commit.time));
	}
	Ok(out)
}
