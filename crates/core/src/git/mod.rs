//! Everything that talks to the installed `git`. `commands` is the only module that spawns it.

pub mod activity;
pub mod branches;
mod cancel;
pub mod commands;
pub mod diff;
pub mod error;
pub mod history;
pub(crate) mod kill;
#[cfg(windows)]
mod kill_windows;
pub mod lines;
pub mod log;
pub mod markers;
pub mod network;
pub mod own;
pub mod parse;
pub mod pool;
mod push;
pub mod release_notes;
pub mod remote;
pub mod status;
mod tail;
pub mod tree;
mod verb;
mod version_files;
pub mod versions;
pub mod write;

pub use commands::{Cancel, GitError, Verb, run};
pub use status::{read_status, read_status_into};
