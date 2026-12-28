//! The application state itself: every field the screens read and the queues and channels the
//! background work reports through. Split from state/mod.rs, which keeps the module list and the
//! re-exports (audit-reorg-1795321080). The five fields sibling modules read and write
//! (backstop.rs, pump.rs, branches.rs and the readers) are pub(in crate::state).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::SystemTime;

use repose_core::config::Config;
use repose_core::model::RepoSummary;

use super::{
	BranchesState, DiffState, FileViewState, FilesState, HistoryState, Msg, OpenRequest,
	PendingDiscard, Remote, SettingsDraft, SuggestState, View, VisibilityState, WriteQueue,
	activity, progress, refresh,
};

pub struct AppState {
	pub config: Config,
	/// The config.toml in use (`--config` or the default), where a pin is saved; None in tests.
	pub config_path: Option<PathBuf>,
	pub repos: Vec<RepoSummary>,
	pub selected: Option<PathBuf>,
	pub selected_file: Option<String>,
	/// The selection moved other than by a click on its row (a key, a start-up or command-line
	/// selection, a vanished repository): the list scrolls it into view once and clears this,
	/// never every frame, which would fight the wheel (Morticia L-2 on 4b39403).
	pub reveal_selected: bool,
	/// A repository opened (true) or closed (false) by its chevron. With no entry the filter
	/// decides: open to matching worktrees while one is typed, closed otherwise. An entry
	/// overrides the filter, so a click always changes the rows (Morticia L-6 on 4dc97d1).
	pub expanded: HashMap<PathBuf, bool>,
	pub filter: String,
	pub focus_filter: bool,
	/// Letters typed with the list focused (Phillip #31623) and when the last arrived: selects the
	/// first visible row whose name starts with them, starting over after a second's pause.
	pub type_ahead: String,
	pub type_ahead_at: Option<std::time::Instant>,
	/// A text box (the Find box, a commit message) had focus on the last frame, so typed letters
	/// are its own and never move the selection. Each frame clears it and the boxes set it.
	pub text_focus: bool,
	/// A row of the Branches tab had focus on the last frame, so Up and Down move within that
	/// list and leave the repository selection where it is (branches-list clause 5).
	pub rows_focus: bool,
	pub scanning: bool,
	/// This scan's discovery result hasn't landed yet. `scanning` stays true until every status
	/// is read; a --select waits for the scan only while this is true (Morticia #111741).
	pub discovering: bool,
	pub checked_at: Option<SystemTime>,
	/// When the last backstop pass or scan finished (or the app started, before the first).
	pub(in crate::state) backstop_at: Option<std::time::Instant>,
	/// A backstop pass is reading statuses right now; the next waits for it.
	pub(in crate::state) backstop_running: bool,
	/// Configured roots that were not directories at the last scan.
	pub missing_roots: Vec<PathBuf>,
	/// Minutes east of UTC as of the last scan; None shows the clock in UTC.
	pub utc_offset: Option<i32>,
	/// One draft per repository, so a message follows its repository and not the selection.
	pub commit_messages: HashMap<PathBuf, String>,
	/// Each repository's last good Fetch or Pull, for its "Fetched HH:MM"; kept across Refresh.
	pub fetched: HashMap<PathBuf, std::time::SystemTime>,
	/// The repositories whose unsaved draft held up a window close, while the question is open.
	pub close_prompt: Option<Vec<String>>,
	/// The user chose to close without committing; the next close request goes through.
	pub close_confirmed: bool,
	/// The tray icon is shown, the window is hidden to it, a Quit is under way (close-to-tray).
	pub tray: crate::tray::TrayState,
	/// The settings screen's draft while it is open (settings-screen).
	pub settings: Option<SettingsDraft>,
	pub writes: WriteQueue,
	pub pending_discard: Option<PendingDiscard>,
	pub view: View,
	pub history: HashMap<PathBuf, HistoryState>,
	/// History's lanes over every ref (branch-graph-lanes): off at start, kept for the session.
	pub lanes: bool,
	/// The Branches tab per repository, read when the tab first shows it.
	pub branches: HashMap<PathBuf, BranchesState>,
	/// The diff open in the right pane, if any.
	pub diff: Option<DiffState>,
	/// Counts every diff read ever started, so a result from a diff closed and replaced by
	/// another can never match the new one's generation.
	pub(crate) diff_serial: u64,
	/// The Files tab per repository: its revision and tree.
	pub files: HashMap<PathBuf, FilesState>,
	/// The file open read-only in the right pane, if any; never together with `diff`.
	pub file_view: Option<FileViewState>,
	pub(crate) file_serial: u64,
	/// A repository asked for on the command line, applied when discovery first lists it.
	pub requested_selection: Option<PathBuf>,
	/// Repositories asked for with --select during a scan, oldest first, whose folders are added to
	/// the roots if that scan does not list them (open-in-repose-from-explorer clause 2).
	pub unlisted: Vec<PathBuf>,
	/// What the last --select did, on the status line: a root added or a submodule shown as its
	/// parent.
	pub select_note: Option<String>,
	/// Why the last --select opened nothing, in the notice across the top of the window until it
	/// is dismissed or another repository is selected.
	pub refused: Option<String>,
	/// --file and --open, held for the repository they were asked for until a scan selects it.
	pub open_request: Option<OpenRequest>,
	/// The last external action's failure, shown under the repository header until the next
	/// action succeeds.
	pub notice: Option<String>,
	/// Origins read so far: a URL, none, or why the read failed. Cleared by Refresh.
	pub remotes: HashMap<PathBuf, Remote>,
	/// Repositories whose origin is being read right now.
	pub(crate) remote_reads: HashSet<PathBuf>,
	/// The file-system watcher, its channel and its status-line note.
	pub(crate) watching: refresh::Watching,
	/// The Activity screen across every repository (activity-screen).
	pub activity: activity::ActivityState,
	/// The Progress screen across every repository (progress-screen).
	pub progress: progress::ProgressState,
	/// Origins' visibility, per remote URL, from the user's Check visibility (remote-visibility).
	pub visibility: VisibilityState,
	/// Suggest message's runs, answers and notes per repository (ai-commit-message-suggestions).
	pub suggest: SuggestState,
	pub(in crate::state) generation: u64,
	pub(in crate::state) tx: Sender<Msg>,
	pub(in crate::state) rx: Receiver<Msg>,
}

