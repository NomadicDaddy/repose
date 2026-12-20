//! The glyph phases and the marks' ink, unit by unit (activity-loading-glyphs).

use super::{FADE, next, pip_ink, step_between};
use crate::state::activity::GlyphPhase::{Done, Fading, Falling, Waiting};
use crate::theme::contrast::contrast;
use crate::theme::{ACCENT, BG_PANEL};

/// Every marked step's ink reads at 3:1 on that step's fill, in both themes. Neighbouring fills
/// need not be 3:1 apart: the marks carry the step (audit-web-design-guidelines-1795327983).
#[test]
fn pip_ink_reads_at_three_to_one() {
	for level in 1..=4 {
		let ink = pip_ink(level);
		for (theme, fill, ink) in [
			(
				"dark",
				step_between(BG_PANEL.dark, ACCENT.dark, level),
				ink.dark,
			),
			(
				"light",
				step_between(BG_PANEL.light, ACCENT.light, level),
				ink.light,
			),
		] {
			let ratio = contrast(ink, fill);
			assert!(ratio >= 3.0, "{theme} ink on step {level} is {ratio:.2}:1");
		}
	}
}

/// Clauses 2 and 3: glyphs fall only while a row reads, fade from the moment the last row
/// lands, end after the fade, and never come back; with animations off there is no fade.
#[test]
fn the_phases_follow_the_reads() {
	assert_eq!(
		next(Waiting, false, false, 0.0, true),
		Waiting,
		"nothing listed yet"
	);
	assert_eq!(next(Waiting, true, true, 0.5, true), Falling(0.5));
	assert_eq!(next(Waiting, true, false, 0.0, true), Done, "already read");
	assert_eq!(next(Falling(0.5), true, true, 1.0, true), Falling(0.5));
	assert_eq!(next(Falling(0.5), true, false, 2.0, true), Fading(2.0));
	assert_eq!(next(Fading(2.0), true, false, 2.2, true), Fading(2.0));
	assert_eq!(next(Fading(2.0), true, false, 2.0 + FADE, true), Done);
	assert_eq!(next(Done, true, true, 9.0, true), Done, "a later refresh");
	assert_eq!(
		next(Falling(0.5), true, false, 2.0, false),
		Done,
		"animations off or not yet known"
	);
}
