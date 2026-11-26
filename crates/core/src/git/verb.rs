//! The verbs repose may run and the fixed arguments each one starts with. Only commands.rs
//! spawns git; this module builds no process.

/// The verbs repose may run. Fetch, Pull and Push are the only ones that reach a remote, each
/// only from its own user action (A1, Phillip #35530, #58496); no clone or ls-remote exists here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
	Status,
	RevParse,
	Log,
	Show,
	Diff,
	LsTree,
	CatFile,
	Add,
	Restore,
	Clean,
	Commit,
	/// `git rm --cached`: the only way to unstage on a repository with no commit yet.
	RmCached,
	/// `git symbolic-ref`: which branch HEAD names, to tell an unborn branch from a broken one.
	SymbolicRef,
	/// `git remote --verbose`: the configured remotes with their URLs, read-only.
	RemoteList,
	/// `git for-each-ref`: the local branches with their saved upstream counts, read-only.
	ForEachRef,
	/// `git fetch --quiet --no-recurse-submodules --no-auto-maintenance` and nothing more: the
	/// configured remote only, on the user's click. No prompt and no Git Credential Manager window:
	/// a sign-in request fails with git's message instead (Steward #35492).
	Fetch,
	/// `git pull --ff-only`: the upstream's commits on the user's Pull, fast-forward only, so a
	/// diverged branch is refused with the branch, index and tree as they were (its fetch can
	/// still move remote-tracking refs) and no merge is ever left half done.
	Pull,
	/// `git push`, given only the lease, remote and refspec `push::push` builds: the checked-out
	/// branch to its upstream as a fast-forward, never forced, no tags, no other branch.
	Push,
}

impl Verb {
	pub const ALL: [Verb; 18] = [
		Verb::Status,
		Verb::RevParse,
		Verb::Log,
		Verb::Show,
		Verb::Diff,
		Verb::LsTree,
		Verb::CatFile,
		Verb::Add,
		Verb::Restore,
		Verb::Clean,
		Verb::Commit,
		Verb::RmCached,
		Verb::SymbolicRef,
		Verb::RemoteList,
		Verb::ForEachRef,
		Verb::Fetch,
		Verb::Pull,
		Verb::Push,
	];

	pub fn args(self) -> &'static [&'static str] {
		match self {
			Verb::Status => &["status"],
			Verb::RevParse => &["rev-parse"],
			Verb::Log => &["log"],
			Verb::Show => &["show"],
			Verb::Diff => &["diff"],
			Verb::LsTree => &["ls-tree"],
			Verb::CatFile => &["cat-file"],
			Verb::Add => &["add"],
			Verb::Restore => &["restore"],
			Verb::Clean => &["clean"],
			Verb::Commit => &["commit"],
			// --force with --cached removes only the index entry; the working file is never
			// touched, and without it an edited staged file blocks the whole group.
			Verb::RmCached => &["rm", "--cached", "--force", "--quiet"],
			Verb::SymbolicRef => &["symbolic-ref", "--quiet"],
			Verb::RemoteList => &["remote", "--verbose"],
			Verb::ForEachRef => &["for-each-ref"],
			// Only the configured remote: no submodule remotes, and no maintenance or gc left
			// running after it (Morticia L-1 on c84df39).
			Verb::Fetch => &[
				"fetch",
				"--quiet",
				"--no-recurse-submodules",
				"--no-auto-maintenance",
			],
			Verb::Pull => &[
				"pull",
				"--ff-only",
				"--no-rebase",
				"--no-autostash",
				"--quiet",
				"--no-recurse-submodules",
			],
			Verb::Push => &[
				"push",
				"--quiet",
				"--no-follow-tags",
				"--no-recurse-submodules",
			],
		}
	}

	/// Writes have no timeout, because a hooked commit can run for minutes. Fetch, Pull and Push
	/// can take as long as the network does; the user's Cancel stops them.
	pub fn is_write(self) -> bool {
		matches!(
			self,
			Verb::Add
				| Verb::Restore
				| Verb::Clean
				| Verb::Commit
				| Verb::RmCached
				| Verb::Fetch
				| Verb::Pull
				| Verb::Push
		)
	}
}
