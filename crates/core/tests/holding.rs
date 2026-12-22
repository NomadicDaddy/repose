//! open-in-repose-from-explorer clauses 1, 3, 5, 8 and 11: `--select` resolves any folder to the
//! nearest folder above it that `classify` accepts, and says when that is a submodule, a `.git`
//! repose can't read, or nothing at all. Every path below is one Explorer could pass as `%V`.
#![allow(clippy::expect_used)]

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use repose_core::discovery::{Holding, holding};
use support::{TempRepo, git_in};

fn mkdir(path: &Path) -> PathBuf {
	fs::create_dir_all(path).expect("mkdir");
	path.to_path_buf()
}

#[test]
fn a_folder_inside_a_repository_resolves_to_the_repository() {
	let repo = TempRepo::new("holding-plain");
	assert_eq!(holding(&repo.path), Holding::Row(repo.path.clone()));
	let deep = mkdir(&repo.path.join("src").join("a b").join("it's ñandú"));
	assert_eq!(holding(&deep), Holding::Row(repo.path.clone()));
	// Explorer's spelling of a folder carries a trailing separator; the row's path does not.
	let trailing = PathBuf::from(format!("{}\\", deep.display()));
	assert_eq!(holding(&trailing), Holding::Row(repo.path.clone()));
}

#[test]
fn a_folder_inside_a_linked_worktree_or_a_nested_repository_resolves_to_that_one() {
	let main = TempRepo::new("holding-main");
	main.write("a.txt", "a\n");
	main.commit_all("first");
	let wt = main.path.with_extension("wt");
	let wt_str = wt.to_string_lossy().to_string();
	main.git(&["worktree", "add", "-q", "-b", "feature", &wt_str]);
	let inside = mkdir(&wt.join("docs"));
	assert_eq!(holding(&inside), Holding::Row(wt.clone()));

	let nested = mkdir(&main.path.join("vendor").join("inner"));
	git_in(&nested, &["init", "-q", "-b", "main"]);
	let in_nested = mkdir(&nested.join("lib"));
	assert_eq!(holding(&in_nested), Holding::Row(nested));
	let _ = fs::remove_dir_all(&wt);
}

#[test]
fn a_folder_inside_a_submodule_resolves_to_the_parent_that_counts_it() {
	let main = TempRepo::new("holding-super");
	main.write("a.txt", "a\n");
	main.commit_all("first");
	let source = TempRepo::new("holding-subsrc");
	source.write("s.txt", "s\n");
	source.commit_all("sub");
	let url = source.path.to_string_lossy().replace('\\', "/");
	let add = ["-c", "protocol.file.allow=always", "submodule", "add", "-q"];
	main.git(&[&add[..], &[url.as_str(), "libs/sub"]].concat());
	let checkout = main.path.join("libs").join("sub");
	let inside = mkdir(&checkout.join("deeper"));
	let expected = Holding::Submodule {
		checkout: checkout.clone(),
		parent: main.path.clone(),
	};
	assert_eq!(holding(&inside), expected);
	assert_eq!(holding(&checkout), expected);
}

#[test]
fn a_git_repose_cannot_read_stops_the_walk_before_an_outer_repository() {
	let outer = TempRepo::new("holding-outer");
	let broken = mkdir(&outer.path.join("broken"));
	let inside = mkdir(&broken.join("src"));

	fs::write(broken.join(".git"), "this is not a gitdir line\n").expect("write");
	assert_eq!(holding(&inside), Holding::Malformed(broken.clone()));

	// A `.git` file that is not text can't be read at all.
	fs::write(broken.join(".git"), [0xff_u8, 0xfe, 0x00, 0xc3]).expect("write");
	assert_eq!(holding(&inside), Holding::Malformed(broken.clone()));
}

