//! What the Progress screen has read of each repository, kept between runs (progress-screen
//! clause 9): one small file per repository in `progress/` beside config.toml, with branch tips,
//! commits and lines per day and versions, and never a commit's text or author. A file that can't be read
//! counts as none, so its repository is read afresh.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git::commands::{Cancel, GitError};
use crate::git::history::{History, read_history};
use crate::git::lines::{LineCount, LineHistory, read_lines};
use crate::git::versions::{FileVersions, Release, Version};
use crate::git::versions::{main_branch, read_file_versions, with_tags};

/// Raised whenever what a file means changes; files of another number are read afresh.
const FORMAT: u32 = 1;
/// A repository that has left the list keeps its file this many days.
const KEEP_DAYS: i64 = 90;

/// One repository's commits, versions and lines of code over its whole life.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
	pub history: History,
	pub files: FileVersions,
	/// Every version, those only a tag names included, oldest first.
	pub releases: Vec<Release>,
	/// None until the lines are read, which takes longest, and when that failed.
	pub lines: Option<LineHistory>,
}

impl Progress {
	/// Reads `repo`, taking from `known` whatever still holds. `early` gets everything but the lines as
	/// soon as it is there.
	pub fn read(
		repo: &Path,
		known: Option<&Self>,
		cancel: &Cancel,
		early: impl FnOnce(&Self),
	) -> Result<Self, GitError> {
		let history = read_history(repo, known.map(|k| &k.history), cancel)?;
		let main = main_branch(repo, cancel)?.map(|(_, tip)| tip);
		let files = match &main {
			Some(tip) => {
				let known = known.map(|k| &k.files).filter(|f| !f.tip.is_empty());
				read_file_versions(repo, tip, known, cancel)?
			}
			None => FileVersions::default(),
		};
		let mut progress = Self {
			releases: with_tags(repo, &files.releases, cancel)?,
			history,
			files,
			lines: None,
		};
		early(&progress);
		let known = known.and_then(|k| k.lines.as_ref());
		let lines = main.map(|tip| read_lines(repo, &tip, known, cancel));
		progress.lines = match lines.transpose() {
			Ok(lines) => Some(lines.unwrap_or_default()),
			Err(e @ GitError::Cancelled { .. }) => return Err(e),
			// The commits and versions are worth showing without them.
			Err(_) => None,
		};
		Ok(progress)
	}
}

#[derive(Serialize, Deserialize)]
struct Stored {
	format: u32,
	path: PathBuf,
	/// The day the repository was first missing from the list; absent while it is listed.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	gone_since: Option<i64>,
	tips: Vec<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	newest: Option<i64>,
	main_tip: String,
	/// `[day, commits]`, days since 1970-01-01.
	days: Vec<(i64, u32)>,
	/// `["v1.2.3", day]`, from the version files alone.
	versions: Vec<(String, i64)>,
	/// The same, tags included.
	releases: Vec<(String, i64)>,
	/// Where the lines were read at, and `[day, code, tests, documents]`, each the day's change.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	lines_tip: Option<String>,
	lines: Vec<(i64, i64, i64, i64)>,
}

/// The folder the files are in, for a config.toml at `config`.
pub fn folder(config: &Path) -> PathBuf {
	config.with_file_name("progress")
}

/// What was kept of `repo`, if anything readable was.
pub fn load(folder: &Path, repo: &Path) -> Option<Progress> {
	let stored = parse(&file_of(folder, repo)).filter(|s| s.path == repo)?;
	// They go to git as arguments, so nothing but a commit's name may pass.
	let is_name =
		|t: &String| matches!(t.len(), 40 | 64) && t.bytes().all(|b| b.is_ascii_hexdigit());
	let single = [Some(&stored.main_tip), stored.lines_tip.as_ref()];
	let single = single.into_iter().flatten().filter(|t| !t.is_empty());
	if !stored.tips.iter().chain(single).all(is_name) {
		return None;
	}
	Some(Progress {
		history: History {
			tips: stored.tips,
			days: stored.days.into_iter().collect::<BTreeMap<_, _>>(),
			newest: stored.newest,
		},
		files: FileVersions {
			tip: stored.main_tip,
			releases: releases_of(&stored.versions)?,
		},
		releases: releases_of(&stored.releases)?,
		lines: stored.lines_tip.map(|tip| LineHistory {
			tip,
			days: stored
				.lines
				.iter()
				.map(|&(day, code, tests, documents)| {
					let count = LineCount {
						code,
						tests,
						documents,
					};
					(day, count)
				})
				.collect(),
		}),
	})
}

