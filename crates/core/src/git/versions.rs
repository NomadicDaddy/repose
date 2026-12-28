//! The versions a repository has had and the local day of each (progress-screen clause 6): where a
//! new X.Y.Z first stands in a version file of the main branch's root, and the tags `vX.Y.Z` that
//! never stood in one. Read offline; pre-releases such as 1.0.0-beta are left out.

use std::path::Path;

use super::activity::days_from_date;
use super::commands::{Cancel, GitError, Verb, run_long};
use super::version_files::parse_patches;

/// The files in a repository's root that name its version; every `*.csproj` there counts too.
const FILES: [&str; 4] = [
	"Cargo.toml",
	"Directory.Build.props",
	"VERSION",
	"package.json",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
	pub major: u32,
	pub minor: u32,
	pub patch: u32,
}

impl Version {
	/// `1.2.3` or `v1.2.3`, and nothing behind it.
	pub fn parse(text: &str) -> Option<Self> {
		let text = text.trim();
		let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
		let mut next = || {
			let part = parts.next()?;
			let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
			digits.then(|| part.parse().ok()).flatten()
		};
		let version = Self {
			major: next()?,
			minor: next()?,
			patch: next()?,
		};
		parts.next().is_none().then_some(version)
	}
}

impl std::fmt::Display for Version {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "v{}.{}.{}", self.major, self.minor, self.patch)
	}
}

/// A version and the local day it appeared on, as days since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
	pub version: Version,
	pub day: i64,
}

/// The versions in the main branch's files, in the order they appeared, and the commit they were
/// read at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileVersions {
	pub tip: String,
	pub releases: Vec<Release>,
}

/// The branch whose line of history counts: `main`, else `master`, else whatever HEAD names, with
/// its commit. None for a repository with no commit yet.
pub fn main_branch(repo: &Path, cancel: &Cancel) -> Result<Option<(String, String)>, GitError> {
	let args = [
		"--format=%(refname) %(objectname)",
		"refs/heads/main",
		"refs/heads/master",
	];
	let bytes = run_long(repo, Verb::ForEachRef, &args, cancel)?;
	let text = String::from_utf8_lossy(&bytes);
	// Sorted by name, so main comes before master.
	if let Some((name, tip)) = text.lines().next().and_then(|l| l.split_once(' ')) {
		return Ok(Some((name.to_string(), tip.to_string())));
	}
	match run_long(
		repo,
		Verb::RevParse,
		&["--verify", "--quiet", "HEAD"],
		cancel,
	) {
		Ok(bytes) => {
			let tip = String::from_utf8_lossy(&bytes).trim().to_string();
			Ok(Some(("HEAD".to_string(), tip)))
		}
		Err(GitError::Failed { .. }) => Ok(None),
		Err(e) => Err(e),
	}
}

/// The versions the main branch's files have named up to `tip`. With `known` only the commits since
/// are read, unless the first parents no longer lead back to its commit.
pub fn read_file_versions(
	repo: &Path,
	tip: &str,
	known: Option<&FileVersions>,
	cancel: &Cancel,
) -> Result<FileVersions, GitError> {
	let known = match known {
		Some(k) if k.tip == tip => return Ok(k.clone()),
		Some(k) if leads_back(repo, tip, &k.tip, cancel)? => Some(k),
		_ => None,
	};
	let range = known.map_or_else(|| tip.to_string(), |k| format!("{}..{tip}", k.tip));
	let projects = project_files(repo, tip, cancel)?;
	let mut args = vec![
		"--first-parent",
		"--diff-merges=first-parent",
		"--root",
		"--reverse",
		"--patch",
		// Enough lines around a change to see which table of a Cargo.toml it stands in.
		"--unified=30",
		"--no-renames",
		"--no-ext-diff",
		"--no-textconv",
		"--no-color",
		"--date=format-local:%Y-%m-%d",
		"--format=%x01%cd",
		&range,
		"--",
	];
	args.extend(FILES);
	args.extend(projects.iter().map(String::as_str));
	let bytes = run_long(repo, Verb::Log, &args, cancel)?;
	let mut releases = known.map(|k| k.releases.clone()).unwrap_or_default();
	for release in parse_patches(&bytes) {
		add(&mut releases, release);
	}
	Ok(FileVersions {
		tip: tip.to_string(),
		releases,
	})
}

/// Whether the first parents of `tip` lead back to `old` itself. After a merge that made the old main
/// branch a second parent they don't, and its versions stand on other days.
fn leads_back(repo: &Path, tip: &str, old: &str, cancel: &Cancel) -> Result<bool, GitError> {
	let range = format!("{old}..{tip}");
	let args = ["--first-parent", "--format=%P", &range, "--"];
	match run_long(repo, Verb::Log, &args, cancel) {
		Ok(bytes) => {
			let text = String::from_utf8_lossy(&bytes);
			let oldest = text.lines().next_back().unwrap_or_default();
			Ok(oldest.split(' ').next() == Some(old))
		}
		// A commit git no longer has fails.
		Err(GitError::Failed { .. }) => Ok(false),
		Err(e) => Err(e),
	}
}

/// Every version, oldest first: those of the files, and the tags that name another one.
pub fn with_tags(
	repo: &Path,
	files: &[Release],
	cancel: &Cancel,
) -> Result<Vec<Release>, GitError> {
	let day = "committerdate:format-local:%Y-%m-%d";
	// The second date is an annotated tag's own commit's; the first is empty for one.
	let format = format!("--format=%(refname)%09%({day})%09%(*{day})");
	let bytes = run_long(repo, Verb::ForEachRef, &[&format, "refs/tags"], cancel)?;
	let mut all = files.to_vec();
	for line in String::from_utf8_lossy(&bytes).lines() {
		let mut parts = line.split('\t');
		let name = parts.next().and_then(|n| n.strip_prefix("refs/tags/"));
		let date = parts.find(|d| !d.is_empty()).and_then(days_from_date);
		if let (Some(version), Some(day)) = (name.and_then(Version::parse), date) {
			add(&mut all, Release { version, day });
		}
	}
	all.sort_by_key(|r| (r.day, r.version));
	Ok(all)
}

/// A version counts once, from the day it was first seen, also when it was taken back later.
fn add(releases: &mut Vec<Release>, release: Release) {
	if releases.iter().all(|r| r.version != release.version) {
		releases.push(release);
	}
}

/// The names of the root's `*.csproj` files, since reads take paths literally.
fn project_files(repo: &Path, tip: &str, cancel: &Cancel) -> Result<Vec<String>, GitError> {
	let bytes = run_long(repo, Verb::LsTree, &["--name-only", tip], cancel)?;
	let text = String::from_utf8_lossy(&bytes);
	let names = text.lines().filter(|n| n.ends_with(".csproj"));
	Ok(names.map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
	use super::Version;

	fn version(text: &str) -> Version {
		Version::parse(text).unwrap_or_else(|| panic!("no version in {text}"))
	}

	#[test]
	fn only_three_whole_numbers_are_a_version() {
		assert_eq!(version("v1.20.3").to_string(), "v1.20.3");
		assert_eq!(version("0.1.0").to_string(), "v0.1.0");
		for other in [
			"1.2",
			"1.2.3.4",
			"1.2.3-beta",
			"1..3",
			"+1.2.3",
			"",
			"latest",
		] {
			assert_eq!(Version::parse(other), None, "{other}");
		}
	}
}
