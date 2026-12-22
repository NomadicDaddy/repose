//! Which row holds a folder that `--select` names (open-in-repose-from-explorer clauses 1, 3 and
//! 11): the nearest folder above it that `classify` accepts. Nothing here spawns git.

use std::path::{Path, PathBuf};

use super::classify::{classify, gitdir_of, is_submodule_gitdir};

/// What holds a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holding {
	/// The nearest repository or worktree `classify` accepts, which is the row discovery lists.
	Row(PathBuf),
	/// A folder inside a submodule checkout: that checkout, and the nearest repository above it
	/// that `classify` accepts, which counts it.
	Submodule { checkout: PathBuf, parent: PathBuf },
	/// The folder holding a `.git` that `classify` refuses and that is not a submodule's (one that
	/// can't be read, has no `gitdir:` line, or is neither a file nor a directory). Nothing above
	/// it is tried, so a broken checkout never opens an outer repository.
	Malformed(PathBuf),
	/// No `.git` in the folder or any folder above it.
	Outside,
}

/// Walks up from `folder` to the first folder with a `.git` entry and says what holds it. The
/// path is taken as given, so a drive root (`D:\`) or a share root (`\\server\share\`) is its own
/// only ancestor.
pub fn holding(folder: &Path) -> Holding {
	// Rebuilt from its components, so a trailing separator (Explorer's `D:\repo\`) is not carried
	// into the row's path; a root keeps its own.
	let folder: PathBuf = folder.components().collect();
	let mut submodule: Option<PathBuf> = None;
	for dir in folder.ancestors() {
		// symlink_metadata, so a dangling `.git` link counts as present and malformed.
		if dir.join(".git").symlink_metadata().is_err() {
			continue;
		}
		if classify(dir).is_some() {
			return match submodule {
				Some(checkout) => Holding::Submodule {
					checkout,
					parent: dir.to_path_buf(),
				},
				None => Holding::Row(dir.to_path_buf()),
			};
		}
		match gitdir_of(dir) {
			// A submodule is skipped by classify; keep walking to the repository that counts it.
			Some(gitdir) if is_submodule_gitdir(&gitdir) => {
				submodule.get_or_insert_with(|| dir.to_path_buf());
			}
			_ => return Holding::Malformed(dir.to_path_buf()),
		}
	}
	// A submodule checkout whose parent repository is gone: its `.git` names nothing repose can
	// read.
	submodule.map_or(Holding::Outside, Holding::Malformed)
}
