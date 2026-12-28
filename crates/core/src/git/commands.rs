//! The one place that spawns `git`: an allowed-verb list, the environment every spawn gets, a
//! read pool and a write pool of eight processes each, and a timeout on reads only. The allowed
//! verbs themselves are in verb.rs, re-exported here.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

pub use super::error::GitError;
pub use super::verb::Verb;

pub use super::cancel::Cancel;
pub const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// For a read over a repository's whole history, which nothing on screen waits for.
pub const LONG_READ_TIMEOUT: Duration = Duration::from_secs(180);
use super::kill::kill_tree;
use super::network;
use super::own;
pub use super::pool::POOL_SIZE;
use super::pool::Permit;
use super::tail::{tail, tail_lines};

/// A windowed app has no console, so without this flag every child `git.exe` opens its own
/// terminal window. CREATE_NO_WINDOW keeps the children invisible; pipes still work.
#[cfg(windows)]
pub fn hide_console(cmd: &mut Command) {
	use std::os::windows::process::CommandExt;
	const CREATE_NO_WINDOW: u32 = 0x0800_0000;
	cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console(_cmd: &mut Command) {}

/// The global pathspec settings git reads from the environment. Any of them would reach a write's
/// hooks, and GIT_ICASE_PATHSPECS would widen a `:(literal)` path to another case.
pub const PATHSPEC_VARS: [&str; 4] = [
	"GIT_LITERAL_PATHSPECS",
	"GIT_GLOB_PATHSPECS",
	"GIT_NOGLOB_PATHSPECS",
	"GIT_ICASE_PATHSPECS",
];

/// Builds the command every spawn shares: no fsmonitor program and no lazy fetch from a partial
/// clone's promisor remote on every verb (A1: a missing object is an error, never a download);
/// literal pathspecs and no optional locks on reads; stdin closed; no console window; the
/// repository as working directory. A write gets no global pathspec setting at all, inherited or
/// set here: git hands its environment to the hooks a write runs, and a hook's own git commands
/// may refuse literal mode (stage-and-commit clause 18). Writes keep
/// literal paths through the `:(literal)` prefix write.rs puts on each one instead.
/// Every verb also gets no variable that points git at a repository, and a GIT_CEILING_DIRECTORIES
/// that keeps it out of the folders above `repo` (own.rs).
pub fn command(repo: &Path, verb: Verb, extra: &[&str]) -> Command {
	let mut cmd = Command::new("git");
	hide_console(&mut cmd);
	own::clear_repository_vars(&mut cmd);
	if let Ok(Some(ceiling)) =
		own::ceiling(repo, std::env::var_os("GIT_CEILING_DIRECTORIES").as_deref())
	{
		cmd.env("GIT_CEILING_DIRECTORIES", ceiling);
	}
	if verb.is_write() {
		for var in PATHSPEC_VARS {
			cmd.env_remove(var);
		}
	} else {
		cmd.env("GIT_LITERAL_PATHSPECS", "1");
	}
	cmd.current_dir(repo)
		.env("GIT_TERMINAL_PROMPT", "0")
		.env("GIT_NO_LAZY_FETCH", "1")
		.env("LC_ALL", "C")
		.arg("-c")
		.arg("core.quotePath=false")
		.arg("-c")
		.arg("core.fsmonitor=false")
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped());
	if !verb.is_write() {
		// No signature text in parsed log output on a machine that sets log.showSignature.
		cmd.env("GIT_OPTIONAL_LOCKS", "0")
			.arg("-c")
			.arg("log.showSignature=false");
	}
	network::non_interactive(&mut cmd, verb);
	cmd.args(verb.args()).args(extra);
	cmd
}

/// Drains one pipe on its own thread from the moment of spawn, so output larger than the pipe's
/// buffer never blocks git. The bytes arrive on the channel when the pipe closes.
fn drain<R: std::io::Read + Send + 'static>(pipe: Option<R>) -> mpsc::Receiver<Vec<u8>> {
	let (tx, rx) = mpsc::channel();
	std::thread::spawn(move || {
		let mut buf = Vec::new();
		if let Some(mut pipe) = pipe {
			let _ = pipe.read_to_end(&mut buf);
		}
		let _ = tx.send(buf);
	});
	rx
}

/// Collects a drained pipe, giving up after `wait` if a grandchild still holds the write end.
/// None means the bytes never arrived; callers decide whether that is an error.
fn collect(rx: &mpsc::Receiver<Vec<u8>>, wait: Duration) -> Option<Vec<u8>> {
	rx.recv_timeout(wait).ok()
}

/// Runs a verb and returns stdout bytes. Reads time out after `READ_TIMEOUT`; writes never do.
/// Both pipes are read concurrently from spawn, so large output cannot deadlock the child.
pub fn run(repo: &Path, verb: Verb, extra: &[&str]) -> Result<Vec<u8>, GitError> {
	run_cancellable(repo, verb, extra, None)
}

