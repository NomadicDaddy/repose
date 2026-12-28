//! Which versions a `git log --patch` of a repository's version files brings (versions.rs asks for
//! it): the repository's own, never one of its dependencies'.

use super::activity::days_from_date;
use super::versions::{Release, Version};

/// The versions added by a `git log --patch` of version files, in its order.
pub(super) fn parse_patches(bytes: &[u8]) -> Vec<Release> {
	let text = String::from_utf8_lossy(bytes);
	let mut out = Vec::new();
	let mut day = None;
	let mut file = "";
	let mut hunk = Vec::new();
	for line in text.lines() {
		let starts = line.starts_with(['\u{1}', '@']) || line.starts_with("+++ ");
		if !starts {
			hunk.push(line);
			continue;
		}
		out.extend(
			day.map(|day| versions_in(file, &hunk, day))
				.unwrap_or_default(),
		);
		hunk.clear();
		if let Some(date) = line.strip_prefix('\u{1}') {
			day = days_from_date(date);
		} else if line.starts_with("+++ ") {
			file = line.rsplit(['/', ' ']).next().unwrap_or_default().trim();
		}
	}
	out.extend(
		day.map(|day| versions_in(file, &hunk, day))
			.unwrap_or_default(),
	);
	out
}

/// The versions added in one changed place of `file`.
fn versions_in(file: &str, hunk: &[&str], day: i64) -> Vec<Release> {
	let after = hunk
		.iter()
		.filter_map(|l| Some((l.starts_with('+'), l.strip_prefix(['+', ' '])?)));
	let after: Vec<(bool, &str)> = after.map(|(new, l)| (new, l.trim_end())).collect();
	let indent = |l: &str| l.len() - l.trim_start().len();
	// A package.json's own entries are the least indented ones; one level down are others'.
	let entries = after
		.iter()
		.filter(|(_, l)| l.trim_start().starts_with('"'));
	let outermost = entries.map(|(_, l)| indent(l)).min();
	let mut table = None;
	let mut out = Vec::new();
	for (new, line) in after {
		if line.starts_with('[') {
			table = Some(line.trim_matches(['[', ']']));
		}
		let nested = file == "package.json" && Some(indent(line)) != outermost;
		if let Some(version) = version_in(file, table, line).filter(|_| new && !nested) {
			out.push(Release { version, day });
		}
	}
	out
}

/// The version that `line` of `file` gives the repository itself, not one of its dependencies.
fn version_in(file: &str, table: Option<&str>, line: &str) -> Option<Version> {
	match file {
		"VERSION" => Version::parse(line),
		"package.json" => {
			// Only the outermost level: one tab, or up to four spaces.
			let indent = line.len() - line.trim_start().len();
			let outermost =
				line.starts_with('\t') && indent == 1 || !line.starts_with('\t') && indent <= 4;
			let value = line.trim_start().strip_prefix("\"version\"")?;
			outermost
				.then(|| quoted(value.trim_start().strip_prefix(':')?))
				.flatten()
		}
		"Cargo.toml" => {
			let own = matches!(table, None | Some("package" | "workspace.package"));
			let value = line
				.strip_prefix("version")?
				.trim_start()
				.strip_prefix('=')?;
			own.then(|| quoted(value)).flatten()
		}
		_ => {
			let value = line.trim_start().strip_prefix("<Version>")?;
			Version::parse(value.split_once("</Version>")?.0)
		}
	}
}

fn quoted(value: &str) -> Option<Version> {
	let inner = value.trim_start().strip_prefix('"')?;
	Version::parse(inner.split_once('"')?.0)
}

#[cfg(test)]
mod tests {
	use super::{Release, Version, parse_patches};

	fn version(text: &str) -> Version {
		Version::parse(text).unwrap_or_else(|| panic!("no version in {text}"))
	}

	/// Morticia #124311: with two spaces a step, an entry one level down has four, as an outermost one
	/// has with four.
	#[test]
	fn only_the_outermost_version_of_a_package_json_counts() {
		let patch = |step: &str| {
			let nested =
				format!("+{step}\"x\": {{\n+{step}{step}\"version\": \"9.0.0\"\n+{step}}},\n");
			let own = format!(" {step}\"name\": \"x\",\n+{step}\"version\": \"1.0.0\"\n");
			format!("\u{1}2026-01-02\n+++ b/package.json\n@@ -1 +1 @@\n {{\n{nested}{own} }}\n")
		};
		for step in ["\t", "  ", "    "] {
			let found = parse_patches(patch(step).as_bytes());
			let found: Vec<String> = found.iter().map(|r| r.version.to_string()).collect();
			assert_eq!(found, ["v1.0.0"], "{step:?}");
		}
	}

	#[test]
	fn a_dependency_never_counts_as_the_repository_s_own_version() {
		let patch = "\u{1}2026-01-02\n\n+++ b/package.json\n@@ -1 +1 @@\n \t\"name\": \"x\",\n+\t\"version\": \"1.0.0\",\n+\t\t\"version\": \"9.0.0\",\n\
			+++ b/Cargo.toml\n@@ -1 +1 @@\n [package]\n+version = \"1.1.0\"\n [dependencies.serde]\n+version = \"8.0.0\"\n+serde = { version = \"7.0.0\" }\n\
			\u{1}2026-01-03\n+++ b/App.csproj\n@@ -1 +1 @@\n-    <Version>1.1.0</Version>\n+    <Version>1.2.0</Version>\n+++ b/VERSION\n@@ -1 +1 @@\n+1.2.1\r\n";
		let day = 20_455;
		let expected = [
			("1.0.0", day),
			("1.1.0", day),
			("1.2.0", day + 1),
			("1.2.1", day + 1),
		];
		let expected: Vec<Release> = expected
			.iter()
			.map(|(v, day)| Release {
				version: version(v),
				day: *day,
			})
			.collect();
		assert_eq!(parse_patches(patch.as_bytes()), expected);
	}
}
