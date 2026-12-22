//! One repose per config folder (close-to-tray clause 5; Phillip #54737 on #54731). The first
//! process holds an exclusive lock on `repose.lock` beside its config file for as long as it runs.
//! A later launch with a config in the same folder cannot take it, so it writes what it was asked
//! for (--select, a --view it was given, --file with --inline, --open and --lanes) to
//! `repose.handoff` there and exits 0, or 2 if that write fails; the running process picks the file
//! up within a quarter of a second, shows its window, brings it forward and applies it as a start-up
//! would. A run with a config in another folder (a test fixture) is its own instance. Safe std
//! only: `File::try_lock`, no Win32 calls.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use eframe::egui;

use crate::handoff::{self, Handoff, hand_off};
use crate::state::AppState;

const LOCK: &str = "repose.lock";
const POLL: Duration = Duration::from_millis(250);

/// This process runs the window, holding the lock while it can; or another process holds it.
pub enum Instance {
	/// The lock is `None` when it could not be opened or taken: this process then runs on its own
	/// with no single-instance rule, never refusing to start.
	Primary {
		_lock: Option<File>,
		dir: PathBuf,
	},
	Secondary {
		dir: PathBuf,
	},
}

/// Takes the lock beside `config`, or reports that another repose holds it.
pub fn acquire(config: &Path) -> Instance {
	let dir = config
		.parent()
		.map_or_else(|| PathBuf::from("."), Path::to_path_buf);
	let _ = fs::create_dir_all(&dir);
	let opened = OpenOptions::new()
		.create(true)
		.truncate(false)
		.write(true)
		.open(dir.join(LOCK));
	let Ok(file) = opened else {
		return Instance::Primary { _lock: None, dir };
	};
	match file.try_lock() {
		Ok(()) => Instance::Primary {
			_lock: Some(file),
			dir,
		},
		Err(TryLockError::WouldBlock) => Instance::Secondary { dir },
		Err(TryLockError::Error(_)) => Instance::Primary { _lock: None, dir },
	}
}

/// The running process's lock and the hand-offs arriving for it.
pub struct Running {
	_instance: Instance,
	rx: Receiver<Handoff>,
}

impl Running {
	/// Applies every hand-off that arrived since the last frame.
	pub fn drain(&self, ctx: &egui::Context, state: &mut AppState) {
		for handoff in self.rx.try_iter().collect::<Vec<_>>() {
			apply(ctx, state, handoff);
		}
	}
}

/// main's step before the window opens. A second launch writes its hand-off (`raw` is the command
/// line, for whether --view was given) and exits here: 0 once it is written, 2 with the reason when
/// it cannot be (Roger 5Q-1 on 0a3048d). The first keeps its instance to listen with. The
/// measurement runs always run alone, so a gate measuring startup while the user's repose is open
/// measures a real start.
pub fn claim(config: &Path, args: &crate::cli::Args, raw: &[String]) -> Option<Instance> {
	let measuring = args.measure_startup.is_some()
		|| args.measure_diff.is_some()
		|| args.measure_lanes.is_some();
	if measuring {
		return None;
	}
	match acquire(config) {
		Instance::Secondary { dir } => {
			let handoff = Handoff {
				select: args.select.clone(),
				view: raw.iter().any(|a| a == "--view").then_some(args.view),
				file: args.file.clone().map(|f| (f, args.inline)),
				open: args.open.clone(),
				lanes: args.lanes,
			};
			if let Err(e) = hand_off(&dir, &handoff) {
				eprintln!(
					"repose: could not hand off to the running repose in {}: {e}",
					dir.display()
				);
				std::process::exit(2);
			}
			std::process::exit(0);
		}
		primary => Some(primary),
	}
}

/// Starts listening for hand-offs once the window's context exists.
pub fn run(instance: Instance, ctx: &egui::Context) -> Running {
	let dir = match &instance {
		Instance::Primary { dir, .. } | Instance::Secondary { dir } => dir.clone(),
	};
	Running {
		rx: listen(dir, ctx.clone()),
		_instance: instance,
	}
}

/// Watches for hand-offs in `dir` on a thread, waking a frame when any arrive. A hand-off already
/// there when it starts is applied, not deleted: a second launch can write it between this
/// process taking the lock and the window existing (Roger 5Q-1 on 0a3048d). Several waiting
/// together are sent in the order they were written.
pub fn listen(dir: PathBuf, ctx: egui::Context) -> Receiver<Handoff> {
	let (tx, rx) = channel();
	std::thread::spawn(move || {
		loop {
			std::thread::sleep(POLL);
			let Ok(arrived) = handoff::take(&dir) else {
				continue;
			};
			if arrived.is_empty() {
				continue;
			}
			for one in arrived {
				if tx.send(one).is_err() {
					return;
				}
			}
			ctx.request_repaint();
		}
	});
	rx
}

/// Shows the window, brings it forward and applies the hand-off as a start-up would. --select goes
/// through `AppState::ask_for`, as at start-up: a listed row is selected at once (a worktree under
/// its expanded parent), and one a scan under way may still list waits for its result, which also
/// leaves Activity so the repository shows when it lands (Roger 5Q-1 on 0a3048d and 6fb4d15). --file and --open take the start-up route too: they are requested, and a scan
/// lands them on the repository once it is selected (5Q-5). --view and --lanes apply at once.
pub fn apply(ctx: &egui::Context, state: &mut AppState, handoff: Handoff) {
	crate::tray::show_window(ctx, state);
	// The folder resolves to the row that holds it, a root is added when it isn't listed, and a
	// folder in no repository changes nothing but the status line (open-in-repose-from-explorer).
	let found = match handoff.select {
		Some(folder) => state.ask_for(ctx, folder),
		None => true,
	};
	if let Some(view) = handoff.view {
		state.view = view;
	}
	if handoff.lanes {
		state.lanes = true;
	}
	// --file and --open belong to the repository asked for, so they are dropped when it resolved
	// to nothing rather than opened on whatever was selected before. They are held for that
	// repository: they open only once it is selected, they wait while a scan adds its root, and a
	// later --select for another repository drops them (`ask_for`; Roger #111735, #111843).
	let wants_open = found && (handoff.file.is_some() || handoff.open.is_some());
	if wants_open {
		if state.requested_selection.is_none()
			&& let Some(target) = state.selected.clone()
		{
			state.start_on(Some(target));
		}
		state.request_open(handoff.file, handoff.open);
		// The request opens when a scan's rows land: a scan whose rows haven't landed yet will
		// do; once they have, even with statuses still being read, a new one is needed
		// (Morticia #111767).
		if !state.discovering {
			state.start_scan(ctx);
		}
	}
	ctx.request_repaint();
}
