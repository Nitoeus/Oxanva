// Release builds must not open a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod app;
mod canvas;
mod editor;
mod i18n;
mod io;
mod model;
mod ops;
mod preview;
mod render;
mod settings;
mod templates;
mod text;
mod ui;
mod update;

use std::fs::File;
use std::path::PathBuf;
use std::process::ExitCode;

use eframe::egui::ViewportBuilder;
use env_logger::{Env, Target};

fn main() -> ExitCode {
    let argument = std::env::args_os().nth(1);
    let is_mcp = argument.as_ref().is_some_and(|argument| argument == "mcp");
    start_logging(is_mcp);
    if is_mcp {
        return match ai::mcp::serve() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                log::error!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let icon = match eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")) {
        Ok(icon) => icon,
        Err(error) => {
            log::warn!("cannot read the window icon: {error}");
            Default::default()
        }
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Oxanva")
            .with_app_id("oxanva")
            .with_icon(icon)
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    let project = argument.map(PathBuf::from);
    let result = eframe::run_native(
        "oxanva",
        options,
        Box::new(|context| Ok(Box::new(app::App::new(context, project)))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("the window could not be opened: {error}");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Oxanva")
                .set_description(
                    "The window could not be opened. Updating the graphics driver may help.\n\n\
                     Pencere açılamadı. Ekran kartı sürücüsünü güncellemek işe yarayabilir.",
                )
                .show();
            ExitCode::FAILURE
        }
    }
}

/// Logs to the console in debug builds and to a file in release builds, which
/// have no console. An AI program that runs `oxanva mcp` reads the errors itself.
fn start_logging(is_mcp: bool) {
    let mut builder = env_logger::Builder::from_env(Env::default().default_filter_or("warn"));
    let mut problem = None;
    if !cfg!(debug_assertions) && !is_mcp {
        let file = settings::data_folder().and_then(|f| File::create(f.join("oxanva.log")));
        match file {
            Ok(file) => {
                builder.target(Target::Pipe(Box::new(file)));
            }
            Err(error) => problem = Some(error),
        }
    }
    builder.init();
    if let Some(error) = problem {
        log::warn!("cannot write the log file: {error}");
    }
}
