//! The one place UI state lives. Discovery and status run on background threads and arrive as
//! messages tagged with a generation; results are merged by repository path so a refresh never
//! resets the selection or scroll. Writes go through one serial queue.

pub mod activity;
#[cfg(test)]
mod activity_start_tests;
mod app_state;
mod ask;
mod backstop;
mod branches;
mod diff;
mod diff_size;
mod files;
#[cfg(test)]
mod handoff_tests;
mod history;
mod history_load;
#[cfg(test)]
mod history_tests;
mod merge;
mod msg;
mod open_request;
mod pins;
pub mod progress;
pub mod progress_lane;
pub mod progress_time;
mod pump;
mod refresh;
mod remote;
mod scan;
mod select;
#[cfg(test)]
mod select_any_folder_tests;
#[cfg(test)]
mod selection_tests;
mod settings;
#[cfg(test)]
mod single_instance_tests;
mod suggest;
#[cfg(test)]
mod ui_a11y_tests;
#[cfg(test)]
mod ui_action_failure_tests;
#[cfg(test)]
mod ui_activity_fit_tests;
#[cfg(test)]
mod ui_activity_focus_tests;
#[cfg(test)]
mod ui_activity_glyph_tests;
#[cfg(test)]
mod ui_activity_grid_tests;
#[cfg(test)]
mod ui_activity_motion_keys_tests;
#[cfg(test)]
mod ui_activity_motion_tests;
#[cfg(test)]
mod ui_activity_pill_tests;
#[cfg(test)]
mod ui_activity_rows_tests;
#[cfg(test)]
mod ui_activity_scale_tests;
#[cfg(test)]
mod ui_activity_tests;
#[cfg(test)]
mod ui_branch_menu_tests;
#[cfg(test)]
mod ui_change_menu_tests;
#[cfg(test)]
mod ui_changes_fold_tests;
#[cfg(test)]
mod ui_close_guard_tests;
#[cfg(test)]
mod ui_close_guard_two_drafts_tests;
#[cfg(test)]
mod ui_commit_outcome_tests;
#[cfg(test)]
mod ui_conflict_stage_tests;
#[cfg(test)]
mod ui_discard_a11y_tests;
#[cfg(test)]
mod ui_discard_tests;
#[cfg(test)]
mod ui_escape_tests;
#[cfg(test)]
mod ui_failure_live_tests;
#[cfg(test)]
mod ui_fetch_tests;
#[cfg(test)]
mod ui_filter_tests;
#[cfg(test)]
mod ui_focus_scroll_keys_tests;
#[cfg(test)]
mod ui_focus_scroll_tests;
#[cfg(test)]
mod ui_focus_tests;
#[cfg(test)]
mod ui_footer_link_tests;
#[cfg(test)]
mod ui_frame;
#[cfg(test)]
mod ui_harness;
#[cfg(test)]
mod ui_header_tests;
#[cfg(test)]
mod ui_history_block_tests;
#[cfg(test)]
mod ui_history_row_tests;
#[cfg(test)]
mod ui_labels_tests;
#[cfg(test)]
mod ui_lanes_tests;
#[cfg(test)]
mod ui_list_measure_tests;
#[cfg(test)]
mod ui_live_tests;
#[cfg(test)]
mod ui_missing_worktree_tests;
#[cfg(test)]
mod ui_origin_link_tests;
#[cfg(test)]
mod ui_outcome_live_tests;
#[cfg(test)]
mod ui_pin_tests;
#[cfg(test)]
mod ui_progress_lanes_tests;
#[cfg(test)]
mod ui_progress_marks_tests;
#[cfg(test)]
mod ui_progress_table_tests;
#[cfg(test)]
mod ui_progress_tests;
#[cfg(test)]
mod ui_pull_push_tests;
#[cfg(test)]
mod ui_refused_notice_tests;
#[cfg(test)]
mod ui_repo_list_tests;
#[cfg(test)]
mod ui_row_activation_tests;
#[cfg(test)]
mod ui_row_clip_tests;
#[cfg(test)]
mod ui_row_focus_tests;
#[cfg(test)]
mod ui_settings_hints_tests;
#[cfg(test)]
mod ui_settings_tests;
#[cfg(test)]
mod ui_suggest_tests;
#[cfg(test)]
mod ui_tests;
#[cfg(test)]
mod ui_theme_tests;
#[cfg(test)]
mod ui_visibility_tests;
mod visibility;
mod writes;

pub use app_state::AppState;
pub use branches::{BranchesMsg, BranchesState};
pub use diff::{DiffContent, DiffMsg, DiffState, FileColours, OpenDiff};
pub use files::{FileContent, FileRev, FileViewState, FilesMsg, FilesState, OpenFile};
pub use history::{HistoryMsg, HistoryState};
pub use merge::find;
pub use msg::{Msg, PendingDiscard, View};
pub use open_request::OpenRequest;
pub use remote::Remote;
pub use settings::{MAX_DEPTH, Mark, SettingsDraft};
pub use suggest::{SuggestNote, SuggestState};
pub use visibility::VisibilityState;
pub use writes::{WriteKind, WriteOutcome, WriteQueue};

/// How often every status is re-read even when the watcher reported nothing.
pub const BACKSTOP: std::time::Duration = std::time::Duration::from_secs(60);
