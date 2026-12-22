//! stage-and-commit clause 19: every git repose starts acts on the
//! repository in the row's own folder and no other. git is given no setting that points it at a
//! repository, and it may not look in the folders above the row's folder for one, so a folder
//! that has lost its `.git`, or whose `.git` has no HEAD, fails instead of reaching the
//! repository around it.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::error::GitError;

/// The names `git rev-parse --local-env-vars` lists, less GIT_CONFIG_PARAMETERS and
/// GIT_CONFIG_COUNT, which carry the user's own settings. Each one points git at a repository, so
/// one inherited from a hook or a shell would send every row to that repository.
pub const REPOSITORY_VARS: [&str; 13] = [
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

/// git's list separator for GIT_CEILING_DIRECTORIES: `;` on Windows, `:` elsewhere.
const SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };

/// Removes every variable in `REPOSITORY_VARS` from what `cmd` inherits. The terminal and the
/// editor repose opens on a folder get the same, so git run there acts on that folder.
pub fn clear_repository_vars(cmd: &mut Command) {
	for var in REPOSITORY_VARS {
		cmd.env_remove(var);
	}
}

/// Why git must not start for `repo`, or None when it may: the folder is gone (or its drive or
/// share is), the folder has no `.git` at all, or the folder above it cannot be named to git as a
/// limit.
pub fn refusal(repo: &Path) -> Option<GitError> {
	if let Some(gone) = folder_gone(repo) {
		return Some(gone);
	}
	if std::fs::symlink_metadata(repo.join(".git")).is_err() {
		return Some(GitError::NotARepository);
	}
	ceiling(repo, std::env::var_os("GIT_CEILING_DIRECTORIES").as_deref()).err()
}

/// Decided from the file system, never from git's error text (missing-worktree-folder-says-so
/// clause 1): None while the folder is there or cannot be told apart from there (a permission
/// error, say); FolderMissing when it is not found but the drive or share at the root of its path
/// is; FolderUnreachable when that root cannot be found either.
pub fn folder_gone(repo: &Path) -> Option<GitError> {
	let missing = |p: &Path| {
		std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
	};
	if !missing(repo) {
		return None;
	}
	let root = repo.ancestors().last().unwrap_or(repo);
	Some(if missing(root) {
		GitError::FolderUnreachable
	} else {
		GitError::FolderMissing
	})
}

/// The GIT_CEILING_DIRECTORIES git is given for `repo`: the folder above it, as given and as the
/// file system resolves it (through a junction, a subst drive, an 8.3 short name or another
/// letter case), then the user's own list unchanged. A drive or share root has no folder above
/// it and nothing to keep git out of, so it adds no entry of its own; with no user list either
/// there is nothing to set, and the result is None. SemicolonAbove when a folder above has the
/// separator in its name, since git would split it there and look above it.
pub fn ceiling(repo: &Path, user: Option<&OsStr>) -> Result<Option<OsString>, GitError> {
	let mut above: Vec<PathBuf> = repo.parent().map(Path::to_path_buf).into_iter().collect();
	if let Some(real) = std::fs::canonicalize(repo)
		.ok()
		.and_then(|r| plain(&r).parent().map(Path::to_path_buf))
		.filter(|r| !above.contains(r))
	{
		above.push(real);
	}
	let mut list = OsString::new();
	for dir in &above {
		let text = dir.as_os_str();
		if text.to_string_lossy().contains(SEPARATOR) {
			return Err(GitError::SemicolonAbove);
		}
		join(&mut list, text);
	}
	if let Some(user) = user.filter(|u| !u.is_empty()) {
		join(&mut list, user);
	}
	Ok((!list.is_empty()).then_some(list))
}

/// Appends `entry` to the list, after a separator unless it is the first: a leading empty entry
/// tells git not to resolve the entries after it.
fn join(list: &mut OsString, entry: &OsStr) {
	if !list.is_empty() {
		list.push(SEPARATOR.to_string());
	}
	list.push(entry);
}

/// `canonicalize` on Windows returns `\\?\C:\…` or `\\?\UNC\server\…`; git wants `C:\…` and
/// `\\server\…`.
fn plain(path: &Path) -> PathBuf {
	let text = path.to_string_lossy();
	if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
		PathBuf::from(format!(r"\\{rest}"))
	} else if let Some(rest) = text.strip_prefix(r"\\?\") {
		PathBuf::from(rest)
	} else {
		path.to_path_buf()
	}
}
