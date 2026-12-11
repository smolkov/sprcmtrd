//! Starts the window.

// Without a console window beside it on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use eframe::egui;
use sprcmtrd_core::theme;
use sprcmtrd_egui::{App, Settings};
use tracing_subscriber::EnvFilter;

/// Desktop viewer for COMTRADE (IEEE C37.111) recordings.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// Recording to open, or directory to browse (default: the current one).
    path: Option<PathBuf>,

    /// Color theme: dark, light, auto or a theme name (see `sprcmtrd themes`).
    #[arg(long, value_name = "NAME")]
    theme: Option<String>,

    /// Show analog values on the secondary instead of the primary side.
    #[arg(long)]
    secondary: bool,
}

/// The configuration file, the same as that of `sprcmtrd`.
fn config_path() -> Option<PathBuf> {
    std::env::var_os("SPRCMTRD_CONFIG")
        .map(PathBuf::from)
        .or_else(|| Some(dirs::config_dir()?.join("sprcmtrd").join("config.toml")))
}

/// The settings: only the theme is read from the configuration file.
fn settings(cli: &Cli) -> Settings {
    let path = config_path();
    let (configured, error) = match path.as_deref().map(theme::configured) {
        Some(Ok(theme)) => (theme, None),
        Some(Err(e)) => (None, Some(e.to_string())),
        None => (None, None),
    };
    Settings {
        theme: cli.theme.clone().or(configured),
        themes: path.as_deref().and_then(|p| Some(p.parent()?.join("themes"))),
        secondary: cli.secondary,
        error,
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("sprcmtrd=warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .without_time()
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("sprcmtrd")
            .with_app_id("sprcmtrd-egui")
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([480.0, 320.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    let result = eframe::run_native(
        "sprcmtrd",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, &settings(&cli));
            app.open(cli.path.as_deref().unwrap_or(std::path::Path::new(".")));
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: can't open a window: {e}");
            ExitCode::FAILURE
        }
    }
}
