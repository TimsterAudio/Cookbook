//! Cookbook: the family's recipes, with pictures, collections, notes, the
//! days each was made, and a shopping list.
//!
//! `cookbook` opens the cookbook used last (or the start screen),
//! `cookbook FILE.cookbook` opens that one, and `cookbook --sample` opens a
//! made-up cookbook to look around. `--import PATH` (more than once if
//! need be) starts Phil's Imports on those files or folders.

// No console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod awake;
mod doc;
mod opener;
mod pictures;
mod printing;
mod settings;
mod theme;
mod ui;
mod views;

use eframe::egui;

use app::Open;
use settings::Settings;

fn main() -> eframe::Result {
    let mut open = None;
    let mut import_paths = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--import" {
            import_paths.extend(args.next().map(std::path::PathBuf::from));
        } else if a == "--sample" {
            open = Some(Open::Sample);
        } else if !a.starts_with("--") {
            open = Some(Open::Path(a.into()));
        }
    }
    let settings_path = Settings::path();
    let settings = Settings::load(settings_path.as_deref());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Cookbook")
        .with_app_id("cookbook")
        .with_inner_size([1360.0, 880.0])
        .with_min_inner_size([900.0, 600.0])
        .with_drag_and_drop(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/icon.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    eframe::run_native(
        "Cookbook",
        eframe::NativeOptions {
            viewport,
            persist_window: true,
            ..Default::default()
        },
        Box::new(move |cc| {
            let mut app = app::CookbookApp::new(cc, settings, settings_path, open);
            app.import_paths = import_paths;
            Ok(Box::new(app))
        }),
    )
}
