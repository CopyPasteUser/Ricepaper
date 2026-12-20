use ricepaper::{
    config::Settings,
    ui::{RicepaperApp, app_icon},
};
use std::{env, path::PathBuf, process::ExitCode};

const HELP: &str = "Ricepaper — a lightweight riceable text editor

USAGE
  ricepaper [FILE...]
  ricepaper --help | --version

RICEBOWL
  Export RICEBOWL_RICE=<windows10|luna|macos|phantom> to pick a skin. Without it the
  skin follows the active RiceBowl rice. RICEBOWL_COLOR_SCHEME=prefer-dark turns
  on the dark appearance while it is set to Automatic.
  Settings: ~/.config/ricepaper/config.toml
";

fn main() -> ExitCode {
    let mut files = Vec::new();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!("Ricepaper {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other if other.starts_with("--") => {
                eprintln!("ricepaper: unknown option {other}");
                return ExitCode::FAILURE;
            }
            path => files.push(PathBuf::from(path)),
        }
    }
    let settings = Settings::load();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Ricepaper")
        .with_inner_size([820.0, 560.0])
        .with_min_inner_size([420.0, 280.0])
        // Matches ricepaper.desktop, so docks and taskbars find the icon.
        .with_app_id("ricepaper");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Ricepaper",
        options,
        Box::new(move |cc| Ok(Box::new(RicepaperApp::new(&cc.egui_ctx, settings, files)))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ricepaper: GUI startup failed: {error}");
            ExitCode::FAILURE
        }
    }
}
