//! stage-and-commit clause 19 (from the drive-root remediation): a repository at the root of a
//! drive is not refused, since there is nothing above it to keep git out of. The root here is a
//! subst drive over a temporary repository, so the test needs no spare disk; it uses only
//! refusal(), read_status(), stage() and commit(), which main had too, so on main it fails with
//! SemicolonAbove rather than failing to build.
#![cfg(windows)]
#![allow(clippy::expect_used)]

mod support;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use repose_core::git::own::refusal;
use repose_core::git::write::{commit, stage};
use repose_core::git::{Verb, commands, read_status};
use support::TempRepo;

/// A drive letter `subst` maps onto a folder for as long as this lives. The letter is printed when
/// it is made and when it is removed, so a run killed in between leaves a letter with a name:
/// `subst X: /d` clears it.
struct Subst {
	root: PathBuf,
	letter: char,
}

impl Subst {
	/// The first letter from Z down to M that names no drive, mapped onto `target`.
	fn over(target: &Path) -> Subst {
		let letter = ('M'..='Z')
			.rev()
			.find(|l| !Path::new(&format!("{l}:\\")).exists())
			.expect("a free drive letter from M to Z");
		let status = Command::new("subst")
			.arg(format!("{letter}:"))
			.arg(target)
			.status()
			.expect("subst runs");
		assert!(status.success(), "subst {letter}: failed: {status}");
		eprintln!("drive_root: subst {letter}: over {}", target.display());
		Subst {
			root: PathBuf::from(format!("{letter}:\\")),
			letter,
		}
	}
}

impl Drop for Subst {
	fn drop(&mut self) {
		let removed = Command::new("subst")
			.arg(format!("{}:", self.letter))
			.arg("/d")
			.status();
		match removed {
			Ok(status) if status.success() => {
				eprintln!("drive_root: subst {}: removed", self.letter)
			}
			other => eprintln!(
				"drive_root: subst {}: NOT removed ({other:?}); clear it with `subst {}: /d`",
				self.letter, self.letter
			),
		}
	}
}

#[test]
fn a_repository_at_a_drive_root_reads_stages_and_commits() {
	let repo = TempRepo::new("drive-root");
	repo.write("a.txt", "a\n");
	repo.commit_all("one");
	let drive = Subst::over(&repo.path);
	let root = drive.root.as_path();
	assert_eq!(
		root.parent(),
		None,
		"{} has no folder above it",
		root.display()
	);

	assert!(refusal(root).is_none(), "{:?}", refusal(root));
	// The root resolves to the temporary folder, which has a parent: that stays git's limit.
	let cmd = commands::command(root, Verb::Status, &[]);
	let set = cmd
		.get_envs()
		.find(|(name, _)| *name == OsStr::new("GIT_CEILING_DIRECTORIES"))
		.and_then(|(_, value)| value)
		.expect("the resolved folder's parent is the ceiling");
	// Resolved too: TEMP can hold a short 8.3 name, as on GitHub's runner; the ceiling never does.
	let above = repo.path.parent().expect("temp folder has a parent");
	let above = above.canonicalize().expect("the parent resolves");
	let above = above.to_string_lossy().to_lowercase();
	let above = above.trim_start_matches(r"\\?\");
	let set = set.to_string_lossy().to_lowercase();
	assert!(set.starts_with(above), "{set} is not under {above}");
	let status = read_status(root).expect("status reads at a drive root");
	assert_eq!(status.head.as_deref(), Some("main"));

	repo.write("b.txt", "b\n");
	stage(root, &["b.txt".to_string()]).expect("stage at a drive root");
	assert_eq!(
		repo.git(&["diff", "--cached", "--name-only"]).trim(),
		"b.txt"
	);
	commit(root, "two at the root").expect("commit at a drive root");
	assert_eq!(
		repo.git(&["log", "-1", "--format=%s"]).trim(),
		"two at the root"
	);
}
