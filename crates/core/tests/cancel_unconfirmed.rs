//! Cancel behind Git's `cmd\git.exe` launcher when the sweep cannot run (Morticia #112466): the
//! launcher is killed, the real git lives on and commits once its hook ends, so repose must not
//! say the commit was cancelled. The hook is commit-msg: git has read the message by then. During
//! pre-commit it has not, and repose removes the message file when Cancel returns, so a git left
//! behind there fails instead of committing.
#![cfg(windows)]
#![allow(clippy::expect_used)]

mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use repose_core::git::write::commit_cancellable;
use repose_core::git::{Cancel, GitError};
use support::TempRepo;

const CHILD: &str = "REPOSE_UNCONFIRMED_CHILD_REPO";
const MESSAGE: &str = "lands after cancel";

fn wait_until(what: &str, done: impl Fn() -> bool) {
	let started = Instant::now();
	while !done() {
		assert!(started.elapsed() < Duration::from_secs(30), "{what}");
		std::thread::sleep(Duration::from_millis(100));
	}
}

/// `<Git>\cmd`, from `<Git>\ucrt64\libexec\git-core` (`mingw64` in older installs).
fn launcher_folder(repo: &TempRepo) -> PathBuf {
	let exec_path = PathBuf::from(repo.git(&["--exec-path"]).trim());
	let folder = exec_path
		.ancestors()
		.nth(3)
		.expect("Git's install folder")
		.join("cmd");
	assert!(
		folder.join("git.exe").is_file(),
		"no launcher in {}",
		folder.display()
	);
	folder
}

/// PATH and SystemRoot have to be in repose's own environment, which a test can set only on a
/// child process, so this runs `unconfirmed_child` again in this test binary: the launcher comes
/// first on PATH, and SystemRoot names a folder with no Windows PowerShell in it.
#[test]
fn a_cancel_that_cannot_confirm_git_stopped_is_not_reported_as_cancelled() {
	let repo = TempRepo::new("unconfirmed");
	let git_dir = repo.path.join(".git");
	std::fs::create_dir_all(git_dir.join("hooks")).expect("hooks folder");
	// Waits for the release file, 60 s at most, so the test decides when the hook ends.
	std::fs::write(
		git_dir.join("hooks").join("commit-msg"),
		"#!/bin/sh\ntouch .git/hook-started\ni=0\nwhile [ ! -e .git/release ] && [ $i -lt 300 ]; do sleep 0.2; i=$((i+1)); done\nexit 0\n",
	)
	.expect("hook");
	repo.git(&["config", "core.hooksPath", ".git/hooks"]);
	repo.write("a.txt", "a\n");
	repo.git(&["add", "a.txt"]);

	let mut path = vec![launcher_folder(&repo)];
	path.extend(std::env::split_paths(
		&std::env::var_os("PATH").expect("PATH"),
	));
	// A file, not a pipe: the git that outlives the child would hold a pipe open and block this.
	let log = git_dir.join("child.log");
	let log_file = std::fs::File::create(&log).expect("child log");
	let status = Command::new(std::env::current_exe().expect("the test binary"))
		.args([
			"--exact",
			"unconfirmed_child",
			"--nocapture",
			"--test-threads=1",
		])
		.env("PATH", std::env::join_paths(path).expect("PATH joins"))
		.env("SystemRoot", &git_dir)
		.env(CHILD, &repo.path)
		.stdin(Stdio::null())
		.stdout(log_file)
		.stderr(Stdio::null())
		.status()
		.expect("the child test runs");
	std::fs::write(git_dir.join("release"), "").expect("release the hook");
	let text = std::fs::read_to_string(&log).expect("child log");
	assert!(status.success(), "child failed: {text}");
	assert!(
		text.contains("unconfirmed_child ran"),
		"the child ran its checks: {text}"
	);
	// The case is real: git outlived the Cancel and commits now.
	wait_until("git never committed after the hook ended", || {
		repo.git(&["log", "--all", "--format=%s"]).trim() == MESSAGE
	});
}

/// Runs only as the child of the test above.
#[test]
fn unconfirmed_child() {
	let Some(dir) = std::env::var_os(CHILD) else {
		return;
	};
	let dir = Path::new(&dir).to_path_buf();
	let cancel = Cancel::new();
	let worker = {
		let (dir, cancel) = (dir.clone(), cancel.clone());
		std::thread::spawn(move || commit_cancellable(&dir, MESSAGE, Some(&cancel)))
	};
	wait_until("the hook never started", || {
		worker.is_finished() || dir.join(".git").join("hook-started").exists()
	});
	cancel.cancel();
	let result = worker.join().expect("worker thread");
	assert!(
		matches!(result, Err(GitError::OutcomeUnknown { tree_killed: false })),
		"{result:?}"
	);
	println!("unconfirmed_child ran");
}
