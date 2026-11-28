//! History's background reads: one page of the log (with the outgoing set on the first page) and
//! one commit's files, each on its own thread, reported back as a HistoryMsg. Split from
//! state/history.rs (audit-reorg-1795321080).

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui;
use repose_core::git::log::{LogScope, read_commit_files, read_log, read_outgoing};

use super::Msg;
use super::history::{HistoryMsg, PageResult};

pub(super) struct PageRequest {
	pub(super) repo: PathBuf,
	pub(super) generation: u64,
	pub(super) skip: usize,
	pub(super) upstream: Option<String>,
	pub(super) scope: LogScope,
}

pub(super) fn spawn_page(req: PageRequest, tx: Sender<Msg>, ctx: egui::Context) {
	std::thread::spawn(move || {
		let PageRequest {
			repo,
			generation,
			skip,
			upstream,
			scope,
		} = req;
		let started = std::time::Instant::now();
		let result = read_log(&repo, skip, scope)
			.map(|commits| {
				// The log call alone, before the outgoing read.
				let git_ms = started.elapsed().as_secs_f64() * 1000.0;
				// The outgoing set is extra; a failure to read it leaves the page standing.
				let outgoing = match (skip, &upstream) {
					(0, Some(u)) => Some(read_outgoing(&repo, u).map_err(|e| e.to_string())),
					_ => None,
				};
				PageResult {
					commits,
					outgoing,
					git_ms,
				}
			})
			.map_err(|e| e.to_string());
		let _ = tx.send(Msg::History(HistoryMsg::Page {
			repo,
			generation,
			skip,
			result,
		}));
		ctx.request_repaint();
	});
}

pub(super) fn spawn_files(repo: PathBuf, hash: String, tx: Sender<Msg>, ctx: egui::Context) {
	std::thread::spawn(move || {
		let result = read_commit_files(&repo, &hash).map_err(|e| e.to_string());
		let _ = tx.send(Msg::History(HistoryMsg::Files { repo, hash, result }));
		ctx.request_repaint();
	});
}
