//! The list of recipes: everything, a chapter, a collection or the
//! favourites, searched, sorted and filtered by time.

use cookbook_core::model::Summary;
use cookbook_core::print::minutes;
use eframe::egui::{self, vec2, CornerRadius, CursorIcon, Sense, Stroke, StrokeKind};

use crate::app::{Action, Filter, Route};
use crate::doc::Doc;
use crate::pictures::{self, Pictures};
use crate::theme;
use crate::ui::{self, Btn};
use crate::views::{today, Lookup};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Name,
    RecentlyAdded,
    RecentlyMade,
    MostMade,
    Rating,
    Quickest,
}

impl Sort {
    const ALL: [Sort; 6] = [
        Sort::Name,
        Sort::RecentlyAdded,
        Sort::RecentlyMade,
        Sort::MostMade,
        Sort::Rating,
        Sort::Quickest,
    ];

    fn label(self) -> &'static str {
        match self {
            Sort::Name => "Name",
            Sort::RecentlyAdded => "Newest first",
            Sort::RecentlyMade => "Made lately",
            Sort::MostMade => "Made most",
            Sort::Rating => "Best rated",
            Sort::Quickest => "Quickest",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Time {
    #[default]
    Any,
    Under30,
    Under60,
}

#[derive(Default)]
pub struct Browse {
    sort: Sort,
    time: Time,
}

const ROW_H: f32 = 88.0;

impl Browse {
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        lookup: &Lookup,
        pics: &mut Pictures,
        filter: Filter,
        search: &mut String,
        actions: &mut Vec<Action>,
    ) {
        let p = ui::pal(ui);
        let heading = match filter {
            Filter::All => "All recipes".to_string(),
            Filter::Favourites => "Favourites".to_string(),
            Filter::Chapter(id) => lookup.chapter(Some(id)).unwrap_or("Chapter").to_string(),
            Filter::Collection(id) => lookup.collection(id).unwrap_or("Collection").to_string(),
        };
        let query = search.trim().to_string();
        let mut shown: Vec<&Summary> = lookup
            .recipes
            .iter()
            .filter(|r| match filter {
                Filter::All => true,
                Filter::Favourites => r.favourite,
                Filter::Chapter(id) => r.chapter == Some(id),
                Filter::Collection(id) => r.collections.contains(&id),
            })
            .filter(|r| match self.time {
                Time::Any => true,
                Time::Under30 => r.total_min.is_some_and(|m| m <= 30),
                Time::Under60 => r.total_min.is_some_and(|m| m <= 60),
            })
            .filter(|r| query.is_empty() || r.matches(&query))
            .collect();
        let by_name =
            |a: &&Summary, b: &&Summary| a.name.to_lowercase().cmp(&b.name.to_lowercase());
        match self.sort {
            Sort::Name => shown.sort_by(by_name),
            Sort::RecentlyAdded => {
                shown.sort_by(|a, b| b.added.cmp(&a.added).then(b.id.cmp(&a.id)))
            }
            Sort::RecentlyMade => {
                shown.sort_by(|a, b| b.last_cooked.cmp(&a.last_cooked).then(by_name(a, b)))
            }
            Sort::MostMade => shown.sort_by(|a, b| b.cooked.cmp(&a.cooked).then(by_name(a, b))),
            Sort::Rating => shown.sort_by(|a, b| b.rating.cmp(&a.rating).then(by_name(a, b))),
            Sort::Quickest => shown.sort_by(|a, b| {
                a.total_min
                    .unwrap_or(u32::MAX)
                    .cmp(&b.total_min.unwrap_or(u32::MAX))
                    .then(by_name(a, b))
            }),
        }

        ui.horizontal(|ui| {
            ui::h1(ui, &heading, 32.0);
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(match shown.len() {
                    1 => "1 recipe".to_string(),
                    n => format!("{n} recipes"),
                })
                .font(theme::body(15.0))
                .color(p.ink2),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::button(ui, "+ New recipe", Btn::Primary).clicked() {
                    actions.push(Action::Go(Route::Edit(None)));
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (t, label) in [
                (Time::Any, "Any time"),
                (Time::Under30, "30 min or less"),
                (Time::Under60, "1 hour or less"),
            ] {
                if ui::chip(ui, label, self.time == t).clicked() {
                    self.time = t;
                }
            }
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new("Sort")
                    .font(theme::body(14.0))
                    .color(p.ink2),
            );
            let options: Vec<(Sort, String)> = Sort::ALL
                .iter()
                .map(|s| (*s, s.label().to_string()))
                .collect();
            ui::select(ui, "sort", &mut self.sort, &options, 150.0);
            if !query.is_empty() {
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new(format!("Searching for “{query}”"))
                        .font(theme::body(14.0))
                        .color(p.ink2),
                );
                if ui::link(ui, "Clear").clicked() {
                    search.clear();
                }
            }
        });
        ui.add_space(14.0);

        if shown.is_empty() {
            ui::page(ui, egui::Margin::same(24), |ui| {
                if lookup.recipes.is_empty() {
                    ui::empty(
                        ui,
                        "No recipes yet",
                        "Add the first one with “+ New recipe”. Type or paste the ingredients and method, and drop in a photo of the dish or the old recipe card.",
                    );
                } else if !query.is_empty() {
                    ui::empty(
                        ui,
                        "Nothing found",
                        "No recipe here has every word you searched for, in its name, description, ingredients or source.",
                    );
                } else {
                    ui::empty(
                        ui,
                        "Nothing here yet",
                        match filter {
                            Filter::Favourites => "Mark a recipe as a favourite and it shows here.",
                            Filter::Collection(_) => {
                                "Open a recipe and use “Collections” to put it in this collection."
                            }
                            _ => "No recipes match.",
                        },
                    );
                }
            });
            return;
        }

        let today = today();
        ui.spacing_mut().item_spacing.y = 8.0;
        for s in shown {
            let (rect, r) =
                ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let hovered = r.hovered();
            ui.painter().rect(
                rect,
                CornerRadius::same(10),
                if hovered {
                    theme::mix(p.page, p.tint, 0.4)
                } else {
                    p.page
                },
                Stroke::new(1.0, if hovered { p.line2 } else { p.line }),
                StrokeKind::Inside,
            );
            let inner = rect.shrink(10.0);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let ui2 = &mut child;
            let pic = vec2(90.0, inner.height());
            match s
                .picture
                .and_then(|id| pics.get(ui2.ctx(), &doc.book, id, true))
            {
                Some(t) => {
                    pictures::show(ui2, &t, pic, true);
                }
                None => {
                    ui::no_picture(ui2, pic, &s.name, false);
                }
            }
            ui2.add_space(8.0);
            let right_w = 110.0;
            let text_w = (ui2.available_width() - right_w).max(100.0);
            ui2.vertical(|ui| {
                ui.set_width(text_w);
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui::fixed_label(ui, text_w, &s.name, theme::serif(19.0), p.ink);
                let mut bits: Vec<String> = Vec::new();
                if let Some(c) = lookup.chapter(s.chapter) {
                    bits.push(c.to_string());
                }
                if let Some(m) = s.total_min.filter(|m| *m > 0) {
                    bits.push(minutes(m));
                }
                if bits.is_empty() {
                    bits.push("No chapter".to_string());
                }
                ui::fixed_label(ui, text_w, bits.join(" · "), theme::body(14.0), p.ink2);
                let made = match (s.cooked, s.last_cooked) {
                    (0, _) | (_, None) => "Not made yet".to_string(),
                    (1, Some(d)) => format!("Made once, {}", ui::day(d, today)),
                    (n, Some(d)) => format!("Made {n} times, last {}", ui::day(d, today)),
                };
                ui::fixed_label(ui, text_w, made, theme::body(13.0), p.ink2);
            });
            ui2.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.vertical(|ui| {
                    ui.add_space(8.0);
                    if s.rating > 0 {
                        ui::stars(ui, s.rating, 16.0, false);
                    }
                    if s.favourite {
                        ui.label(
                            egui::RichText::new("Favourite")
                                .font(theme::medium(12.0))
                                .color(p.accent),
                        );
                    }
                });
            });
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                actions.push(Action::Go(Route::Recipe(s.id)));
            }
        }
    }
}
