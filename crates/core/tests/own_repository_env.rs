//! stage-and-commit clause 19, the environment cases: no setting that
//! points git at a repository reaches git from repose's own environment, the user's own
//! GIT_CEILING_DIRECTORIES still applies, and the repositories that worked before still do.
#![allow(clippy::expect_used)]

mod support;

use std::ffi::OsStr;
use std::path::Path;

use repose_core::git::commands;
use repose_core::git::own::{REPOSITORY_VARS, ceiling};
use repose_core::git::write::commit;
use repose_core::git::{Verb, read_status};
use support::TempRepo;

/// Written out here, not read from own.rs, so a name dropped there fails this test: the names
/// `git rev-parse --local-env-vars` lists, less the two that carry the user's own settings.
const POINTS_AT_A_REPOSITORY: [&str; 13] = [
	"GIT_ALTERNATE_OBJECT_DIRECTORIES",
	"GIT_CONFIG",
	"GIT_OBJECT_DIRECTORY",
	"GIT_DIR",
	"GIT_WORK_TREE",
	"GIT_IMPLICIT_WORK_TREE",
	"GIT_GRAFT_FILE",
	"GIT_INDEX_FILE",
	"GIT_NO_REPLACE_OBJECTS",
	"GIT_REPLACE_REF_BASE",
	"GIT_PREFIX",
	"GIT_SHALLOW_FILE",
	"GIT_COMMON_DIR",
];

#[test]
fn installed_git_lists_no_other_repository_setting() {
	let out = std::process::Command::new("git")
		.args(["rev-parse", "--local-env-vars"])
		.output()
		.expect("git runs");
	let listed = String::from_utf8_lossy(&out.stdout);
	for name in listed.lines().map(str::trim).filter(|n| !n.is_empty()) {
		let kept = matches!(name, "GIT_CONFIG_PARAMETERS" | "GIT_CONFIG_COUNT");
		assert!(
			kept || POINTS_AT_A_REPOSITORY.contains(&name),
			"{name} is new"
		);
	}
	assert_eq!(REPOSITORY_VARS, POINTS_AT_A_REPOSITORY);
}

#[test]
fn every_verb_removes_each_repository_setting_and_sets_a_ceiling() {
	let repo = TempRepo::new("own-env");
	for verb in Verb::ALL {
		let cmd = commands::command(&repo.path, verb, &[]);
		let envs: Vec<(&OsStr, Option<&OsStr>)> = cmd.get_envs().collect();
		for name in POINTS_AT_A_REPOSITORY {
			assert!(
				envs.contains(&(OsStr::new(name), None)),
				"{verb:?} removes {name}"
			);
		}
		for name in ["GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT"] {
			assert!(
				!envs.iter().any(|(k, _)| *k == OsStr::new(name)),
				"{verb:?} keeps the user's {name}"
			);
		}
		let above = repo.path.parent().expect("parent").as_os_str();
		let set = envs
			.iter()
			.find(|(k, _)| *k == OsStr::new("GIT_CEILING_DIRECTORIES"))
			.and_then(|(_, v)| *v)
			.expect("a ceiling is set");
		assert!(
			set.to_string_lossy().starts_with(&*above.to_string_lossy()),
			"{verb:?}: {set:?}"
		);
	}
}

#[test]
fn the_users_own_ceiling_still_applies() {
	let given = ceiling(
		Path::new(r"C:\nowhere\repo"),
		Some(OsStr::new(r"D:\theirs")),
	)
	.expect("not refused");
	assert_eq!(given.as_deref(), Some(OsStr::new(r"C:\nowhere;D:\theirs")));
	let none = ceiling(Path::new(r"C:\nowhere\repo"), Some(OsStr::new(""))).expect("not refused");
	assert_eq!(none.as_deref(), Some(OsStr::new(r"C:\nowhere")));
}

/// stage-and-commit clause 19 (from the drive-root remediation): a drive or share root has no
/// folder above it, so it is not refused and adds no entry of its own; the user's list is passed
/// as given, with no leading separator (git reads a leading empty entry as "resolve none of
/// these"). Neither root needs to exist: nothing above a root is looked up.
#[test]
fn a_root_has_no_ceiling_of_its_own() {
	for root in [r"Q:\", r"\\nowhere\share\"] {
		let path = Path::new(root);
		assert_eq!(path.parent(), None, "{root}");
		let given = |user: Option<&str>| ceiling(path, user.map(OsStr::new)).expect(root);
		assert_eq!(given(None), None, "{root}");
		assert_eq!(given(Some("")), None, "{root}");
		let theirs = given(Some(r"D:\theirs"));
		assert_eq!(theirs.as_deref(), Some(OsStr::new(r"D:\theirs")), "{root}");
	}
}

#[test]
fn a_worktree_nested_in_another_repository_reads_its_own_branch() {
	let outer = TempRepo::new("own-nested-wt");
	outer.write("a.txt", "a\n");
	outer.commit_all("one");
	let wt = outer.path.join("data").join("worktrees").join("side");
	outer.git(&["worktree", "add", "-q", "-b", "side", &wt.to_string_lossy()]);
	assert!(
		wt.join(".git").is_file(),
		"a linked worktree's .git is a file"
	);
	let status = read_status(&wt).expect("the worktree reads");
	assert!(
		format!("{:?}", status.branch_state()).contains("side"),
		"{:?}",
		status.branch_state()
	);
}

/// A commit's hook can still run git in the repository, in a subfolder and in the folder above,
/// with the ceiling repose hands it.
#[test]
fn a_hook_can_use_git_here_below_and_above() {
	let outer = TempRepo::new("own-hook");
	outer.write("a.txt", "a\n");
	outer.commit_all("one");
	let inner = TempRepo::new("own-hook-inner");
	let nested = outer.path.join("inner");
	std::fs::rename(&inner.path, &nested).expect("move the inner repository inside");
	let inner = TempRepo { path: nested };
	inner.write("sub/x.txt", "x\n");
	inner.write(
		".githooks/pre-commit",
		"#!/bin/sh\nset -e\ngit rev-parse --show-toplevel > .git/own.txt\n(cd sub && git rev-parse --show-toplevel) > .git/sub.txt\n(cd .. && git rev-parse --show-toplevel) > .git/above.txt\n",
	);
	inner.git(&["config", "core.hooksPath", ".githooks"]);
	inner.git(&["add", "-A"]);
	commit(&inner.path, "with a hook").expect("the hook passes and the commit lands");
	let read = |f: &str| {
		std::fs::read_to_string(inner.path.join(".git").join(f))
			.expect("the hook wrote it")
			.trim()
			.to_string()
	};
	assert!(read("own.txt").ends_with("/inner"), "{}", read("own.txt"));
	assert!(read("sub.txt").ends_with("/inner"), "{}", read("sub.txt"));
	assert!(!read("above.txt").is_empty(), "git ran in the folder above");
}
