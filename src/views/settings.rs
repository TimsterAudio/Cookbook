//! Settings: the cookbook's name and file, backups, the look, and the
//! chapters and collections.

use std::collections::HashMap;

use cookbook_core::model::Id;
use eframe::egui::{self, Margin};

use crate::app::Action;
use crate::doc::Doc;
use crate::settings::{Settings, ThemeChoice};
use crate::theme;
use crate::ui::{self, Btn};
use crate::views::Lookup;

#[derive(Default)]
pub struct SettingsView {
    title: Option<String>,
    /// Names being typed for chapters and collections, by kind and id.
    names: HashMap<(bool, Id), String>,
    new_chapter: String,
    new_collection: String,
    confirm: Option<(bool, Id)>,
}

impl SettingsView {
    /// Returns true when this computer's settings changed (to save them).
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        doc: &mut Doc,
        lookup: &Lookup,
        actions: &mut Vec<Action>,
    ) -> bool {
        let p = ui::pal(ui);
        let mut changed = false;
        ui::h1(ui, "Settings", 32.0);
        ui.add_space(12.0);
        ui.set_max_width(760.0);
        ui.spacing_mut().item_spacing.y = 16.0;

        ui::page(ui, Margin::same(22), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui::h2(ui, "This cookbook");
            ui::field(ui, "Name", |ui| {
                let title = self.title.get_or_insert_with(|| lookup.title.clone());
                let r = ui::text_input(ui, title, "The Family Cookbook", 380.0);
                if r.lost_focus() && title.trim() != lookup.title && !title.trim().is_empty() {
                    let t = title.clone();
                    doc.change("rename the cookbook", |b| b.set_title(&t));
                }
            });
            match doc.path() {
                Some(path) => ui::muted(ui, format!("Kept in {}", path.display())),
                None => ui::muted(
                    ui,
                    "The sample isn't kept anywhere. Save it as a cookbook to keep it.",
                ),
            };
            ui.horizontal_wrapped(|ui| {
                if doc.sample {
                    if ui::button(ui, "Save as a cookbook…", Btn::Primary).clicked() {
                        actions.push(Action::SaveCopy);
                    }
                } else if ui::button(ui, "Save a copy…", Btn::Secondary).clicked() {
                    actions.push(Action::SaveCopy);
                }
                if ui::button(ui, "Open another…", Btn::Secondary).clicked() {
                    actions.push(Action::OpenBook);
                }
                if ui::button(ui, "Make a new cookbook…", Btn::Secondary).clicked() {
                    actions.push(Action::NewBook);
                }
                if ui::button(ui, "Close", Btn::Secondary).clicked() {
                    actions.push(Action::CloseBook);
                }
            });
        });

        if !doc.sample {
            ui::page(ui, Margin::same(22), |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                ui::h2(ui, "Backups");
                let dir = settings
                    .backup_dir
                    .clone()
                    .or_else(|| doc.book.default_backup_dir());
                ui::muted(
                    ui,
                    format!(
                        "A copy is made each time the cookbook is opened, into {}. The newest ten are kept, and one a month for a year.",
                        dir.map(|d| d.display().to_string()).unwrap_or_else(|| "a Backups folder beside it".into())
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui::button(ui, "Back up now", Btn::Secondary).clicked() {
                        actions.push(Action::BackupNow);
                    }
                    if ui::button(ui, "Choose the folder…", Btn::Secondary).clicked() {
                        actions.push(Action::ChooseBackupDir);
                    }
                    if settings.backup_dir.is_some()
                        && ui::link(ui, "Use the folder beside the cookbook").clicked()
                    {
                        settings.backup_dir = None;
                        changed = true;
                    }
                });
            });
        }

        ui::page(ui, Margin::same(22), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui::h2(ui, "Look");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for t in ThemeChoice::ALL {
                    if ui::chip(ui, t.label(), settings.theme == t).clicked() && settings.theme != t
                    {
                        settings.theme = t;
                        changed = true;
                    }
                }
            });
        });

        ui::page(ui, Margin::same(22), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui::h2(ui, "Chapters");
            ui::muted(
                ui,
                "Every recipe can be in one chapter. Removing a chapter keeps its recipes.",
            );
            let n = lookup.chapters.len();
            for (i, c) in lookup.chapters.iter().enumerate() {
                ui.horizontal(|ui| {
                    self.name_row(ui, doc, true, c.id, &c.name);
                    if ui::round(ui, "↑", "Move up").clicked() && i > 0 {
                        doc.change("move the chapter", |b| b.move_chapter(c.id, -1));
                    }
                    if ui::round(ui, "↓", "Move down").clicked() && i + 1 < n {
                        doc.change("move the chapter", |b| b.move_chapter(c.id, 1));
                    }
                    self.remove(ui, doc, lookup, true, c.id);
                });
            }
            ui.horizontal(|ui| {
                let r = ui::text_input(ui, &mut self.new_chapter, "New chapter", 300.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui::button(ui, "Add", Btn::Secondary).clicked() || enter)
                    && !self.new_chapter.trim().is_empty()
                {
                    let name = std::mem::take(&mut self.new_chapter);
                    doc.change("add the chapter", |b| b.add_chapter(&name));
                }
            });
        });

        ui::page(ui, Margin::same(22), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui::h2(ui, "Collections");
            ui::muted(
                ui,
                "A recipe can be in as many collections as you like, such as Weeknights or Christmas. Removing a collection keeps its recipes.",
            );
            if lookup.collections.is_empty() {
                ui::small(ui, "No collections yet.", p.ink2);
            }
            for c in &lookup.collections {
                ui.horizontal(|ui| {
                    self.name_row(ui, doc, false, c.id, &c.name);
                    self.remove(ui, doc, lookup, false, c.id);
                });
            }
            ui.horizontal(|ui| {
                let r = ui::text_input(ui, &mut self.new_collection, "New collection", 300.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui::button(ui, "Add", Btn::Secondary).clicked() || enter)
                    && !self.new_collection.trim().is_empty()
                {
                    let name = std::mem::take(&mut self.new_collection);
                    doc.change("add the collection", |b| b.add_collection(&name));
                }
            });
        });
        changed
    }

    fn name_row(&mut self, ui: &mut egui::Ui, doc: &mut Doc, chapter: bool, id: Id, name: &str) {
        let text = self
            .names
            .entry((chapter, id))
            .or_insert_with(|| name.to_string());
        let r = ui.add(
            egui::TextEdit::singleline(text)
                .font(theme::body(15.0))
                .desired_width(300.0)
                .margin(Margin::symmetric(10, 6)),
        );
        if r.lost_focus() {
            let t = text.trim().to_string();
            if t.is_empty() {
                *text = name.to_string();
            } else if t != name {
                if chapter {
                    doc.change("rename the chapter", |b| b.rename_chapter(id, &t));
                } else {
                    doc.change("rename the collection", |b| b.rename_collection(id, &t));
                }
            }
        } else if !r.has_focus() && text != name {
            *text = name.to_string();
        }
    }

    fn remove(&mut self, ui: &mut egui::Ui, doc: &mut Doc, lookup: &Lookup, chapter: bool, id: Id) {
        let p = ui::pal(ui);
        if self.confirm == Some((chapter, id)) {
            let count = lookup
                .recipes
                .iter()
                .filter(|r| {
                    if chapter {
                        r.chapter == Some(id)
                    } else {
                        r.collections.contains(&id)
                    }
                })
                .count();
            ui.label(
                egui::RichText::new(match count {
                    0 => "Remove it?".to_string(),
                    1 => "It has 1 recipe, which stays. Remove it?".to_string(),
                    n => format!("It has {n} recipes, which stay. Remove it?"),
                })
                .font(theme::body(13.0))
                .color(p.ink2),
            );
            if ui::button(ui, "Remove", Btn::Danger).clicked() {
                if chapter {
                    doc.change("remove the chapter", |b| b.delete_chapter(id));
                } else {
                    doc.change("remove the collection", |b| b.delete_collection(id));
                }
                self.confirm = None;
            }
            if ui::link(ui, "Keep").clicked() {
                self.confirm = None;
            }
        } else if ui::round(ui, "×", "Remove").clicked() {
            self.confirm = Some((chapter, id));
        }
    }
}
