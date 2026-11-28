//! The bottom row: build information at the right, in the same form as Summon's status bar
//! (Phillip #31631, #56423). The version is the crate's; the commit, build id and build time are
//! stamped by build.rs. The line links back to the project, as Summon's footer does
//! (footer-repository-link, Phillip via Steward #63334): to repose's page on beazley.org, which
//! links on to the repository (Phillip #72950).

use eframe::egui::{
	self, CursorIcon, Event, Id, Key, PointerButton, Rect, Role, Sense, Stroke, Ui,
};

use super::a11y;
use crate::platform::Zone;
use crate::theme::*;

pub const FOOTER_HEIGHT: f32 = 22.0;

/// The page the build line opens. A constant: never read from a repository, the config or the
/// build, so the line can only ever hand this one address to the browser (assertion A1).
pub const PROJECT_PAGE: &str = "https://beazley.org/projects/repose/";

/// `repose v1.9.1 cb72b8a · build 3f2a9c01de · 2026-11-17 12:21:04 CST`. A build outside a
/// checkout reads `unknown` for the commit, and one with uncommitted tracked changes carries
/// `+dirty`. The time is the build instant in the zone the last scan read.
pub fn build_info(zone: Option<&Zone>) -> String {
	let secs = env!("REPOSE_BUILT_SECS").parse::<i64>().unwrap_or(0);
	format!(
		"repose v{} {} · build {} · {}",
		env!("CARGO_PKG_VERSION"),
		env!("REPOSE_COMMIT"),
		env!("REPOSE_BUILD_ID"),
		stamp(secs, zone)
	)
}

/// `YYYY-MM-DD HH:MM:SS` and the zone: its abbreviation when it has a well-known one, its offset
/// from UTC otherwise, and UTC itself when no zone was read. Every form names the same instant.
fn stamp(secs: i64, zone: Option<&Zone>) -> String {
	let Some(zone) = zone else {
		return format!("{} UTC", civil(secs));
	};
	let local = civil(secs + i64::from(zone.offset_min) * 60);
	match &zone.abbrev {
		Some(abbrev) => format!("{local} {abbrev}"),
		None => {
			let (sign, minutes) = if zone.offset_min < 0 {
				('-', -zone.offset_min)
			} else {
				('+', zone.offset_min)
			};
			format!("{local} UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60)
		}
	}
}

/// Seconds since the epoch to `YYYY-MM-DD HH:MM:SS` (Howard Hinnant's civil-date algorithm).
fn civil(secs: i64) -> String {
	let days = secs.div_euclid(86_400);
	let rem = secs.rem_euclid(86_400);
	let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z.rem_euclid(146_097);
	let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = doy - (153 * mp + 2) / 5 + 1;
	let mo = if mp < 10 { mp + 3 } else { mp - 9 };
	let y = yoe + era * 400 + i64::from(mo <= 2);
	format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02}")
}

/// The bottom row's frame, drawn first so it spans the window under both panes. It returns the
/// rect its content goes in; [`link`] fills it after the panes, so Tab reaches the build line
/// last, after everything above it, rather than first.
pub fn show(root: &mut Ui) -> Rect {
	egui::Panel::bottom("footer")
		.exact_size(FOOTER_HEIGHT)
		.resizable(false)
		.frame(
			egui::Frame::new()
				.fill(BG_PANEL.get())
				.stroke(egui::Stroke::new(1.0, LINE_SOFT))
				.inner_margin(egui::Margin::symmetric(10, 0)),
		)
		.show(root, |ui| ui.max_rect())
		.inner
}

/// The build line, at the right of the row [`show`] reserved.
pub fn link(root: &mut Ui, area: Rect) {
	let zone = crate::platform::cached_zone();
	let mut ui = root.new_child(
		egui::UiBuilder::new()
			.max_rect(area)
			.layout(egui::Layout::right_to_left(egui::Align::Center)),
	);
	build_link(&mut ui, build_info(zone.as_ref()));
}

/// The build line's widget id, fixed so an assistive technology's Click can target it.
pub fn link_id() -> Id {
	Id::NULL.with("footer-build-link")
}

