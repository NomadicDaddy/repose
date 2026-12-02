//! remediation-20261202-literal-pathspecs-leak-into-hooks: reads run in literal pathspec mode;
//! writes run with no global pathspec setting, inherited or set, because git hands its
//! environment to the hooks a write runs, and a hook's `git check-ignore` refuses literal mode
//! with exit 128. Writes keep literal paths through the `:(literal)` prefix, so an inherited
//! GIT_ICASE_PATHSPECS must not widen one to another case either. Commit takes only its message
//! file, so no path can reach it without that prefix.
#![allow(clippy::expect_used)]

mod support;

use std::path::Path;
use std::process::Command;

use repose_core::git::commands::{self, PATHSPEC_VARS};
use repose_core::git::write::{commit, stage};
use repose_core::git::{GitError, Verb, run};
use support::TempRepo;

/// The environment changes a command carries: a removed variable reads as None.
fn envs(cmd: &Command) -> Vec<(String, Option<String>)> {
	cmd.get_envs()
		.map(|(k, v)| {
			let v = v.map(|v| v.to_string_lossy().to_string());
			(k.to_string_lossy().to_string(), v)
		})
		.collect()
}

#[test]
fn reads_set_literal_mode_and_writes_remove_every_pathspec_setting() {
	for verb in Verb::ALL {
		let cmd = commands::command(Path::new("."), verb, &[]);
		let env = envs(&cmd);
		let has = |k: &str, v: Option<&str>| env.contains(&(k.to_string(), v.map(str::to_string)));
		assert!(
			has("GIT_NO_LAZY_FETCH", Some("1")),
			"{verb:?}: A1 on every verb"
		);
		let args: Vec<String> = cmd
			.get_args()
			.map(|a| a.to_string_lossy().to_string())
			.collect();
		assert!(
			!args.iter().any(|a| a == "--literal-pathspecs"),
			"{verb:?}: {args:?}"
		);
		if verb.is_write() {
			for var in PATHSPEC_VARS {
				assert!(
					has(var, None),
					"{verb:?}: {var} removed from the inherited environment"
				);
			}
		} else {
			assert!(
				has("GIT_LITERAL_PATHSPECS", Some("1")),
				"{verb:?}: reads stay literal"
			);
		}
	}
}

#[test]
fn commit_takes_only_a_message_file() {
	let repo = TempRepo::new("commit-contract");
	repo.write("a.txt", "a\n");
	repo.write("msg.txt", "message\n");
	repo.git(&["add", "a.txt"]);
	let refused: [&[&str]; 5] = [
		&["-F", "msg.txt", "a.txt"],
		&["-F", "msg.txt", "--", "a.txt"],
		&["a.txt"],
		&["-F", ""],
		&[],
	];
	for extra in refused {
		let result = run(&repo.path, Verb::Commit, extra);
		assert!(
			matches!(result, Err(GitError::Spawn(_))),
			"{extra:?}: {result:?}"
		);
	}
	assert_eq!(
		repo.git(&["rev-list", "--all"]),
		"",
		"nothing was committed"
	);
	run(&repo.path, Verb::Commit, &["-F", "msg.txt"]).expect("the message file alone commits");
}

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

const ICASE_CHILD: &str = "REPOSE_ICASE_CHILD_REPO";

/// An inherited GIT_ICASE_PATHSPECS=1 would let `:(literal)name[1].txt` stage Name[1].txt (Roger
/// #80457). The repository holds one name, because a Windows folder cannot hold both cases. The
/// variable has to be in repose's own environment, which a test can set only on a child process,
/// so this runs `icase_child` again in this test binary with it set.
#[test]
fn inherited_icase_does_not_widen_a_literal_path() {
	let repo = TempRepo::new("icase");
	repo.git(&["config", "core.ignoreCase", "false"]);
	repo.write("Name[1].txt", "n\n");
	let exe = std::env::current_exe().expect("the test binary");
	let out = Command::new(exe)
		.args(["--exact", "icase_child", "--nocapture", "--test-threads=1"])
		.env("GIT_ICASE_PATHSPECS", "1")
		.env(ICASE_CHILD, &repo.path)
		.output()
		.expect("the child test runs");
	let text = String::from_utf8_lossy(&out.stdout);
	assert!(out.status.success(), "child failed: {text}");
	assert!(
		text.contains("icase_child ran"),
		"the child ran its checks: {text}"
	);
	assert_eq!(
		repo.git(&["diff", "--cached", "--name-only"]),
		"Name[1].txt\n"
	);
}

/// Runs only as the child of the test above.
#[test]
fn icase_child() {
	let Some(dir) = std::env::var_os(ICASE_CHILD) else {
		return;
	};
	assert_eq!(
		std::env::var("GIT_ICASE_PATHSPECS").as_deref(),
		Ok("1"),
		"inherited"
	);
	let dir = Path::new(&dir);
	let wrong = stage(dir, &["name[1].txt".to_string()]);
	assert!(
		matches!(wrong, Err(GitError::Failed { .. })),
		"wrong case refused: {wrong:?}"
	);
	assert_eq!(
		support::git_in(dir, &["diff", "--cached", "--name-only"]),
		"",
		"nothing staged"
	);
	stage(dir, &["Name[1].txt".to_string()]).expect("the exact name stages");
	println!("icase_child ran");
}