#[test]
fn a_folder_in_no_repository_and_bare_roots_resolve_to_outside() {
	let plain = std::env::temp_dir().join(format!("repose-holding-none-{}", std::process::id()));
	let inside = mkdir(&plain.join("x"));
	assert_eq!(holding(&inside), Holding::Outside);
	let _ = fs::remove_dir_all(&plain);

	// Roots exactly as Explorer passes them: a drive with its trailing backslash, and a share
	// root. Neither has a `.git`, and neither has an ancestor to walk to.
	let free = ('M'..='Z')
		.rev()
		.map(|l| format!("{l}:\\"))
		.find(|d| !Path::new(d).exists())
		.expect("a free drive letter");
	assert_eq!(holding(Path::new(&free)), Holding::Outside);
	assert_eq!(
		holding(Path::new(r"\\nowhere.invalid\share\")),
		Holding::Outside
	);
	assert_eq!(
		holding(Path::new(r"\\nowhere.invalid\share\folder")),
		Holding::Outside
	);
}

/// Clauses 7 and 8: the root repose adds is listed whatever `depth` or the excludes say, since a
/// root is classified before either applies, and a worktree whose main repository is outside every
/// root is a row of its own.
#[test]
fn an_added_root_is_listed_whatever_depth_excludes_or_its_main_repository() {
	use repose_core::config::Config;
	use repose_core::discovery::discover;
	use repose_core::model::RepoKind;

	let base = TempRepo::new("holding-added-root");
	let excluded = mkdir(&base.path.join("node_modules").join("pkg"));
	git_in(&excluded, &["init", "-q", "-b", "main"]);
	let config = Config {
		roots: vec![excluded.clone()],
		depth: 0,
		exclude: vec!["node_modules".to_string(), "pkg".to_string()],
		..Config::default()
	};
	let rows = discover(&config);
	assert_eq!(rows.len(), 1, "{rows:?}");
	assert_eq!(rows[0].path, excluded);

	base.write("a.txt", "a\n");
	base.commit_all("first");
	let wt = base.path.with_extension("standalone-wt");
	let wt_str = wt.to_string_lossy().to_string();
	base.git(&["worktree", "add", "-q", "-b", "side", &wt_str]);
	let config = Config {
		roots: vec![wt.clone()],
		..Config::default()
	};
	let rows = discover(&config);
	let _ = fs::remove_dir_all(&wt);
	assert_eq!(rows.len(), 1, "{rows:?}");
	assert_eq!(rows[0].path, wt);
	assert_eq!(rows[0].kind, RepoKind::Worktree);
}

/// Morticia #111506: the walk follows the path as given, never where a junction points, so a
/// folder reached through a junction into a repository resolves to the junction's own folder,
/// which is the row discovery lists for a root reached the same way.
#[cfg(windows)]
#[test]
fn a_folder_through_a_junction_resolves_to_the_junction_side() {
	let repo = TempRepo::new("holding-junction-target");
	mkdir(&repo.path.join("src"));
	let link = repo.path.with_extension("junction");
	let made = std::process::Command::new("cmd")
		.args(["/C", "mklink", "/J"])
		.arg(&link)
		.arg(&repo.path)
		.output()
		.expect("mklink runs");
	assert!(made.status.success(), "mklink /J: {made:?}");
	let got = holding(&link.join("src"));
	let _ = fs::remove_dir(&link);
	assert_eq!(got, Holding::Row(link));
}

/// Morticia #111506: a repository added as a root inside an existing root is listed once, also
/// after depth is raised so that the outer root reaches it too.
#[test]
fn a_nested_root_is_listed_once_when_the_outer_root_reaches_it() {
	use repose_core::config::Config;
	use repose_core::discovery::discover;

	let outer = TempRepo::new("holding-nested-outer");
	fs::remove_dir_all(outer.path.join(".git")).expect("outer is a plain folder");
	let inner = mkdir(&outer.path.join("a").join("b").join("inner"));
	git_in(&inner, &["init", "-q", "-b", "main"]);
	for depth in [1, 3] {
		let config = Config {
			roots: vec![outer.path.clone(), inner.clone()],
			depth,
			..Config::default()
		};
		let rows = discover(&config);
		let hits = rows.iter().filter(|r| r.path == inner).count();
		assert_eq!(hits, 1, "depth {depth}: {rows:?}");
	}
}

/// Roger #111527: a `.git` entry that is there but is neither a file nor a directory, here a
/// junction to a folder that no longer exists, stops the walk like any other `.git` repose can't
/// read, rather than being taken for no `.git` and walked past to the outer repository.
#[cfg(windows)]
#[test]
fn a_dangling_git_link_stops_the_walk() {
	let outer = TempRepo::new("holding-dangling");
	let broken = mkdir(&outer.path.join("broken"));
	let gone = outer.path.join("gone");
	mkdir(&gone);
	let made = std::process::Command::new("cmd")
		.args(["/C", "mklink", "/J"])
		.arg(broken.join(".git"))
		.arg(&gone)
		.output()
		.expect("mklink runs");
	assert!(made.status.success(), "mklink /J: {made:?}");
	fs::remove_dir(&gone).expect("the junction's target goes");
	let got = holding(&broken.join("in"));
	let _ = fs::remove_dir(broken.join(".git"));
	assert_eq!(got, Holding::Malformed(broken));
}
