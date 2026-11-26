//! Carrying out a row menu's chosen action (menu.rs): the external hand-offs, copies, the queued
//! remote actions and pinning. A failure becomes the one notice line under the repository header;
//! a success clears it. menu.rs re-exports this as menu::perform.

use eframe::egui;

use super::menu::Action;
use crate::platform::Platform;
use crate::state::AppState;

pub(super) fn perform(
	action: Action,
	state: &mut AppState,
	platform: &dyn Platform,
	ctx: &egui::Context,
) {
	let result = match action {
		Action::OpenFolder(dir) => platform.open_folder(&dir),
		Action::Reveal(file) => platform.reveal_file(&file),
		Action::Editor { target, line } => {
			platform.open_in_editor(&state.config.commands.editor, &target, line)
		}
		Action::Terminal(dir) => {
			// The shell fallback waits for a helper process to report; that wait belongs off the
			// UI thread (Roger 5Q-1 on 17aa443). A failure arrives later as a notice.
			let command = state.config.commands.terminal.clone();
			let tx = state.sender();
			let wake = ctx.clone();
			std::thread::spawn(move || {
				let platform = crate::platform::current();
				if let Err(e) = platform.open_terminal(&command, &dir) {
					// The notice lands later, under whichever repository is selected by then, so
					// it names the full folder it was for; two roots can hold repositories of the
					// same name (Roger 5Q-3 on 740b7fd, 5Q-1 on 79ff03e).
					let _ = tx.send(crate::state::Msg::Notice(format!(
						"Terminal in {}: {e}",
						dir.display()
					)));
					wake.request_repaint();
				}
			});
			Ok(())
		}
		Action::Copy(text) => {
			ctx.copy_text(text);
			Ok(())
		}
		Action::OpenUrl(url) => {
			ctx.open_url(egui::OpenUrl::new_tab(url));
			Ok(())
		}
		Action::Remote(repo, kind) => {
			state.request_write(repo, kind, ctx);
			Ok(())
		}
		Action::TogglePin(path) => state.toggle_pin(&path),
		Action::CheckVisibility(url) => {
			state.check_visibility(&url, ctx);
			Ok(())
		}
	};
	state.notice = result.err();
}