impl AppState {
	pub fn new(config: Config) -> Self {
		let (tx, rx) = channel();
		let missing_roots = repose_core::config::missing_roots(&config);
		Self {
			config,
			config_path: None,
			missing_roots,
			repos: Vec::new(),
			selected: None,
			selected_file: None,
			reveal_selected: false,
			expanded: HashMap::new(),
			filter: String::new(),
			focus_filter: false,
			type_ahead: String::new(),
			type_ahead_at: None,
			text_focus: false,
			rows_focus: false,
			scanning: false,
			discovering: false,
			checked_at: None,
			backstop_at: None,
			backstop_running: false,
			utc_offset: None,
			commit_messages: HashMap::new(),
			fetched: HashMap::new(),
			close_prompt: None,
			close_confirmed: false,
			tray: crate::tray::TrayState::default(),
			settings: None,
			writes: WriteQueue::default(),
			pending_discard: None,
			view: View::Changes,
			history: HashMap::new(),
			lanes: false,
			branches: HashMap::new(),
			diff: None,
			diff_serial: 0,
			files: HashMap::new(),
			file_view: None,
			file_serial: 0,
			requested_selection: None,
			unlisted: Vec::new(),
			select_note: None,
			refused: None,
			open_request: None,
			notice: None,
			remotes: HashMap::new(),
			remote_reads: HashSet::new(),
			watching: refresh::Watching::default(),
			activity: activity::ActivityState::default(),
			progress: progress::ProgressState::default(),
			visibility: VisibilityState::default(),
			suggest: SuggestState::default(),
			generation: 0,
			tx,
			rx,
		}
	}

	/// Whether the discard question, the close question or settings stands. A Modal blocks pointer
	/// and focus behind it, not raw keys, so a key it answers (Escape) must not act behind it.
	pub fn modal_open(&self) -> bool {
		self.pending_discard.is_some() || self.close_prompt.is_some() || self.settings.is_some()
	}

	/// For work done on a thread that has something to report back (a failed external action).
	pub(crate) fn sender(&self) -> Sender<Msg> {
		self.tx.clone()
	}
}
