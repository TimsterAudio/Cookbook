//! The screen when no cookbook is open: make one, open one, or look at the
//! sample.

use eframe::egui::{self, Margin};

use crate::app::Action;
use crate::settings::Settings;
use crate::theme;
use crate::ui::{self, Btn};

pub fn ui(
    ui: &mut egui::Ui,
    settings: &Settings,
    message: Option<&str>,
    actions: &mut Vec<Action>,
) {
    let p = ui::pal(ui);
    ui.add_space(70.0);
    ui.vertical_centered(|ui| {
        ui.set_max_width(560.0);
        ui::page(ui, Margin::same(32), |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;
            ui::h1(ui, "Cookbook", 40.0);
            ui::para(
                ui,
                "The family's recipes in one file, kept in a folder you choose: on this computer, or one shared over the network so the other computers can open it too.",
                theme::body(16.0),
                p.ink2,
                500.0,
            );
            if let Some(m) = message {
                ui::small(ui, m, p.heat);
            }
            ui.horizontal_wrapped(|ui| {
                if ui::button(ui, "Make a new cookbook", Btn::Primary).clicked() {
                    actions.push(Action::NewBook);
                }
                if ui::button(ui, "Open a cookbook", Btn::Secondary).clicked() {
                    actions.push(Action::OpenBook);
                }
                if ui::button(ui, "Look at a sample", Btn::Secondary).clicked() {
                    actions.push(Action::Sample);
                }
            });
            if !settings.recent.is_empty() {
                ui.add_space(6.0);
                ui::h2(ui, "Opened lately");
                for path in &settings.recent {
                    let name = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        if ui::link(ui, &name).clicked() {
                            actions.push(Action::OpenPath(path.clone()));
                        }
                        ui::small(ui, path.display().to_string(), p.ink2);
                    });
                }
            }
        });
    });
}
