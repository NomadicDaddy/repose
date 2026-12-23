//! Keeps keyboard focus in sight (remediation-20261217-focused-row-stays-out-of-sight). egui moves
//! focus to widgets that are scrolled out of view and scrolls to none of them, so each scrolling
//! list or form calls [`reveal`] once its contents are drawn. It scrolls only when focus moves, so
//! the wheel and a refresh are free to move the list while focus stays put.

use eframe::egui::{Context, Id, Rect, Ui};

/// A place inside a widget that is one Tab stop: the Activity grid's row, and its day or None.
type Part = (usize, Option<usize>);

/// Where the focused widget says which part of it holds the focus, for that frame's [`reveal`].
fn part_key() -> Id {
	Id::unique("focused-part")
}

/// Names the part of the focused widget `id` to keep in sight instead of the whole widget.
pub(super) fn focus_part(ctx: &Context, id: Id, part: Part, rect: Rect) {
	ctx.data_mut(|d| d.insert_temp(part_key(), Some((id, part, rect))));
}

/// Called last inside a scroll area named `area`: when focus has moved since the last frame to
/// something in this area, scrolls just far enough to show the whole of it. Returns whether focus
/// arrived here on this frame. A text box takes focus as the mouse is pressed in it: that move is
/// noted but scrolls nothing, or the text would slide under the pointer (Morticia #114468).
pub(super) fn reveal(ui: &Ui, area: &'static str) -> bool {
	let ctx = ui.ctx();
	let focused = ctx.memory(|m| m.focused());
	let part = ctx
		.data_mut(|d| d.remove_temp::<Option<(Id, Part, Rect)>>(part_key()))
		.flatten()
		.filter(|(id, _, _)| focused == Some(*id));
	let now = focused.map(|id| (id, part.map(|(_, part, _)| part)));
	let key = Id::unique(("focus-seen", area));
	let before = ctx.data_mut(|d| {
		let before = d.get_temp::<Option<(Id, Option<Part>)>>(key).flatten();
		d.insert_temp(key, now);
		before
	});
	let Some((id, _)) = now.filter(|_| now != before) else {
		return false;
	};
	if ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_down()) {
		return false;
	}
	let Some(widget) = ctx.read_response(id) else {
		return false;
	};
	// Every area sees every move of focus, so this one answers only for its own widgets: on its
	// layer, within its contents, and either cut by its edge or in its visible part. A control
	// beside the area is never cut, though scrolled contents can reach under it.
	let cut = !widget.interact_rect.contains_rect(widget.rect);
	let ours = widget.layer_id == ui.layer_id()
		&& ui.min_rect().contains(widget.rect.center())
		&& (cut || ui.clip_rect().contains_rect(widget.rect));
	if ours {
		let rect = part.map_or(widget.rect, |(_, _, rect)| rect);
		ui.scroll_to_rect(rect, None);
	}
	ours
}