/// Keeps `progress` for `repo`. The file is replaced in one rename.
pub fn save(folder: &Path, repo: &Path, progress: &Progress) -> std::io::Result<()> {
	let names = |releases: &[Release]| {
		let pair = |r: &Release| (r.version.to_string(), r.day);
		releases.iter().map(pair).collect()
	};
	write(
		&file_of(folder, repo),
		&Stored {
			format: FORMAT,
			path: repo.to_path_buf(),
			gone_since: None,
			tips: progress.history.tips.clone(),
			newest: progress.history.newest,
			main_tip: progress.files.tip.clone(),
			days: progress
				.history
				.days
				.iter()
				.map(|(d, n)| (*d, *n))
				.collect(),
			versions: names(&progress.files.releases),
			releases: names(&progress.releases),
			lines_tip: progress.lines.as_ref().map(|l| l.tip.clone()),
			lines: progress
				.lines
				.iter()
				.flat_map(|l| &l.days)
				.map(|(day, c)| (*day, c.code, c.tests, c.documents))
				.collect(),
		},
	)
}

/// Removes the file of each repository that has been missing from `listed` for 90 days, counted
/// from the first time this saw it missing. One that is listed again starts over.
pub fn prune(folder: &Path, listed: &[PathBuf], today: i64) -> std::io::Result<()> {
	let entries = match fs::read_dir(folder) {
		Ok(entries) => entries,
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
		Err(e) => return Err(e),
	};
	for entry in entries {
		let file = entry?.path();
		// Only what this module wrote: nothing else in the folder is touched.
		let Some(mut stored) = parse(&file).filter(|s| file_of(folder, &s.path) == file) else {
			continue;
		};
		let gone_since = match stored.gone_since {
			_ if listed.contains(&stored.path) => None,
			Some(day) if today - day >= KEEP_DAYS => {
				fs::remove_file(&file)?;
				continue;
			}
			Some(day) => Some(day),
			None => Some(today),
		};
		if gone_since != stored.gone_since {
			stored.gone_since = gone_since;
			write(&file, &stored)?;
		}
	}
	Ok(())
}

fn parse(file: &Path) -> Option<Stored> {
	let stored: Stored = toml::from_str(&fs::read_to_string(file).ok()?).ok()?;
	(stored.format == FORMAT).then_some(stored)
}

fn write(file: &Path, stored: &Stored) -> std::io::Result<()> {
	if let Some(dir) = file.parent() {
		fs::create_dir_all(dir)?;
	}
	let text = toml::to_string(stored).map_err(std::io::Error::other)?;
	let next = file.with_extension("tmp");
	fs::write(&next, text)?;
	fs::rename(&next, file)
}

fn releases_of(stored: &[(String, i64)]) -> Option<Vec<Release>> {
	let release = |(name, day): &(String, i64)| {
		let version = Version::parse(name)?;
		Some(Release { version, day: *day })
	};
	stored.iter().map(release).collect()
}

/// The folder's name for a reader, and a hash of the whole path (64-bit FNV-1a, the same on every
/// run) so that two folders of one name don't share a file.
fn file_of(folder: &Path, repo: &Path) -> PathBuf {
	let hash = repo
		.as_os_str()
		.as_encoded_bytes()
		.iter()
		.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
			(h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
		});
	let name = repo.file_name().unwrap_or_default().to_string_lossy();
	let safe = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
	let name: String = name.chars().take(40).map(safe).collect();
	folder.join(format!("{name}-{hash:016x}.toml"))
}
