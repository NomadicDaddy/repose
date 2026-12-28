//! progress-screen clauses 5, 6, 7, 9 and 10: commits and versions over a repository's whole life,
//! read offline, kept in a file and read on from there, and read afresh when history was rewritten.

mod support;

use std::path::{Path, PathBuf};

use repose_core::git::Cancel;
use repose_core::git::lines::{LineCount, LineHistory};
use repose_core::git::release_notes::read_notes;
use repose_core::git::versions::Version;
use repose_core::progress_store::{Progress, folder, load, prune, save};
use support::TempRepo;

const DAY: i64 = 86_400;
/// Noon UTC on 2026-01-01, so the local day is the same from UTC-11 to UTC+11.
const START: i64 = 1_767_268_800;
const FIRST: i64 = START / DAY;

fn commit_on(repo: &TempRepo, day: i64, message: &str) {
	let date = format!("{} +0000", START + day * DAY);
	repo.git(&["add", "-A"]);
	let set = format!("alias.on=!GIT_COMMITTER_DATE='{date}' git commit -q --allow-empty");
	repo.git(&["-c", &set, "on", "--date", &date, "-m", message]);
}

fn manifest(repo: &TempRepo, version: &str) {
	let text = format!("{{\n\t\"name\": \"x\",\n\t\"version\": \"{version}\"\n}}\n");
	repo.write("package.json", &text);
}

fn read(repo: &Path, known: Option<&Progress>) -> Progress {
	Progress::read(repo, known, &Cancel::new(), |_| ()).unwrap_or_else(|e| panic!("{e}"))
}

fn days(p: &Progress) -> Vec<(i64, u32)> {
	p.history
		.days
		.iter()
		.map(|(d, n)| (d - FIRST, *n))
		.collect()
}

fn releases(p: &Progress) -> Vec<(String, i64)> {
	let named = |r: &repose_core::git::versions::Release| (r.version.to_string(), r.day - FIRST);
	p.releases.iter().map(named).collect()
}

fn named(list: &[(&str, i64)]) -> Vec<(String, i64)> {
	list.iter().map(|(v, d)| (v.to_string(), *d)).collect()
}

#[test]
fn a_repository_with_no_commit_has_no_progress() {
	let repo = TempRepo::new("progress-empty");
	let progress = read(&repo.path, None);
	assert_eq!(progress.lines, Some(LineHistory::default()));
	assert_eq!(progress.history, Default::default());
}

#[test]
fn commits_and_versions_are_found_and_read_on_from_a_kept_file() {
	let repo = TempRepo::new("progress-kept");
	manifest(&repo, "0.1.0");
	commit_on(&repo, 0, "first");
	commit_on(&repo, 0, "second");
	repo.git(&["checkout", "-q", "-b", "side"]);
	manifest(&repo, "0.2.0");
	commit_on(&repo, 2, "on a branch");
	repo.git(&["checkout", "-q", "main"]);
	repo.git(&["tag", "v0.0.9", "HEAD~1"]);
	repo.git(&["tag", "v0.1.0-beta"]);
	let first = read(&repo.path, None);
	assert_eq!(days(&first), [(0, 2), (2, 1)], "a branch's commit counts");
	let expected = named(&[("v0.0.9", 0), ("v0.1.0", 0)]);
	assert_eq!(releases(&first), expected, "0.2.0 isn't on main yet");

	let kept = folder(&repo.path.join("settings").join("config.toml"));
	save(&kept, &repo.path, &first).unwrap_or_else(|e| panic!("{e}"));
	assert_eq!(load(&kept, &repo.path).as_ref(), Some(&first));
	assert_eq!(load(&kept, Path::new("D:/other")), None);
	// A damaged file must not pass anything but a commit's name on to git.
	let mut damaged = first.clone();
	damaged.history.tips = vec!["--output=x".into()];
	save(&kept, &repo.path, &damaged).unwrap_or_else(|e| panic!("{e}"));
	assert_eq!(load(&kept, &repo.path), None);
	save(&kept, &repo.path, &first).unwrap_or_else(|e| panic!("{e}"));

	// A merge on main brings the branch's version on the merge's day, as the main line saw it.
	let date = format!("{} +0000", START + 5 * DAY);
	let set = format!("alias.on=!GIT_COMMITTER_DATE='{date}' git merge -q --no-ff");
	repo.git(&["-c", &set, "on", "-m", "merge", "side"]);
	manifest(&repo, "0.1.0");
	commit_on(&repo, 6, "taken back");
	repo.git(&["tag", "-a", "v0.3.0", "-m", "only a tag"]);
	let next = read(&repo.path, load(&kept, &repo.path).as_ref());
	assert_eq!(next, read(&repo.path, None), "reading on finds the same");
	assert_eq!(days(&next), [(0, 2), (2, 1), (5, 1), (6, 1)]);
	let expected = named(&[("v0.0.9", 0), ("v0.1.0", 0), ("v0.2.0", 5), ("v0.3.0", 6)]);
	assert_eq!(releases(&next), expected);
}

