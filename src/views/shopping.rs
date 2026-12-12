//! The shopping list: what recipes need, added up, and anything typed in
//! by hand. Tick things off in the shop, or print it.

use cookbook_core::print;
use eframe::egui::{self, Margin};

use crate::app::Action;
use crate::doc::Doc;
use crate::theme;
use crate::ui::{self, Btn};
use crate::views::{today, Lookup};

#[derive(Default)]
pub struct Shopping {
    new: String,
    confirm_clear: bool,
}

impl Shopping {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        lookup: &Lookup,
        actions: &mut Vec<Action>,
    ) {
        let p = ui::pal(ui);
        let items = doc.book.shopping().unwrap_or_default();
        let left = items.iter().filter(|i| !i.ticked).count();
        let ticked = items.len() - left;
        ui.horizontal(|ui| {
            ui::h1(ui, "Shopping list", 32.0);
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(match (left, ticked) {
                    (0, 0) => String::new(),
                    (l, 0) => format!("{l} to get"),
                    (l, t) => format!("{l} to get, {t} ticked"),
                })
                .font(theme::body(15.0))
                .color(p.ink2),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if left > 0 && ui::button(ui, "Print", Btn::Primary).clicked() {
                    let title = lookup.title.clone();
                    actions.push(Action::Print(
                        "Shopping list".into(),
                        print::shopping(&title, &items, today()),
                    ));
                }
                if ticked > 0 && ui::button(ui, "Clear ticked", Btn::Secondary).clicked() {
                    doc.change("clear the ticked items", |b| b.clear_ticked());
                }
                if !items.is_empty() && ui::button(ui, "Clear all", Btn::Secondary).clicked() {
                    self.confirm_clear = true;
                }
            });
        });
        if self.confirm_clear {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Clear the whole list?").font(theme::body(15.0)));
                if ui::button(ui, "Clear it", Btn::Danger).clicked() {
                    doc.change("clear the list", |b| b.clear_shopping());
                    self.confirm_clear = false;
                }
                if ui::button(ui, "Keep it", Btn::Secondary).clicked() {
                    self.confirm_clear = false;
                }
            });
        }
        ui.add_space(12.0);
        ui::page(ui, Margin::same(22), |ui| {
            ui.set_max_width(760.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                let r = ui::text_input(
                    ui,
                    &mut self.new,
                    "Add something: milk, bread…",
                    ui.available_width() - 90.0,
                );
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui::button(ui, "Add", Btn::Secondary).clicked() || enter)
                    && !self.new.trim().is_empty()
                {
                    let t = std::mem::take(&mut self.new);
                    doc.change("add to the list", |b| b.add_shopping(&t));
                    r.request_focus();
                }
            });
            ui.add_space(4.0);
            if items.is_empty() {
                ui::empty(
                    ui,
                    "Nothing on the list",
                    "Open a recipe and choose “Add to shopping list”. The same thing from two recipes is added up.",
                );
            }
            let mut tick = None;
            let mut remove = None;
            for i in &items {
                ui::rule(ui, p.line);
                ui.horizontal(|ui| {
                    let mut on = i.ticked;
                    if ui.checkbox(&mut on, "").changed() {
                        tick = Some((i.id, on));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let mut text = egui::RichText::new(&i.text).font(theme::body(16.0));
                        text = if i.ticked {
                            text.strikethrough().color(p.ink2)
                        } else {
                            text.color(p.ink)
                        };
                        ui.label(text);
                        if !i.recipe.is_empty() {
                            ui.label(
                                egui::RichText::new(&i.recipe)
                                    .font(theme::body(12.0))
                                    .color(p.ink2),
                            );
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::round(ui, "×", "Take it off the list").clicked() {
                            remove = Some(i.id);
                        }
                    });
                });
            }
            if let Some((id, on)) = tick {
                doc.change("tick it", |b| b.tick_shopping(id, on));
            }
            if let Some(id) = remove {
                doc.change("take it off the list", |b| b.delete_shopping(id));
            }
        });
    }
}
