//! remediation-20261202-literal-pathspecs-leak-into-hooks, clause 4: a hook that a write runs
//! can use `git check-ignore`, which refuses literal pathspec mode with exit 128. Each test runs
//! the old command shape first as its control, so the control's evidence cannot go stale.
#![allow(clippy::expect_used)]

mod support;

use std::process::Command;

use repose_core::git::write::{commit, stage};
use support::TempRepo;

const MARKER: &str = ".git/hook-marker";

/// A hook that runs `git check-ignore` on a tracked file and writes its exit status to MARKER;
/// with `gate` it also fails unless that status is 0 (ignored) or 1 (not ignored).
fn install_hook(repo: &TempRepo, hook: &str, gate: bool) {
	let fail = if gate {
		"case $s in 0|1) ;; *) exit 1 ;; esac\n"
	} else {
		""
	};
	let script = format!(
		"#!/bin/sh\ngit check-ignore -q -- a.txt\ns=$?\necho $s > {MARKER}\n{fail}exit 0\n"
	);
	repo.write(&format!(".githooks/{hook}"), &script);
	repo.git(&["config", "core.hooksPath", ".githooks"]);
}

/// Removes the marker, so a hook that did not run cannot pass on an old one.
fn clear_marker(repo: &TempRepo) {
	let _ = std::fs::remove_file(repo.path.join(MARKER));
}

fn marker(repo: &TempRepo) -> String {
	std::fs::read_to_string(repo.path.join(MARKER))
		.expect("the hook ran and wrote its marker")
		.trim()
		.to_string()
}

/// The command shape repose used before this fix: literal mode as a global setting and a bare
/// path. Hooks run as they do from repose.
fn legacy_git(repo: &TempRepo, args: &[&str]) -> bool {
	Command::new("git")
		.current_dir(&repo.path)
		.env("GIT_LITERAL_PATHSPECS", "1")
		.args(args)
		.output()
		.expect("git runs")
		.status
		.success()
}

/// git ignores post-index-change's exit status, so only the hook's own marker shows whether its
/// git command worked (Roger #80457). The legacy shape reaches the hook and records 128 (Roger
/// #80462); repose's stage records 0 or 1.
#[test]
fn a_hook_run_by_stage_can_use_check_ignore() {
	let repo = TempRepo::new("stage-hook");
	repo.write("a.txt", "a\n");
	install_hook(&repo, "post-index-change", false);
	clear_marker(&repo);
	assert!(
		legacy_git(&repo, &["add", "--", "a.txt"]),
		"git add ignores the hook's status"
	);
	assert_eq!(
		marker(&repo),
		"128",
		"control: literal mode reaches the hook"
	);
	repo.git(&["rm", "-q", "--cached", "a.txt"]);

	clear_marker(&repo);
	stage(&repo.path, &["a.txt".to_string()]).expect("stage");
	let status = marker(&repo);
	assert!(
		status == "0" || status == "1",
		"check-ignore in the hook exited {status}"
	);
	assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "a.txt\n");
}

#[test]
fn a_hook_run_by_commit_can_use_check_ignore() {
	let repo = TempRepo::new("commit-hook");
	repo.write("a.txt", "a\n");
	repo.write(".git/control-msg.txt", "control\n");
	repo.git(&["add", "a.txt"]);
	install_hook(&repo, "pre-commit", true);
	clear_marker(&repo);
	let control = legacy_git(&repo, &["commit", "-q", "-F", ".git/control-msg.txt"]);
	assert!(!control, "control: the hook refuses literal mode");
	assert_eq!(
		marker(&repo),
		"128",
		"control: literal mode reaches the hook"
	);

	clear_marker(&repo);
	commit(&repo.path, "through repose").expect("the commit and its hook succeed");
	let status = marker(&repo);
	assert!(
		status == "0" || status == "1",
		"check-ignore in the hook exited {status}"
	);
	assert!(repo.git(&["log", "--oneline"]).contains("through repose"));
}
