//! Starting the window (main.rs calls run): parse the flags, load the config, take the
//! single-instance lock, then open the window with the session the flags ask for. A refused flag
//! or a config that will not load shows a small error window and exits 2.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui;
use repose_core::config;

use crate::{App, ICON_PNG, cli, measure_lanes, single_instance, theme};

/// The repository the process was started in: the nearest ancestor of the current directory
/// that holds a `.git` folder or file (a linked worktree has the file). The selection it asks
/// for lands only when discovery lists that path; otherwise the first row is selected as usual.
fn repo_at_cwd() -> Option<PathBuf> {
	let cwd = std::env::current_dir().ok()?;
	cwd.ancestors()
		.find(|dir| dir.join(".git").exists())
		.map(Path::to_path_buf)
}

/// A small window that shows a startup error and exits when closed, so a double-click never
/// fails silently.
fn error_window(message: String) -> eframe::Result {
	struct ErrorApp(String);
	impl eframe::App for ErrorApp {
		fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
			egui::CentralPanel::default().show(root, |ui| {
				ui.heading("repose could not start");
				ui.add_space(8.0);
				ui.label(&self.0);
				ui.add_space(12.0);
				if ui.button("Close").clicked() {
					ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
				}
			});
		}
	}
	let options = eframe::NativeOptions {
		viewport: with_icon(
			egui::ViewportBuilder::default()
				.with_inner_size([560.0, 240.0])
				.with_title("repose"),
		),
		..Default::default()
	};
	eframe::run_native(
		"repose-error",
		options,
		Box::new(move |cc| {
			// The config may be what failed, so the error window follows the Windows theme.
			theme::apply(&cc.egui_ctx, config::Theme::System);
			Ok(Box::new(ErrorApp(message)))
		}),
	)
}

/// The window's own icon, for its title bar (program-icon): the mark the executable also carries,
/// decoded with eframe's PNG loader. A PNG that will not decode leaves the default icon rather
/// than stopping repose from starting.
fn with_icon(viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
	match eframe::icon_data::from_png_bytes(ICON_PNG) {
		Ok(icon) => viewport.with_icon(icon),
		Err(_) => viewport,
	}
}

pub(crate) fn run() -> eframe::Result {
	let started = Instant::now();
	let raw: Vec<String> = std::env::args().collect();
	let args = match cli::parse(&raw) {
		cli::Parsed::Help => {
			eprint!("{}", cli::help());
			std::process::exit(0);
		}
		cli::Parsed::Refused(message) => {
			eprintln!("repose: {message}");
			let _ = error_window(message);
			std::process::exit(2);
		}
		cli::Parsed::Run(args) => args,
	};
	let config_path = args.config.clone().unwrap_or_else(config::default_path);
	let cfg = match config::load_or_create(&config_path) {
		Ok(c) => c,
		Err(e) => {
			// The release build has no console, so the message goes in a window; the process
			// still exits non-zero so a script or a terminal sees the failure.
			eprintln!("repose: {e}");
			let _ = error_window(format!("{e}\n\nConfig file: {}", config_path.display()));
			std::process::exit(2);
		}
	};
	// A second launch hands off to the running repose and exits (close-to-tray clause 5).
	let instance = single_instance::claim(&config_path, &args, &raw);
	// Start minimised to the tray opens with the icon and no window (close-to-tray clause 10).
	let start_hidden = cfg.close_to_tray && cfg.start_minimised_to_tray;
	let options = eframe::NativeOptions {
		viewport: with_icon(
			egui::ViewportBuilder::default()
				.with_inner_size([1440.0, 900.0])
				.with_min_inner_size([960.0, 600.0])
				.with_title("repose")
				.with_visible(!start_hidden),
		),
		..Default::default()
	};
	eframe::run_native(
		"repose",
		options,
		Box::new(move |cc| {
			if let Some(scale) = args.scale {
				cc.egui_ctx.set_zoom_factor(scale);
			}
			let mut app = App::new(cc, started, args.measure_startup, cfg);
			app.diff_loaded = args.measure_diff;
			// `--lanes` starts the session with lanes on, as the History toggle would.
			app.state.lanes = args.lanes;
			// Pins are saved to the config file this session loaded, `--config` included.
			app.state.config_path = Some(config_path);
			app.state.tray.hidden = start_hidden;
			app.single = instance.map(|i| single_instance::run(i, &cc.egui_ctx));
			if let Some(out) = args.measure_lanes {
				app.state.lanes = true;
				app.lanes_probe = Some(measure_lanes::LanesProbe::new(out, args.select.clone()));
			}
			app.state.view = args.view;
			// --select takes any folder and opens on the repository that holds it
			// (open-in-repose-from-explorer); with none, the working folder's repository, or Activity.
			match args.select {
				Some(folder) => app.state.start_select(&cc.egui_ctx, folder),
				None => app.state.start_on(repo_at_cwd()),
			}
			// --file and --open belong to the repository just asked for, and wait for it to land.
			app.state
				.request_open(args.file.map(|f| (f, args.inline)), args.open);
			Ok(Box::new(app))
		}),
	)
}