/// The build line as a link, styled the way Summon's is: muted at rest with no underline; on
/// hover the brighter text colour, an underline and the pointing hand, with the destination as
/// its tooltip. A click, a screen reader's Click, or a fresh press of Enter or Space with it
/// focused hands [`PROJECT_PAGE`] to the OS browser through the same call Open remote page uses,
/// and does nothing else. Tab reaches it, its focus shows the accent outline every focused control
/// uses, and a screen reader hears a link named by the line.
fn build_link(ui: &mut Ui, text: String) {
	let font = egui::FontId::proportional(TEXT_SMALL);
	let galley = ui.painter().layout_no_wrap(text.clone(), font, MUTED.get());
	let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
	let response = ui.interact(rect, link_id(), Sense::click());
	let colour = if response.hovered() {
		TEXT.get()
	} else {
		MUTED.get()
	};
	let painter = ui.painter();
	painter.galley_with_override_text_color(rect.min, galley, colour);
	if response.hovered() {
		painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, colour));
		ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
	}
	if response.has_focus() {
		painter.rect_stroke(
			rect.expand(2.0),
			RADIUS,
			Stroke::new(1.0, ACCENT.get()),
			egui::StrokeKind::Inside,
		);
	}
	a11y::control(&response, Role::Link, None, &text);
	let response = response.on_hover_text(PROJECT_PAGE);
	// Not `clicked()`: egui 0.37 counts a key repeat as a fresh Enter or Space, so a held key
	// would hand the page off again every repeat frame (Roger 5Q-1 on 06e73a8). One hand-off per
	// press: the pointer's click, a screen reader's Click, or a press that is not a repeat.
	let fresh_key = response.has_focus()
		&& ui.input(|i| {
			i.events.iter().any(|e| {
				matches!(
					e,
					Event::Key {
						key: Key::Enter | Key::Space,
						pressed: true,
						repeat: false,
						..
					}
				)
			})
		});
	let assistive =
		ui.input(|i| i.has_accesskit_action_request(link_id(), egui::accesskit::Action::Click));
	if response.clicked_by(PointerButton::Primary) || fresh_key || assistive {
		ui.ctx().open_url(egui::OpenUrl::new_tab(PROJECT_PAGE));
	}
}

#[cfg(test)]
mod tests {
	use super::{Zone, build_info, stamp};

	/// 2026-11-15 05:36:58 UTC, which Summon's footer shows as 2026-11-14 23:36:58 CST.
	const BUILT: i64 = 1_794_721_018;

	fn zone(offset_min: i32, abbrev: Option<&str>) -> Zone {
		Zone {
			offset_min,
			abbrev: abbrev.map(str::to_string),
		}
	}

	#[test]
	fn local_time_with_the_zone_abbreviation() {
		assert_eq!(
			stamp(BUILT, Some(&zone(-360, Some("CST")))),
			"2026-11-14 23:36:58 CST"
		);
	}

	#[test]
	fn an_unnamed_zone_shows_its_offset() {
		assert_eq!(
			stamp(BUILT, Some(&zone(330, None))),
			"2026-11-15 11:06:58 UTC+05:30"
		);
		assert_eq!(
			stamp(BUILT, Some(&zone(-300, None))),
			"2026-11-15 00:36:58 UTC-05:00"
		);
	}

	#[test]
	fn an_unknown_zone_shows_utc() {
		assert_eq!(stamp(BUILT, None), "2026-11-15 05:36:58 UTC");
	}

	#[test]
	fn the_line_reads_like_summons() {
		let line = build_info(Some(&zone(-360, Some("CST"))));
		let version = format!("repose v{} ", env!("CARGO_PKG_VERSION"));
		assert!(line.starts_with(&version), "{line}");
		let parts: Vec<&str> = line.split(" · ").collect();
		assert_eq!(parts.len(), 3, "{line}");
		let id = parts[1].strip_prefix("build ").unwrap_or_default();
		assert_eq!(id.len(), 10, "{line}");
		assert!(id.chars().all(|c| c.is_ascii_hexdigit()), "{line}");
		assert!(parts[2].ends_with(" CST"), "{line}");
	}
}