/// `run` with a Cancel. Set while the request waits for the pool, it stops git from starting at
/// all. Set while a write runs, git and every process it started (a hook and the hook's children)
/// are killed. A read already running finishes: it is short, and ending a process tree costs more
/// than the read. A stopped request's result is `GitError::Cancelled`.
pub fn run_cancellable(
	repo: &Path,
	verb: Verb,
	extra: &[&str],
	cancel: Option<&Cancel>,
) -> Result<Vec<u8>, GitError> {
	run_within(repo, verb, extra, cancel, READ_TIMEOUT)
}

/// `run_cancellable` for a read over the whole history, with `LONG_READ_TIMEOUT`.
pub(super) fn run_long(
	repo: &Path,
	verb: Verb,
	extra: &[&str],
	cancel: &Cancel,
) -> Result<Vec<u8>, GitError> {
	run_within(repo, verb, extra, Some(cancel), LONG_READ_TIMEOUT)
}

fn run_within(
	repo: &Path,
	verb: Verb,
	extra: &[&str],
	cancel: Option<&Cancel>,
	read_timeout: Duration,
) -> Result<Vec<u8>, GitError> {
	// `remote` runs only as `remote --verbose`: an extra word such as `update` or `show origin`
	// would reach a remote (A1).
	if verb == Verb::RemoteList && !extra.is_empty() {
		return Err(GitError::Spawn(
			"git remote takes no extra arguments in repose".into(),
		));
	}
	// Likewise fetch, pull and push: a URL or refspec after one would reach somewhere the user
	// never chose, or force what they never asked to. Push takes only its upstream's two.
	if network::is_network(verb) && !network::extra_allowed(verb, extra) {
		return Err(GitError::Spawn(format!(
			"git {} refuses those arguments in repose",
			verb.args()[0]
		)));
	}
	// Commit runs with no global literal mode, so a path would be a pattern: it takes only the
	// message file, `-F <file>`, with or without `--` around anything else refused.
	if verb == Verb::Commit && !matches!(extra, ["-F", file] if !file.is_empty()) {
		return Err(GitError::Spawn(
			"git commit takes only -F <message file> in repose".into(),
		));
	}
	// No git at all for a folder without `.git`, or one git cannot be kept inside (own.rs).
	if let Some(refused) = own::refusal(repo) {
		return Err(refused);
	}
	let _permit = Permit::acquire(verb.is_write());
	// A Cancel clicked while this request waited for the pool must not start git at all (Roger
	// 5Q-1 on a31e63b); nothing ran, so nothing needs killing.
	if cancel.is_some_and(Cancel::is_cancelled) {
		return Err(GitError::Cancelled {
			stderr_tail: String::new(),
			tree_killed: true,
		});
	}
	let spawned = SystemTime::now();
	let mut child = command(repo, verb, extra).spawn().map_err(|e| {
		if e.kind() == std::io::ErrorKind::NotFound {
			GitError::NotFound
		} else {
			GitError::Spawn(e.to_string())
		}
	})?;
	let stdout = drain(child.stdout.take());
	let stderr = drain(child.stderr.take());
	let started = Instant::now();
	let timeout = (!verb.is_write()).then_some(read_timeout);
	let status = loop {
		match child.try_wait() {
			Ok(Some(status)) => break status,
			Ok(None) => {
				if verb.is_write() && cancel.is_some_and(Cancel::is_cancelled) {
					let tree_killed = kill_tree(&mut child, spawned);
					let err = collect(&stderr, Duration::from_millis(500)).unwrap_or_default();
					return Err(GitError::Cancelled {
						stderr_tail: tail(&err),
						tree_killed,
					});
				}
				if let Some(limit) = timeout.filter(|l| started.elapsed() > *l) {
					let _ = child.kill();
					let _ = child.wait();
					let err = collect(&stderr, Duration::from_millis(500)).unwrap_or_default();
					return Err(GitError::TimedOut {
						after: limit,
						stderr_tail: tail(&err),
					});
				}
				std::thread::sleep(Duration::from_millis(5));
			}
			Err(e) => return Err(GitError::Spawn(e.to_string())),
		}
	};
	let out = collect(&stdout, Duration::from_secs(5));
	let err = collect(&stderr, Duration::from_secs(5)).unwrap_or_default();
	if status.success() {
		// A read whose bytes never arrived is an error, not an empty result: a dirty repository
		// must never look clean because something held the pipe open.
		match out {
			Some(bytes) => Ok(bytes),
			None if verb.is_write() => Ok(Vec::new()),
			None => Err(GitError::OutputLost),
		}
	} else {
		// A read's failure is a line of context; a write's is the hook's own output, which the
		// user has to act on, so a commit keeps the last 40 lines as lines (stage-and-commit:
		// hook output beyond a three-line tail).
		let stderr_tail = if verb.is_write() {
			tail_lines(&err, 40, "\n")
		} else {
			tail(&err)
		};
		Err(GitError::Failed {
			code: status.code(),
			stderr_tail,
		})
	}
}
