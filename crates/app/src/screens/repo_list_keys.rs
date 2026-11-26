//! The repository list's keys, read once a frame before the pane draws (repo_list.rs): the arrows
//! move the selection, letters type ahead, Escape clears it, Ctrl+F focuses Find a repository and
//! Enter opens the selected repository's folder.

use eframe::egui::{self, Key};

use crate::platform::Platform;
use crate::state::AppState;

pub(super) fn keyboard(ctx: &egui::Context, state: &mut AppState, platform: &dyn Platform) {
	// A modal (discard, settings) blocks pointer input and focus, not raw key reads, so while one
	// stands no key may move the selection, open Explorer or a row menu behind it (Morticia Low
	// on a2e978f).
	if state.pending_discard.is_some() || state.settings.is_some() {
		return;
	}
	let typing = ctx.memory(|m| m.focused().is_some());
	// A text box that had focus on the last frame owns this frame's letters; the boxes set the
	// flag again as they draw (Phillip #31623).
	let text_focus = std::mem::replace(&mut state.text_focus, false);
	// A Branches row that had focus on the last frame owns the arrows this frame; the tab sets
	// the flag again as it draws (branches-list clause 5).
	let rows_focus = std::mem::replace(&mut state.rows_focus, false);
	let (down, up, enter, escape, find, typed) = ctx.input(|i| {
		let typed: String = i
			.events
			.iter()
			.filter_map(|e| match e {
				egui::Event::Text(t) => Some(t.as_str()),
				_ => None,
			})
			.collect();
		(
			i.key_pressed(Key::ArrowDown),
			i.key_pressed(Key::ArrowUp),
			i.key_pressed(Key::Enter),
			i.key_pressed(Key::Escape),
			i.modifiers.command && i.key_pressed(Key::F),
			typed,
		)
	});
	if find {
		state.focus_filter = true;
	}
	// While a row's menu is open the arrows belong to it; moving the selection underneath would
	// leave the menu on the old row (Morticia L-4 on 85ec3b0).
	if egui::Popup::is_any_open(ctx) {
		return;
	}
	// Letters belong to the list only when neither a text box nor a Branches row holds focus;
	// with a branch row focused they would jump the repository selection and swap the tab's
	// branches out from under the reader (Morticia Low on 9d07b17).
	if !text_focus && !rows_focus {
		if escape {
			state.type_ahead_clear();
		}
		if !typed.is_empty() {
			state.type_ahead(&typed, std::time::Instant::now());
		}
	}
	if down && !rows_focus {
		state.move_selection(1);
	}
	if up && !rows_focus {
		state.move_selection(-1);
	}
	if enter
		&& !typing
		&& let Some(path) = state.selected_repo().map(|repo| repo.path.clone())
	{
		// A failure is named under the repository header, as from the row menu.
		state.notice = platform.open_folder(&path).err();
	}
}