/// The lines at the end, summed up over every day.
fn lines(p: &Progress) -> LineCount {
	let mut sum = LineCount::default();
	for change in p.lines.iter().flat_map(|l| l.days.values()) {
		sum += *change;
	}
	sum
}

/// progress-lines-of-code clauses 2, 3 and 6: the sum is what the newest commit's files hold, also
/// after a merge that made the old main branch a second parent, read on or read afresh.
#[test]
fn lines_add_up_to_the_newest_commit_s_files() {
	let repo = TempRepo::new("progress-lines");
	repo.write("src/a.ts", "1\n2\n3\n");
	repo.write("test/a.ts", "1\n2\n");
	repo.write("README.md", "1\n");
	repo.write("bun.lock", "1\n2\n3\n4\n");
	commit_on(&repo, 0, "first");
	repo.git(&["checkout", "-q", "-b", "side"]);
	repo.write("src/side.ts", "1\n2\n3\n4\n5\n");
	commit_on(&repo, 1, "on the side");
	repo.git(&["checkout", "-q", "main"]);
	repo.write("src/a.ts", "1\n");
	commit_on(&repo, 2, "fewer lines, no last line end");
	let before = read(&repo.path, None);
	let count = |code, tests, documents| LineCount {
		code,
		tests,
		documents,
	};
	assert_eq!(lines(&before), count(1, 2, 1));
	repo.write("src/a.ts", "1\n2");
	commit_on(&repo, 3, "one more");
	let next = read(&repo.path, Some(&before));
	assert_eq!(lines(&next), count(2, 2, 1));
	assert_eq!(next, read(&repo.path, None), "reading on finds the same");
	// The side takes main in and becomes main: the old main is a second parent now.
	repo.git(&["checkout", "-q", "side"]);
	repo.git(&["merge", "-q", "--no-ff", "-m", "take main in", "main"]);
	repo.git(&["branch", "-f", "main", "side"]);
	let merged = read(&repo.path, Some(&next));
	assert_eq!(lines(&merged), count(7, 2, 1));
	assert_eq!(merged, read(&repo.path, None));
}

/// Roger's finding on 5be9ecb (Steward #124772): the old main branch as a second parent.
#[test]
fn versions_are_the_same_read_on_or_afresh_after_a_merge() {
	let repo = TempRepo::new("progress-version-merge");
	manifest(&repo, "1.0.0");
	commit_on(&repo, 0, "first");
	repo.git(&["checkout", "-q", "-b", "side"]);
	repo.write("side.txt", "1\n");
	commit_on(&repo, 1, "on the side");
	repo.git(&["checkout", "-q", "main"]);
	manifest(&repo, "1.1.0");
	commit_on(&repo, 2, "a version on the old main");
	let before = read(&repo.path, None);
	repo.git(&["checkout", "-q", "side"]);
	repo.git(&["merge", "-q", "--no-ff", "--no-commit", "main"]);
	commit_on(&repo, 4, "take main in");
	repo.git(&["branch", "-f", "main", "side"]);
	let merged = read(&repo.path, Some(&before));
	assert_eq!(releases(&merged), named(&[("v1.0.0", 0), ("v1.1.0", 4)]));
	assert_eq!(merged, read(&repo.path, None));
}

