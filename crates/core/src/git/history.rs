//! How many commits a repository has on each local day, over its whole life (progress-screen): every
//! commit reachable from a local branch or a saved remote-tracking branch, each once. Activity's
//! read (activity.rs) looks at 30 days and stops at a bound; this one has none, so what it found is
//! kept by `progress_store` and the next read asks git only for the commits since.

use std::collections::BTreeMap;
use std::path::Path;

use super::activity::parse_commits;
use super::commands::{Cancel, GitError, Verb, run_long};

/// More tips than this don't fit a Windows command line twice (32,767 characters).
const MOST_TIPS: usize = 300;

/// The commits per local day (days since 1970-01-01), the newest commit's time, and the branch tips
/// they were read at, sorted. No tips when there were too many: such a history is read afresh.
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
	if tips.is_empty() {
		return Ok(History::default());
	}
	if tips.len() > MOST_TIPS {
		return walk(repo, &["--branches", "--remotes"], &[], cancel);
	}
	// Everything is asked of these tips by name, never of the branches as they are by then: a
	// commit made meanwhile would be counted now and again the next time (Morticia #124311).
	let now: Vec<&str> = tips.iter().map(String::as_str).collect();
	let known = known.filter(|k| !k.tips.is_empty());
	if let Some(known) = known {
		if known.tips == tips {
			return Ok(known.clone());
		}
		if holds(repo, &known.tips, &now, cancel)? {
			let mut next = walk(repo, &now, &known.tips, cancel)?;
			for (day, count) in &known.days {
				*next.days.entry(*day).or_default() += count;
			}
			next.newest = next.newest.max(known.newest);
			next.tips = tips;
			return Ok(next);
		}
	}
	let whole = walk(repo, &now, &[], cancel)?;
	Ok(History { tips, ..whole })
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

/// Every commit that `now` reaches and the `known` tips don't.
fn walk(repo: &Path, now: &[&str], known: &[String], cancel: &Cancel) -> Result<History, GitError> {
	let mut args = vec!["--format=%H %ct %cd", "--date=format-local:%Y-%m-%d"];
	args.extend(now);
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

#[cfg(test)]
mod tests {
	use std::path::Path;

	use super::{Cancel, read_history, walk};

	fn commit(repo: &Path) {
		let identity = ["-c", "user.name=T", "-c", "user.email=t@example.invalid"];
		let mut git = std::process::Command::new("git");
		git.current_dir(repo).args(identity);
		git.args(["commit", "-q", "--allow-empty", "-m", "x"]);
		assert!(git.status().is_ok_and(|s| s.success()));
	}

	/// Morticia #124311: a commit made while a read is under way belongs to the next one. Counted
	/// already, but not among the kept tips, it would be counted twice for good.
	#[test]
	fn a_commit_made_during_a_read_waits_for_the_next() {
		let repo = std::env::temp_dir().join(format!("repose-history-{}", std::process::id()));
		std::fs::create_dir_all(&repo).unwrap_or_else(|e| panic!("{e}"));
		let mut init = std::process::Command::new("git");
		init.current_dir(&repo).args(["init", "-q", "-b", "main"]);
		assert!(init.status().is_ok_and(|s| s.success()));
		commit(&repo);
		let cancel = Cancel::new();
		let first = read_history(&repo, None, &cancel).unwrap_or_else(|e| panic!("{e}"));
		commit(&repo);
		let tips: Vec<&str> = first.tips.iter().map(String::as_str).collect();
		let late = walk(&repo, &tips, &[], &cancel).unwrap_or_else(|e| panic!("{e}"));
		assert_eq!(
			late.days.values().sum::<u32>(),
			1,
			"it asks only for the tips it read"
		);
		let next = read_history(&repo, Some(&first), &cancel).unwrap_or_else(|e| panic!("{e}"));
		assert_eq!(next.days.values().sum::<u32>(), 2);
		let _ = std::fs::remove_dir_all(&repo);
	}
}
