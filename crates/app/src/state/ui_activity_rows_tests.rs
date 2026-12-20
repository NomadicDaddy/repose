//! audit-performance-1795318837: the Activity grid builds its rows without copying each
//! repository's file lists or worktrees, and still names every row and cell as it did. Drawn
//! through the real frame and read back from the AccessKit tree.

use eframe::egui::{self, Role};
use repose_core::git::activity::MAX_WALK;
use repose_core::model::{ChangeKind, FileChange};

use super::activity::{ActivityRead, DAYS, day_label, local_today, now_secs};
use super::ui_a11y_tests::{a11y_frame, find};
use super::ui_activity_tests::{fleet, path_of, with_reads};
use super::ui_harness::{frame, repo};

/// The row header named exactly `name`, or a panic listing the row headers there are.
fn row_header(nodes: &[super::ui_a11y_tests::A11yNode], name: &str) {
	let headers: Vec<_> = nodes
		.iter()
		.filter(|n| n.role == Role::RowHeader)
		.map(|n| n.name.as_str())
		.collect();
	assert!(
		headers.contains(&name),
		"no row header {name:?} in {headers:?}"
	);
}

/// `a` carries 500 changed paths and a nested worktree, and its read stopped at its bound; `b`
/// has a status error; `c` has two conflicts. Two frames later every row and today's cell of `a`
/// are named as they were when the grid copied the whole repository.
#[test]
fn a_heavy_repository_keeps_its_row_and_cells_named() {
	let ctx = egui::Context::default();
	let mut state = fleet();
	with_reads(&mut state);
	state.activity.shown = true;
	// `c` has no commit in the grid's days; open the quiet repositories so its row is drawn.
	state.activity.quiet_open = true;
	if let Some(ActivityRead::Read(a)) = state.activity.reads.get_mut(&path_of(&state, "a")) {
		a.truncated = true;
	}
	for r in &mut state.repos {
		match r.name.as_str() {
			"a" => {
				if let Some(changes) = r.changes.as_mut() {
					changes.unstaged = (0..500)
						.map(|i| FileChange {
							path: format!("src/file-{i:03}.rs"),
							kind: ChangeKind::Modified,
							from: None,
						})
						.collect();
				}
				r.worktrees
					.push(repo("a-feature", std::time::SystemTime::now()));
			}
			"b" => r.error = Some("fatal: unsafe repository".into()),
			"c" => {
				if let Some(s) = r.status.as_mut() {
					s.conflicts = 2;
				}
			}
			_ => {}
		}
	}
	frame(&ctx, &mut state, Vec::new());
	let nodes = a11y_frame(&ctx, &mut state);
	let at = |name: &str| path_of(&state, name).display().to_string();
	row_header(
		&nodes,
		&format!(
			"a, main at 0123abc, {}, 1 changed, newest {MAX_WALK} commits only, open History",
			at("a")
		),
	);
	row_header(
		&nodes,
		&format!("b, main at 0123abc, {}, error, open History", at("b")),
	);
	row_header(
		&nodes,
		&format!(
			"c, main at 0123abc, {}, 2 conflicts, 1 changed, open History",
			at("c")
		),
	);
	// Today's cell by its whole name, so the per-frame day names are checked against the day.
	let today = day_label(DAYS - 1, local_today(now_secs(), 0)).0;
	let cell = format!("a, {today}, at least 1 commit");
	assert_eq!(find(&nodes, Role::Cell, &cell).name, cell);
}
