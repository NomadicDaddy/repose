//! What a version brought, as its changelog says it (progress-screen clause 7): the first entries
//! of that version's section in the main branch's CHANGELOG.md, read only when someone asks.

use std::path::Path;

use super::commands::{Cancel, GitError, Verb, run_long};
use super::versions::{Version, main_branch};

const ENTRIES: usize = 3;
const FILES: [&str; 2] = ["CHANGELOG.md", "docs/CHANGELOG.md"];

/// Up to three entries of `version`'s section; none when there is no changelog or no such section.
pub fn read_notes(repo: &Path, version: Version, cancel: &Cancel) -> Result<Vec<String>, GitError> {
	let Some((_, tip)) = main_branch(repo, cancel)? else {
		return Ok(Vec::new());
	};
	for file in FILES {
		match run_long(repo, Verb::Show, &[&format!("{tip}:{file}")], cancel) {
			Ok(bytes) => {
				let notes = parse_notes(&String::from_utf8_lossy(&bytes), version);
				if !notes.is_empty() {
					return Ok(notes);
				}
			}
			Err(GitError::Failed { .. }) => {}
			Err(e) => return Err(e),
		}
	}
	Ok(Vec::new())
}

/// The entries under the heading that names `version`, as plain text.
fn parse_notes(text: &str, version: Version) -> Vec<String> {
	let names = |line: &str| {
		line.split(|c: char| c.is_whitespace() || "[]()".contains(c))
			.any(|word| Version::parse(word) == Some(version))
	};
	let mut lines = text
		.lines()
		.skip_while(|l| !(l.starts_with("## ") && names(l)));
	lines.next();
	let mut notes: Vec<String> = Vec::new();
	let mut open = false;
	for line in lines.take_while(|l| !l.starts_with("## ")) {
		if let Some(entry) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
			if notes.len() == ENTRIES {
				break;
			}
			notes.push(entry.trim().to_string());
			open = true;
		} else if open && line.starts_with(' ') && !line.trim_start().starts_with(['-', '*']) {
			if let Some(last) = notes.last_mut() {
				last.push(' ');
				last.push_str(line.trim());
			}
		} else {
			open = false;
		}
	}
	notes.iter().map(|n| plain(n)).collect()
}

/// Markdown's emphasis and code marks taken out, and a link reduced to its words.
fn plain(text: &str) -> String {
	let mut out = String::new();
	let mut rest = text;
	while let Some(at) = rest.find("](") {
		let (before, after) = rest.split_at(at);
		out.push_str(before);
		rest = after.split_once(')').map_or("", |(_, tail)| tail);
	}
	out.push_str(rest);
	out.replace("**", "").replace(['`', '['], "")
}

#[cfg(test)]
mod tests {
	use super::{Version, parse_notes};

	#[test]
	fn the_first_three_entries_of_the_section_are_plain_text() {
		let text = "# Changelog\n\n## [Unreleased]\n\n- not yet\n\n## [1.2.0] - 2026-01-02\n\n### Added\n\n\
			- **Bold** and `code`, with\n  a second line and [a link](https://example.invalid).\n  - a detail\n- Two\n\n### Fixed\n\n* Three\n- Four\n\n## 1.1.0\n\n- Old\n";
		let notes = |v: &str| {
			let version = Version::parse(v).unwrap_or_else(|| panic!("{v}"));
			parse_notes(text, version)
		};
		let first = "Bold and code, with a second line and a link.";
		assert_eq!(notes("1.2.0"), [first, "Two", "Three"]);
		assert_eq!(notes("1.1.0"), ["Old"]);
		assert!(notes("1.0.0").is_empty());
	}
}