#[test]
fn a_rewritten_history_is_read_afresh() {
	let repo = TempRepo::new("progress-rewritten");
	manifest(&repo, "1.0.0");
	commit_on(&repo, 0, "first");
	manifest(&repo, "2.0.0");
	commit_on(&repo, 1, "dropped");
	let before = read(&repo.path, None);
	repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
	manifest(&repo, "1.1.0");
	commit_on(&repo, 3, "instead");
	let after = read(&repo.path, Some(&before));
	assert_eq!(days(&after), [(0, 1), (3, 1)]);
	assert_eq!(releases(&after), named(&[("v1.0.0", 0), ("v1.1.0", 3)]));
	// A kept tip git doesn't have at all is no error either.
	let mut unknown = before;
	unknown.history.tips = vec!["0123456789012345678901234567890123456789".into()];
	unknown.files.tip = unknown.history.tips[0].clone();
	assert_eq!(read(&repo.path, Some(&unknown)), after);
}

#[test]
fn a_file_goes_90_days_after_its_repository_left_the_list() {
	let repo = TempRepo::new("progress-prune");
	let kept = repo.path.join("progress");
	let (listed, gone) = (PathBuf::from("D:/x/listed"), PathBuf::from("D:/x/gone"));
	let p = Progress::default();
	for path in [&listed, &gone] {
		save(&kept, path, &p).unwrap_or_else(|e| panic!("{e}"));
	}
	repo.write("progress/mine.toml", "note = \"not repose's\"\n");
	let prune = |list: &[PathBuf], day| prune(&kept, list, day).unwrap_or_else(|e| panic!("{e}"));
	let both = [listed.clone(), gone.clone()];
	prune(&both[..1], 100);
	prune(&both[..1], 189);
	assert!(load(&kept, &gone).is_some(), "89 days are not enough");
	prune(&both, 189);
	prune(&both[..1], 190);
	prune(&both[..1], 279);
	assert!(load(&kept, &gone).is_some(), "listed again, it starts over");
	prune(&both[..1], 280);
	assert!(load(&kept, &gone).is_none());
	assert!(load(&kept, &listed).is_some(), "a listed one stays");
	assert!(kept.join("mine.toml").exists(), "nothing else is touched");
	std::fs::write(kept.join("broken.toml"), "days = [").unwrap_or_else(|e| panic!("{e}"));
	prune(&both, 281);
}

#[test]
fn a_version_s_notes_come_from_the_changelog_on_main() {
	let repo = TempRepo::new("progress-notes");
	repo.write("docs/CHANGELOG.md", "## 1.0.0\n\n- First\n");
	commit_on(&repo, 0, "first");
	repo.write("docs/CHANGELOG.md", "nothing here now\n");
	let version = Version::parse("1.0.0").unwrap_or_else(|| panic!("a version"));
	let notes = read_notes(&repo.path, version, &Cancel::new());
	assert_eq!(notes.unwrap_or_else(|e| panic!("{e}")), ["First"]);
}

/// A look at real repositories, never part of the gate:
/// `REPOSE_LOOK=D:/x;D:/y cargo test -p repose-core --test progress -- --ignored --nocapture`.
#[test]
#[ignore = "reads the repositories named in REPOSE_LOOK"]
fn look_at_real_repositories() {
	for path in std::env::var("REPOSE_LOOK").unwrap_or_default().split(';') {
		let path = Path::new(path);
		let start = std::time::Instant::now();
		let p = read(path, None);
		let fresh = start.elapsed().as_millis();
		let start = std::time::Instant::now();
		assert_eq!(read(path, Some(&p)), p);
		let again = start.elapsed().as_millis();
		let commits: u32 = p.history.days.values().sum();
		let sum = lines(&p);
		let ends: Vec<String> = [p.releases.first(), p.releases.last()]
			.into_iter()
			.flatten()
			.map(|r| r.version.to_string())
			.collect();
		println!(
			"{}: {commits} commits, {sum:?}, {} versions {ends:?}, {fresh} ms, again {again} ms",
			path.display(),
			p.releases.len()
		);
	}
}
