//! The `repose.handoff` file a second launch writes for the running repose (close-to-tray clause
//! 5). Every launch appends one framed record under an exclusive lock, and the running process
//! takes the lock, reads every record and empties the file, so two launches that arrive together
//! both get through: neither replaces the other, and none lands between the read and the clear
//! (open-in-repose-from-explorer clause 2, Morticia #111453). Safe std only: `File::lock`.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::state::View;

pub const HANDOFF: &str = "repose.handoff";
const BEGIN: &str = "begin";
const END: &str = "end";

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

/// Appends `handoff` for the running process as one framed record, holding the file's lock for the
/// whole write so the reader never sees half of it. A write that fails part-way leaves a frame with
/// no end line, which `frames` drops without losing the records around it (Roger #111505).
pub fn hand_off(dir: &Path, handoff: &Handoff) -> std::io::Result<()> {
	let mut file = open(dir)?;
	file.lock()?;
	file.seek(SeekFrom::End(0))?;
	let written = file.write_all(format!("\n{BEGIN}\n{}{END}\n", encode(handoff)).as_bytes());
	let flushed = written.and_then(|()| file.flush());
	let _ = file.unlock();
	flushed
}

/// Takes every complete record waiting in `dir`, oldest first, and empties the file under the
/// same lock, so a launch that writes after the read waits for the clear and is read next time.
pub fn take(dir: &Path) -> std::io::Result<Vec<Handoff>> {
	if !dir.join(HANDOFF).exists() {
		return Ok(Vec::new());
	}
	let mut file = open(dir)?;
	file.lock()?;
	let mut bytes = Vec::new();
	let read = file.read_to_end(&mut bytes);
	let cleared = read.and_then(|_| file.set_len(0));
	let _ = file.unlock();
	cleared?;
	Ok(frames(&String::from_utf8_lossy(&bytes)))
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
