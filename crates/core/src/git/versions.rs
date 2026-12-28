//! The versions a repository has had and the local day of each (progress-screen clause 6): where a
//! new X.Y.Z first stands in a version file of the main branch's root, and the tags `vX.Y.Z` that
//! never stood in one. Read offline; pre-releases such as 1.0.0-beta are left out.

use std::path::Path;

use super::activity::days_from_date;
use super::commands::{Cancel, GitError, Verb, run_long};
use super::history::holds;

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
/// are read, unless its commit has left the branch.
pub fn read_file_versions(
	repo: &Path,
	tip: &str,
	known: Option<&FileVersions>,
	cancel: &Cancel,
) -> Result<FileVersions, GitError> {
	let known = match known {
		Some(k) if k.tip == tip => return Ok(k.clone()),
		Some(k) if holds(repo, std::slice::from_ref(&k.tip), &[tip], cancel)? => Some(k),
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

/// The versions added by a `git log --patch` of version files, in its order.
fn parse_patches(bytes: &[u8]) -> Vec<Release> {
	let text = String::from_utf8_lossy(bytes);
	let mut out = Vec::new();
	let mut day = None;
	let mut file = "";
	let mut table = None;
	for line in text.lines() {
		if let Some(date) = line.strip_prefix('\u{1}') {
			day = days_from_date(date);
		} else if line.starts_with("+++ ") {
			file = line.rsplit(['/', ' ']).next().unwrap_or_default().trim();
		} else if line.starts_with("@@") {
			table = None;
		} else if let Some(body) = line.strip_prefix(['+', ' ']) {
			let body = body.trim_end();
			if body.starts_with('[') {
				table = Some(body.trim_matches(['[', ']']).to_string());
			}
			let found = line
				.starts_with('+')
				.then(|| version_in(file, table.as_deref(), body));
			if let (Some(day), Some(Some(version))) = (day, found) {
				out.push(Release { version, day });
			}
		}
	}
	out
}

/// The version that `line` of `file` gives the repository itself, not one of its dependencies.
fn version_in(file: &str, table: Option<&str>, line: &str) -> Option<Version> {
	match file {
		"VERSION" => Version::parse(line),
		"package.json" => {
			// Only the outermost level: one tab, or up to four spaces.
			let indent = line.len() - line.trim_start().len();
			let outermost =
				line.starts_with('\t') && indent == 1 || !line.starts_with('\t') && indent <= 4;
			let value = line.trim_start().strip_prefix("\"version\"")?;
			outermost
				.then(|| quoted(value.trim_start().strip_prefix(':')?))
				.flatten()
		}
		"Cargo.toml" => {
			let own = matches!(table, None | Some("package" | "workspace.package"));
			let value = line
				.strip_prefix("version")?
				.trim_start()
				.strip_prefix('=')?;
			own.then(|| quoted(value)).flatten()
		}
		_ => {
			let value = line.trim_start().strip_prefix("<Version>")?;
			Version::parse(value.split_once("</Version>")?.0)
		}
	}
}

fn quoted(value: &str) -> Option<Version> {
	let inner = value.trim_start().strip_prefix('"')?;
	Version::parse(inner.split_once('"')?.0)
}

#[cfg(test)]
mod tests {
	use super::{Release, Version, parse_patches};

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

	#[test]
	fn a_dependency_never_counts_as_the_repository_s_own_version() {
		let patch = "\u{1}2026-01-02\n\n+++ b/package.json\n@@ -1 +1 @@\n \t\"name\": \"x\",\n+\t\"version\": \"1.0.0\",\n+\t\t\"version\": \"9.0.0\",\n\
			+++ b/Cargo.toml\n@@ -1 +1 @@\n [package]\n+version = \"1.1.0\"\n [dependencies.serde]\n+version = \"8.0.0\"\n+serde = { version = \"7.0.0\" }\n\
			\u{1}2026-01-03\n+++ b/App.csproj\n@@ -1 +1 @@\n-    <Version>1.1.0</Version>\n+    <Version>1.2.0</Version>\n+++ b/VERSION\n@@ -1 +1 @@\n+1.2.1\r\n";
		let day = 20_455;
		let expected = [
			("1.0.0", day),
			("1.1.0", day),
			("1.2.0", day + 1),
			("1.2.1", day + 1),
		];
		let expected: Vec<Release> = expected
			.iter()
			.map(|(v, day)| Release {
				version: version(v),
				day: *day,
			})
			.collect();
		assert_eq!(parse_patches(patch.as_bytes()), expected);
	}
}
