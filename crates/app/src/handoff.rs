//! The `repose.handoff` file a second launch writes for the running repose (close-to-tray clause
//! 5). Every launch appends one framed record under an exclusive lock, and the running process
//! takes the lock, reads every record and empties the file, so two launches that arrive together
//! both get through: neither replaces the other, and none lands between the read and the clear
//! (open-in-repose-from-explorer clause 2, Morticia #111453). Safe std only: `File::try_lock`.
//!
//! The file has one writer, `hand_off` (a second launch, through `single_instance::claim`), and one
//! reader, `take` (the running window's listener thread, whose first read also picks up what was
//! written before the window existed). Both take the lock, nothing else opens the file, and
//! nothing removes it on exit (Morticia #111506).

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::state::View;

pub const HANDOFF: &str = "repose.handoff";
const BEGIN: &str = "begin";
const END: &str = "end";
/// How long either side waits for the other's lock. Each holds it only for one small read or
/// write, so reaching this means the holder is stuck; a launch then exits 2 having written nothing
/// rather than hang with it (Morticia #111506).
pub const WAIT: Duration = Duration::from_secs(5);
/// The most records one read applies, the latest ones: a file that grew while no window was
/// reading it never adds dozens of roots at the next start (Morticia #111506).
pub const MOST: usize = 32;

/// What a second launch asked the running process for: every flag a start-up acts on, so a launch
/// does the same whether or not repose is already running (Roger 5Q-5 on 0a3048d).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Handoff {
	pub select: Option<PathBuf>,
	pub view: Option<View>,
	/// `--file` and whether `--inline` came with it.
	pub file: Option<(String, bool)>,
	pub open: Option<String>,
	pub lanes: bool,
}

fn open(dir: &Path) -> std::io::Result<File> {
	OpenOptions::new()
		.create(true)
		.truncate(false)
		.read(true)
		.write(true)
		.open(dir.join(HANDOFF))
}

/// Takes `file`'s exclusive lock, waiting at most `wait` for whoever holds it.
fn lock_within(file: &File, wait: Duration) -> std::io::Result<()> {
	let until = Instant::now() + wait;
	loop {
		match file.try_lock() {
			Ok(()) => return Ok(()),
			Err(TryLockError::Error(e)) => return Err(e),
			Err(TryLockError::WouldBlock) if Instant::now() >= until => {
				return Err(std::io::Error::new(
					std::io::ErrorKind::TimedOut,
					format!("{HANDOFF} stayed locked for {} s", wait.as_secs()),
				));
			}
			Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
		}
	}
}

/// Appends `handoff` for the running process as one framed record, holding the file's lock for the
/// whole write so the reader never sees half of it. A write that fails part-way leaves a frame with
/// no end line, which `frames` drops without losing the records around it (Roger #111505).
pub fn hand_off(dir: &Path, handoff: &Handoff) -> std::io::Result<()> {
	hand_off_within(dir, handoff, WAIT)
}

/// `hand_off` with its own limit on the wait for the lock; at the limit nothing is written.
pub fn hand_off_within(dir: &Path, handoff: &Handoff, wait: Duration) -> std::io::Result<()> {
	let mut file = open(dir)?;
	lock_within(&file, wait)?;
	file.seek(SeekFrom::End(0))?;
	let written = file.write_all(format!("\n{BEGIN}\n{}{END}\n", encode(handoff)).as_bytes());
	let flushed = written.and_then(|()| file.flush());
	let _ = file.unlock();
	flushed
}

/// Takes the complete records waiting in `dir`, oldest first and at most the latest `MOST`, and
/// empties the file under the same lock, so a launch that writes after the read waits for the
/// clear and is read next time. The file is emptied before the records are applied: a window that
/// dies in between loses those selections, which a relaunch asks for again. That is accepted
/// rather than keeping the lock across the apply (Morticia #111506).
pub fn take(dir: &Path) -> std::io::Result<Vec<Handoff>> {
	if !dir.join(HANDOFF).exists() {
		return Ok(Vec::new());
	}
	let mut file = open(dir)?;
	lock_within(&file, WAIT)?;
	let mut bytes = Vec::new();
	let read = file.read_to_end(&mut bytes);
	let cleared = read.and_then(|_| file.set_len(0));
	let _ = file.unlock();
	cleared?;
	let mut records = frames(&String::from_utf8_lossy(&bytes));
	let extra = records.len().saturating_sub(MOST);
	records.drain(..extra);
	Ok(records)
}

/// The records in `text` that have both their begin and end lines. A begin line starts a new
/// record whatever came before it, so an unfinished record is dropped and the next one is kept.
pub fn frames(text: &str) -> Vec<Handoff> {
	let mut out = Vec::new();
	let mut current: Option<String> = None;
	for line in text.lines() {
		match line {
			BEGIN => current = Some(String::new()),
			END => {
				if let Some(body) = current.take() {
					out.push(decode(&body));
				}
			}
			_ => {
				if let Some(body) = &mut current {
					body.push_str(line);
					body.push('\n');
				}
			}
		}
	}
	out
}

pub fn encode(handoff: &Handoff) -> String {
	let mut text = String::new();
	if let Some(select) = &handoff.select {
		text.push_str(&format!("select={}\n", select.display()));
	}
	if let Some(view) = handoff.view {
		text.push_str(&format!("view={}\n", view_name(view)));
	}
	if let Some((file, inline)) = &handoff.file {
		text.push_str(&format!("file={file}\n"));
		if *inline {
			text.push_str("inline=1\n");
		}
	}
	if let Some(open) = &handoff.open {
		text.push_str(&format!("open={open}\n"));
	}
	if handoff.lanes {
		text.push_str("lanes=1\n");
	}
	text
}

pub fn decode(text: &str) -> Handoff {
	let mut handoff = Handoff::default();
	let mut inline = false;
	for line in text.lines() {
		match line.split_once('=') {
			Some(("select", path)) if !path.is_empty() => {
				handoff.select = Some(PathBuf::from(path))
			}
			Some(("view", name)) => handoff.view = crate::cli::view(Some(name)).ok(),
			Some(("file", path)) if !path.is_empty() => handoff.file = Some((path.into(), false)),
			Some(("inline", "1")) => inline = true,
			Some(("open", path)) if !path.is_empty() => handoff.open = Some(path.into()),
			Some(("lanes", "1")) => handoff.lanes = true,
			_ => {}
		}
	}
	if let Some((_, i)) = &mut handoff.file {
		*i = inline;
	}
	handoff
}

fn view_name(view: View) -> &'static str {
	match view {
		View::Changes => "changes",
		View::History => "history",
		View::Files => "files",
		View::Branches => "branches",
	}
}
