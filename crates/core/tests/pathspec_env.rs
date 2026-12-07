//! remediation-20261202-literal-pathspecs-leak-into-hooks: reads run in literal pathspec mode;
//! writes run with no global pathspec setting, inherited or set, because git hands its
//! environment to the hooks a write runs, and a hook's `git check-ignore` refuses literal mode
//! with exit 128. Writes keep literal paths through the `:(literal)` prefix, so an inherited
//! GIT_ICASE_PATHSPECS must not widen one to another case either. Commit takes only its message
//! file, so no path can reach it without that prefix. The hook tests are in pathspec_hooks.rs.
#![allow(clippy::expect_used)]

mod support;

use std::path::Path;
use std::process::Command;

use repose_core::git::commands;
use repose_core::git::write::{stage, unstage};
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

/// Written out here, not read from commands.rs, so a name dropped there fails this test (Roger
/// #80471).
const WRITES: [Verb; 8] = [
	Verb::Add,
	Verb::Restore,
	Verb::Clean,
	Verb::Commit,
	Verb::RmCached,
	Verb::Fetch,
	Verb::Pull,
	Verb::Push,
];
const REMOVED: [&str; 4] = [
	"GIT_LITERAL_PATHSPECS",
	"GIT_GLOB_PATHSPECS",
	"GIT_NOGLOB_PATHSPECS",
	"GIT_ICASE_PATHSPECS",
];

#[test]
fn reads_set_literal_mode_and_writes_remove_every_pathspec_setting() {
	for verb in Verb::ALL {
		assert_eq!(verb.is_write(), WRITES.contains(&verb), "{verb:?}");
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
			for var in REMOVED {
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

/// Clause 5: the [1].txt and 1.txt pair through stage and both unstage branches, restore
/// --staged on a committed branch and rm --cached on an unborn one (Roger #80471).
#[test]
fn stage_and_unstage_take_a_bracketed_name_literally() {
	let pair = |repo: &TempRepo| {
		repo.write("1.txt", "one\n");
		repo.write("[1].txt", "bracket\n");
	};
	let staged = |repo: &TempRepo| repo.git(&["diff", "--cached", "--name-only"]);
	let committed = TempRepo::new("pair-committed");
	pair(&committed);
	committed.commit_all("base");
	committed.write("1.txt", "one edited\n");
	committed.write("[1].txt", "bracket edited\n");
	stage(&committed.path, &["[1].txt".to_string()]).expect("stage");
	assert_eq!(
		staged(&committed),
		"[1].txt\n",
		"only the bracketed name staged"
	);
	committed.git(&["add", "1.txt"]);
	unstage(&committed.path, &["[1].txt".to_string()]).expect("unstage");
	assert_eq!(
		staged(&committed),
		"1.txt\n",
		"only the bracketed name unstaged"
	);

	let unborn = TempRepo::new("pair-unborn");
	pair(&unborn);
	stage(&unborn.path, &["[1].txt".to_string()]).expect("stage");
	assert_eq!(
		unborn.git(&["ls-files"]),
		"[1].txt\n",
		"only the bracketed name staged"
	);
	unborn.git(&["add", "1.txt"]);
	unstage(&unborn.path, &["[1].txt".to_string()]).expect("unstage");
	assert_eq!(
		unborn.git(&["ls-files"]),
		"1.txt\n",
		"only the bracketed name unstaged"
	);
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
