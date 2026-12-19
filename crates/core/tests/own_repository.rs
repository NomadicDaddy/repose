//! remediation-20261217-git-can-act-on-another-repository, clauses 1, 3 and 4: a row's folder
//! inside another repository, with its `.git` gone or without a HEAD, fails every read and write,
//! and the repository around it is left as it was. The cases were each run failing with the
//! guard taken out of commands.rs before it went in.
#![allow(clippy::expect_used)]

mod support;

use std::path::{Path, PathBuf};

use repose_core::git::write::{commit, discard, stage, stage_all, unstage};
use repose_core::git::{GitError, Verb, read_status, run};
use support::TempRepo;

/// An outer repository with a change of its own, holding `inner`: an untracked `b.txt` and a
/// tracked, changed `c.txt`, so a stage, discard or commit that reached the outer repository
/// would change it.
fn outer_with_inner(label: &str) -> (TempRepo, PathBuf) {
	let outer = TempRepo::new(label);
	outer.write("a.txt", "a\n");
	outer.write("inner/c.txt", "c\n");
	outer.commit_all("one");
	outer.write("a.txt", "changed\n");
	outer.write("inner/c.txt", "changed\n");
	outer.write("inner/b.txt", "b\n");
	let inner = outer.path.join("inner");
	(outer, inner)
}

/// A `.git` folder with objects and refs but no HEAD, as a removal that stopped halfway leaves.
fn headless_git(inner: &Path) {
	std::fs::create_dir_all(inner.join(".git/objects")).expect("objects");
	std::fs::create_dir_all(inner.join(".git/refs")).expect("refs");
}

/// Everything about the outer repository a stray read or write could change.
fn state(outer: &TempRepo) -> String {
	let reads: [&[&str]; 4] = [
		&["rev-parse", "HEAD"],
		&["ls-files", "-s"],
		&["for-each-ref"],
		&["status", "--porcelain", "--untracked-files=all"],
	];
	let mut out: Vec<String> = reads.iter().map(|a| outer.git(a)).collect();
	for file in ["a.txt", "inner/b.txt", "inner/c.txt"] {
		out.push(std::fs::read_to_string(outer.path.join(file)).unwrap_or_default());
	}
	out.join("\n--\n")
}

/// The three arguments repose gives a push: a lease on the branch, the remote and the refspec.
const PUSH: [&str; 3] = [
	"--force-with-lease=refs/heads/main:0000000000000000000000000000000000000000",
	"origin",
	"1111111111111111111111111111111111111111:refs/heads/main",
];

/// Every read and write repose offers, run on `dir`; each one's outcome by name.
fn everything(dir: &Path) -> Vec<(&'static str, Result<(), GitError>)> {
	let paths = |p: &str| vec![p.to_string()];
	vec![
		("status", read_status(dir).map(|_| ())),
		("stage", stage(dir, &paths("b.txt"))),
		("stage all", stage_all(dir)),
		("unstage", unstage(dir, &paths("c.txt"))),
		("discard", discard(dir, &paths("c.txt"), &paths("b.txt"))),
		("commit", commit(dir, "stray")),
		("fetch", run(dir, Verb::Fetch, &[]).map(|_| ())),
		("pull", run(dir, Verb::Pull, &[]).map(|_| ())),
		("push", run(dir, Verb::Push, &PUSH).map(|_| ())),
	]
}

fn assert_all_fail_and_outer_unchanged(outer: &TempRepo, dir: &Path) {
	let before = state(outer);
	for (name, outcome) in everything(dir) {
		assert!(
			outcome.is_err(),
			"{name} must fail, not act on the outer repository"
		);
	}
	assert_eq!(state(outer), before, "the outer repository is unchanged");
}

#[test]
fn a_folder_whose_git_is_gone_starts_no_git_and_says_so() {
	let (outer, inner) = outer_with_inner("own-gone");
	let error = read_status(&inner).expect_err("no repository here");
	assert!(matches!(error, GitError::NotARepository), "{error:?}");
	assert_eq!(
		error.to_string(),
		"This folder is no longer a git repository. Refresh to remove it from the list."
	);
	for (name, outcome) in everything(&inner) {
		assert!(
			matches!(outcome, Err(GitError::NotARepository)),
			"{name}: {outcome:?}"
		);
	}
	assert_all_fail_and_outer_unchanged(&outer, &inner);
}

#[test]
fn a_git_folder_without_head_fails_every_verb() {
	let (outer, inner) = outer_with_inner("own-headless");
	headless_git(&inner);
	assert_all_fail_and_outer_unchanged(&outer, &inner);
}

#[test]
fn the_guard_holds_through_a_junction() {
	let (outer, inner) = outer_with_inner("own-junction");
	headless_git(&inner);
	let via = outer.path.with_extension("via");
	let made = std::process::Command::new("cmd")
		.args(["/C", "mklink", "/J"])
		.arg(&via)
		.arg(&inner)
		.output()
		.expect("cmd runs");
	assert!(made.status.success(), "junction: {made:?}");
	assert_all_fail_and_outer_unchanged(&outer, &via);
	std::fs::remove_dir(&via).expect("the junction is removed, not its target");
}

#[test]
fn the_guard_holds_in_another_letter_case() {
	let (outer, inner) = outer_with_inner("own-case");
	headless_git(&inner);
	let shouted = PathBuf::from(inner.to_string_lossy().to_uppercase());
	assert!(shouted.is_dir(), "the file system ignores case");
	assert_all_fail_and_outer_unchanged(&outer, &shouted);
}

#[test]
fn the_guard_holds_under_a_non_ascii_name() {
	let outer = TempRepo::new("own-ünïcode-é");
	outer.write("a.txt", "a\n");
	outer.write("inner/c.txt", "c\n");
	outer.commit_all("one");
	outer.write("inner/b.txt", "b\n");
	let inner = outer.path.join("inner");
	headless_git(&inner);
	assert_all_fail_and_outer_unchanged(&outer, &inner);
}

#[test]
fn a_semicolon_above_the_repository_starts_no_git() {
	let parent =
		std::env::temp_dir().join(format!("repose-test-semi;colon-{}", std::process::id()));
	let repo = parent.join("repo");
	std::fs::create_dir_all(&repo).expect("dir");
	support::git_in(&repo, &["init", "-q", "-b", "main"]);
	let error = read_status(&repo).expect_err("git cannot be kept below a semicolon");
	assert!(matches!(error, GitError::SemicolonAbove), "{error:?}");
	assert_eq!(
		error.to_string(),
		"repose can't safely run git here, because a folder above this one has a semicolon in its name."
	);
	assert!(
		matches!(stage_all(&repo), Err(GitError::SemicolonAbove)),
		"writes are refused too"
	);
	let _ = std::fs::remove_dir_all(&parent);
}
