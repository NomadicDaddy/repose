//! open-in-repose-from-explorer clause 2 (Morticia #111453, Roger #111505): launches that hand off
//! together all reach the running window. `repose.handoff` takes appended, framed records under a
//! lock, so a second launch never replaces the first, a launch never lands between the window's
//! read and its clear, and a write that stops part-way costs only its own record.

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::handoff::{HANDOFF, Handoff, frames, hand_off, take};
use crate::single_instance::listen;

fn folder(label: &str) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("repose-{label}-{}", std::process::id()));
	let _ = fs::remove_dir_all(&dir);
	fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{label}: {e}"));
	dir
}

fn select(path: &str) -> Handoff {
	Handoff {
		select: Some(PathBuf::from(path)),
		..Handoff::default()
	}
}

/// The race as it happens: two launches write before the window's next poll. Before the change
/// the second rename replaced the first file, and only B arrived.
#[test]
fn two_launches_before_the_window_reads_both_arrive_in_order() {
	let dir = folder("handoff-race");
	for path in ["D:\\fx\\a", "D:\\fx\\b"] {
		hand_off(&dir, &select(path)).unwrap_or_else(|e| panic!("hand off: {e}"));
	}
	let rx = listen(dir.clone(), egui::Context::default());
	let mut arrived = Vec::new();
	let deadline = Instant::now() + Duration::from_secs(5);
	while arrived.len() < 2 && Instant::now() < deadline {
		if let Ok(h) = rx.recv_timeout(Duration::from_millis(100)) {
			arrived.push(h.select);
		}
	}
	let _ = fs::remove_dir_all(&dir);
	assert_eq!(
		arrived,
		[
			Some(PathBuf::from("D:\\fx\\a")),
			Some(PathBuf::from("D:\\fx\\b"))
		]
	);
}

/// A launch that writes while the window holds the lock waits for it, and is read next time rather
/// than cleared unread.
#[test]
fn a_launch_during_the_windows_read_waits_and_is_kept() {
	let dir = folder("handoff-held");
	let held = OpenOptions::new()
		.create(true)
		.truncate(false)
		.write(true)
		.open(dir.join(HANDOFF))
		.unwrap_or_else(|e| panic!("open: {e}"));
	held.lock().unwrap_or_else(|e| panic!("lock: {e}"));
	let writer_dir = dir.clone();
	let writer = std::thread::spawn(move || hand_off(&writer_dir, &select("D:\\fx\\c")));
	std::thread::sleep(Duration::from_millis(300));
	assert!(!writer.is_finished(), "the launch waits for the lock");
	held.unlock().unwrap_or_else(|e| panic!("unlock: {e}"));
	drop(held);
	let written = writer.join().unwrap_or_else(|_| panic!("writer panicked"));
	assert!(written.is_ok(), "{written:?}");
	let got = take(&dir).unwrap_or_else(|e| panic!("take: {e}"));
	let again = take(&dir).unwrap_or_else(|e| panic!("take: {e}"));
	let _ = fs::remove_dir_all(&dir);
	assert_eq!(got, [select("D:\\fx\\c")]);
	assert!(again.is_empty(), "the read cleared what it took");
}

/// Roger #111505: a write that stopped part-way, with no newline after its last line, between two
/// whole records, loses only itself. Its `lanes=1` must not leak into the record after it.
#[test]
fn a_record_cut_short_is_dropped_and_the_records_around_it_are_kept() {
	let dir = folder("handoff-partial");
	hand_off(&dir, &select("D:\\fx\\before")).unwrap_or_else(|e| panic!("{e}"));
	let mut file = OpenOptions::new()
		.append(true)
		.open(dir.join(HANDOFF))
		.unwrap_or_else(|e| panic!("open: {e}"));
	std::io::Write::write_all(&mut file, b"begin\nlanes=1\nselect=D:\\fx\\cut")
		.unwrap_or_else(|e| panic!("{e}"));
	drop(file);
	hand_off(&dir, &select("D:\\fx\\after")).unwrap_or_else(|e| panic!("{e}"));
	let got = take(&dir).unwrap_or_else(|e| panic!("take: {e}"));
	let _ = fs::remove_dir_all(&dir);
	assert_eq!(got, [select("D:\\fx\\before"), select("D:\\fx\\after")]);
	assert!(
		frames("select=D:\\fx\\loose\nend\n").is_empty(),
		"no begin line, no record"
	);
}
