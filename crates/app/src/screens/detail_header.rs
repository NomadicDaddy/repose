//! The detail pane header's path and remotes lines (detail.rs): each wraps only at a separator, so
//! a long path or URL never breaks inside a folder or host name, and the origin line links to its
//! page when it has one.

use eframe::egui::{self, FontFamily, RichText, Ui};
use repose_core::git::remote::{display_url, https_page};

use super::a11y;
use crate::state::Remote;
use crate::theme::*;

/// One line per configured remote, `<name> · <url>`, with the push URL in parentheses when it
/// differs; nothing while the list is being read or when no remote is configured (Phillip
/// #31822: show remotes if configured), and the failure when git could not list them. The
/// origin line is a link to the page Open remote page opens, when https_page gives one, with
/// that page as its tooltip; every other line, and an origin with no page, is plain text
/// (header-origin-link, Phillip #33224 and #33453).
pub(super) fn remotes(ui: &mut Ui, remote: Option<&Remote>) {
	match remote {
		None => {}
		Some(Ok(list)) => {
			for entry in list {
				let mut line = format!("{} · {}", entry.name, display_url(&entry.url));
				if let Some(push) = &entry.push_url {
					line.push_str(&format!(" (push {})", display_url(push)));
				}
				// Broken only at separators, so a long URL never wraps inside a folder or host
				// name; still one widget, so a link keeps one click target and tooltip
				// (header-remote-url-wraps-at-separator).
				let font = egui::FontId::new(TEXT_SMALL, FontFamily::Monospace);
				let shown = wrap_at_separators(ui, &line, &font);
				let text = RichText::new(shown)
					.size(TEXT_SMALL)
					.family(FontFamily::Monospace);
				let page = (entry.name == "origin")
					.then(|| https_page(&entry.url))
					.flatten();
				match page {
					Some(page) => {
						let tip = format!("Open {page}");
						// egui's Link wraps at the pane's width by default, which could break
						// inside a piece wider than the pane; the breaks are all ours (Roger on
						// 7a72a92).
						let link = ui
							.scope(|ui| {
								ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
								ui.add(egui::Link::new(text.color(ACCENT)))
							})
							.inner;
						// A screen reader hears the line whole, not broken where it wraps.
						a11y::control(&link, egui::Role::Link, None, &line);
						if link.on_hover_text(tip).clicked() {
							ui.ctx().open_url(egui::OpenUrl::new_tab(page));
						}
					}
					None => {
						ui.add(
							egui::Label::new(text.color(MUTED))
								.wrap_mode(egui::TextWrapMode::Extend),
						);
					}
				}
			}
		}
		Some(Err(e)) => {
			ui.label(
				RichText::new(format!("Remotes could not be read: {e}"))
					.size(TEXT_SMALL)
					.color(WARN),
			);
		}
	}
}

/// `line` with a line break before each separator-ended piece that would not fit the row's width,
/// so it wraps only after a "/" or "\": never inside a folder or host name. A single piece wider
/// than the pane stays whole on its own line.
fn wrap_at_separators(ui: &Ui, line: &str, font: &egui::FontId) -> String {
	let room = ui.available_width();
	let mut out = String::new();
	let mut used = 0.0;
	for piece in separator_pieces(line) {
		let w = ui
			.painter()
			.layout_no_wrap(piece.clone(), font.clone(), egui::Color32::WHITE)
			.size()
			.x;
		if used > 0.0 && used + w > room {
			out.push('\n');
			used = 0.0;
		}
		out.push_str(&piece);
		used += w;
	}
	out
}

/// `line` cut after each run of separators: "a/b\\c" is "a/", "b\\", "c". A run is one cut, so
/// "https://" never splits between its slashes (Morticia Low on 7a72a92).
fn separator_pieces(line: &str) -> Vec<String> {
	let is_separator = |c: char| c == '/' || c == '\\';
	let mut pieces = Vec::new();
	let mut piece = String::new();
	let mut chars = line.chars().peekable();
	while let Some(c) = chars.next() {
		piece.push(c);
		if is_separator(c) && !chars.peek().is_some_and(|&next| is_separator(next)) {
			pieces.push(std::mem::take(&mut piece));
		}
	}
	if !piece.is_empty() {
		pieces.push(piece);
	}
	pieces
}

/// The header's path, wrapping only at a separator: one unwrapped piece per folder, each ending in
/// its separator, in a wrapping row with no gaps. A plain label broke inside a folder name
/// (design-polish clause 8). A single folder wider than the pane still overflows on its own line.
pub(super) fn path_line(ui: &mut Ui, path: &str) {
	// No gaps between pieces, and no widget-row minimum between wrapped lines: without these the
	// lines sat a widget row apart, 26 px for 13 px text (seen at --scale 1.5). The wrapped layout
	// reads its row height when it starts, so the spacing is set in a scope around it.
	ui.scope(|ui| {
		let spacing = ui.spacing_mut();
		spacing.item_spacing = egui::vec2(0.0, 0.0);
		spacing.interact_size.y = 0.0;
		ui.horizontal_wrapped(|ui| {
			let mut piece = String::new();
			for c in path.chars() {
				piece.push(c);
				if c == '\\' || c == '/' {
					path_piece(ui, &std::mem::take(&mut piece));
				}
			}
			if !piece.is_empty() {
				path_piece(ui, &piece);
			}
		});
	});
}

fn path_piece(ui: &mut Ui, piece: &str) {
	ui.add(
		egui::Label::new(
			RichText::new(piece)
				.size(TEXT_SMALL)
				.color(MUTED)
				.family(FontFamily::Monospace),
		)
		.wrap_mode(egui::TextWrapMode::Extend),
	);
}

#[cfg(test)]
mod tests {
	use super::separator_pieces;

	/// A run of separators is one cut, so a wrap can never split "https://" or a UNC "\server".
	#[test]
	fn a_line_is_cut_after_each_run_of_separators() {
		assert_eq!(
			separator_pieces("origin · https://host/a/b.git"),
			["origin · https://", "host/", "a/", "b.git"]
		);
		assert_eq!(
			separator_pieces(r"\\server\share\x"),
			[r"\\", r"server\", r"share\", "x"]
		);
		assert_eq!(separator_pieces("plain"), ["plain"]);
	}
}
