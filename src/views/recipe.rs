//! One recipe, laid out like an open cookbook: the picture, the days it
//! was made and the family's notes on the left page; the recipe itself,
//! made for as many people as needed, on the right.

use cookbook_core::model::{Id, Note, Recipe};
use cookbook_core::print::{self, minutes, RecipePage};
use cookbook_core::qty::Ingredient;
use eframe::egui::{self, vec2, Margin};

use crate::app::{Action, Route};
use crate::doc::Doc;
use crate::pictures::{self, Pictures};
use crate::theme;
use crate::ui::{self, Btn};
use crate::views::{today, Lookup};

#[derive(Default)]
pub struct RecipeView {
    /// The recipe shown and what was read for it, at this generation.
    loaded: Option<(Id, u64)>,
    recipe: Option<Recipe>,
    notes: Vec<Note>,
    pictures: Vec<Id>,
    cooked: (u32, Option<jiff::civil::Date>),
    collections: Vec<Id>,
    /// Made for this many people, when not as written.
    serves: Option<u32>,
    /// The picture shown large.
    shown_pic: usize,
    note: String,
    new_collection: String,
}

impl RecipeView {
    fn load(&mut self, doc: &Doc, id: Id) {
        if self.loaded == Some((id, doc.generation)) {
            return;
        }
        if self.loaded.map(|l| l.0) != Some(id) {
            self.serves = None;
            self.shown_pic = 0;
            self.note.clear();
        }
        let b = &doc.book;
        self.recipe = b.recipe(id).ok().flatten();
        self.notes = b.notes(id).unwrap_or_default();
        self.pictures = b.pictures(id).unwrap_or_default();
        self.cooked = b.cooked(id).unwrap_or((0, None));
        self.collections = b.recipe_collections(id).unwrap_or_default();
        self.shown_pic = self.shown_pic.min(self.pictures.len().saturating_sub(1));
        self.loaded = Some((id, doc.generation));
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        lookup: &Lookup,
        pics: &mut Pictures,
        id: Id,
        actions: &mut Vec<Action>,
    ) {
        self.load(doc, id);
        let Some(r) = self.recipe.clone() else {
            return;
        };
        let p = ui::pal(ui);
        let today = today();

        // The bar across the top.
        ui.horizontal(|ui| {
            if ui::link(ui, "‹ Recipes").clicked() {
                actions.push(Action::Go(Route::Browse));
            }
            if let Some(c) = lookup.chapter(r.chapter) {
                ui.label(
                    egui::RichText::new(format!("·  {c}"))
                        .font(theme::body(14.0))
                        .color(p.ink2),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::button(ui, "Edit", Btn::Primary).clicked() {
                    actions.push(Action::Go(Route::Edit(Some(id))));
                }
                if ui::button(ui, "Cook mode", Btn::Secondary)
                    .on_hover_text("One step at a time, in big type, with timers")
                    .clicked()
                {
                    actions.push(Action::Cook(Box::new(r.clone()), self.serves));
                }
                if ui::button(ui, "Print", Btn::Secondary).clicked() {
                    let picture = self
                        .pictures
                        .first()
                        .and_then(|p| doc.book.picture_bytes(*p, false).ok().flatten());
                    let pdf = print::recipe(&RecipePage {
                        recipe: &r,
                        chapter: lookup.chapter(r.chapter),
                        serves: self.serves.or(r.serves),
                        picture: picture.as_deref(),
                        notes: &self.notes,
                        today,
                    });
                    actions.push(Action::Print(r.name.clone(), pdf));
                }
                let label = if self.collections.is_empty() {
                    "Add to a collection".to_string()
                } else {
                    format!("Collections ({})", self.collections.len())
                };
                ui.menu_button(egui::RichText::new(label).font(theme::medium(14.0)), |ui| {
                    ui.set_min_width(220.0);
                    for c in &lookup.collections {
                        let mut on = self.collections.contains(&c.id);
                        if ui.checkbox(&mut on, c.name.as_str()).changed() {
                            doc.change("change the collection", |b| {
                                b.set_in_collection(id, c.id, on)
                            });
                        }
                    }
                    if !lookup.collections.is_empty() {
                        ui.separator();
                    }
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.new_collection)
                                .hint_text("New collection")
                                .desired_width(150.0),
                        );
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.button("Add").clicked() || enter)
                            && !self.new_collection.trim().is_empty()
                        {
                            let name = std::mem::take(&mut self.new_collection);
                            doc.change("add the collection", |b| {
                                let c = b.add_collection(&name)?;
                                b.set_in_collection(id, c, true)
                            });
                        }
                    });
                });
                let fav = if r.favourite {
                    "★ Favourite"
                } else {
                    "☆ Favourite"
                };
                if ui::button(ui, fav, Btn::Secondary)
                    .on_hover_text(if r.favourite {
                        "Take it out of the favourites"
                    } else {
                        "Add to the favourites"
                    })
                    .clicked()
                {
                    doc.change("change the favourite", |b| {
                        b.set_favourite(id, !r.favourite)
                    });
                }
            });
        });
        ui.add_space(12.0);

        let wide = ui.available_width() >= 900.0;
        ui::page(ui, Margin::same(0), |ui| {
            if wide {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let left_w = (ui.available_width() * 0.36).clamp(320.0, 440.0);
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        egui::Frame::new()
                            .inner_margin(Margin::same(24))
                            .show(ui, |ui| {
                                ui.set_width(left_w - 48.0);
                                self.left_page(ui, doc, pics, &r, today);
                            });
                    });
                    let (sep, _) = ui.allocate_exact_size(
                        vec2(1.0, ui.min_rect().height().max(400.0)),
                        egui::Sense::hover(),
                    );
                    ui.painter().line_segment(
                        [sep.center_top(), sep.center_bottom()],
                        egui::Stroke::new(1.0, p.line),
                    );
                    ui.vertical(|ui| {
                        egui::Frame::new()
                            .inner_margin(Margin {
                                left: 30,
                                right: 30,
                                top: 24,
                                bottom: 28,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.right_page(ui, doc, lookup, &r);
                            });
                    });
                });
            } else {
                egui::Frame::new()
                    .inner_margin(Margin::same(22))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.right_page(ui, doc, lookup, &r);
                        ui.add_space(16.0);
                        ui::rule(ui, p.line);
                        ui.add_space(16.0);
                        self.left_page(ui, doc, pics, &r, today);
                    });
            }
        });
    }

    fn left_page(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        pics: &mut Pictures,
        r: &Recipe,
        today: jiff::civil::Date,
    ) {
        let p = ui::pal(ui);
        let w = ui.available_width();
        ui.spacing_mut().item_spacing.y = 12.0;
        let size = vec2(w, (w * 0.75).round());
        match self
            .pictures
            .get(self.shown_pic)
            .and_then(|id| pics.get(ui.ctx(), &doc.book, *id, false))
        {
            Some(t) => {
                pictures::show(ui, &t, size, true);
            }
            None => {
                ui::no_picture(ui, size, &r.name, true).on_hover_text(
                    "Drop a photo of the dish, or of the recipe card, onto the window to add it.",
                );
            }
        }
        if self.pictures.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (i, pid) in self.pictures.clone().iter().enumerate() {
                    if let Some(t) = pics.get(ui.ctx(), &doc.book, *pid, true) {
                        let r = pictures::show(ui, &t, vec2(64.0, 48.0), true)
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if i == self.shown_pic {
                            ui.painter().rect_stroke(
                                r.rect.expand(2.0),
                                egui::CornerRadius::same(theme::RADIUS + 2),
                                egui::Stroke::new(2.0, p.accent),
                                egui::StrokeKind::Outside,
                            );
                        }
                        if r.clicked() {
                            self.shown_pic = i;
                        }
                    }
                }
            });
        }

        // Made it.
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 10.0) / 2.0;
            for (label, value) in [
                (
                    "Made",
                    match self.cooked.0 {
                        0 => "Not yet".to_string(),
                        1 => "Once".to_string(),
                        n => format!("{n} times"),
                    },
                ),
                (
                    "Last made",
                    self.cooked
                        .1
                        .map(|d| ui::day(d, today))
                        .unwrap_or_else(|| "—".into()),
                ),
            ] {
                egui::Frame::new()
                    .fill(p.paper)
                    .corner_radius(egui::CornerRadius::same(theme::RADIUS))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(half - 24.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                egui::RichText::new(label)
                                    .font(theme::body(12.0))
                                    .color(p.ink2),
                            );
                            let mut first = value.chars();
                            let value = match first.next() {
                                Some(c) => c.to_uppercase().collect::<String>() + first.as_str(),
                                None => value,
                            };
                            ui.label(
                                egui::RichText::new(value)
                                    .font(theme::serif(20.0))
                                    .color(p.ink),
                            );
                        });
                    });
            }
        });
        let made_today = self.cooked.1 == Some(today);
        ui.horizontal(|ui| {
            if made_today {
                ui.label(
                    egui::RichText::new("Made today")
                        .font(theme::medium(14.0))
                        .color(p.ok),
                );
                if ui::link(ui, "Undo").clicked() {
                    doc.change("take it back", |b| b.unmark_cooked(r.id, today));
                }
            } else if ui::button(ui, "I made this today", Btn::Primary).clicked() {
                doc.change("mark it as made", |b| b.mark_cooked(r.id, today));
            }
        });

        // Notes.
        ui.add_space(4.0);
        ui::h2(ui, "Our notes");
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.note)
                .hint_text("Add a note: what you changed, who loved it…")
                .font(theme::body(14.0))
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 8)),
        );
        let enter =
            resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
        if enter {
            // Enter adds the note; Shift+Enter starts a new line.
            self.note = self.note.trim_end_matches('\n').to_string();
        }
        if !self.note.trim().is_empty()
            && (enter || ui::button(ui, "Add note", Btn::Secondary).clicked())
        {
            let text = std::mem::take(&mut self.note);
            doc.change("add the note", |b| b.add_note(r.id, today, &text));
        }
        let mut remove = None;
        for n in &self.notes {
            let shown = egui::Frame::new()
                .inner_margin(Margin {
                    left: 12,
                    right: 0,
                    top: 2,
                    bottom: 2,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui::text(ui, n.text.as_str(), theme::body(14.0), p.ink);
                    ui.horizontal(|ui| {
                        ui::small(ui, ui::day(n.day, today), p.ink2);
                        ui.add_space(10.0);
                        let r = ui.add(
                            egui::Label::new(
                                egui::RichText::new("Remove")
                                    .font(theme::body(12.0))
                                    .color(p.ink2),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            remove = Some(n.id);
                        }
                    });
                });
            let rect = shown.response.rect;
            ui.painter().line_segment(
                [rect.left_top(), rect.left_bottom()],
                egui::Stroke::new(2.0, p.line2),
            );
        }
        if let Some(nid) = remove {
            doc.change("remove the note", |b| b.delete_note(nid));
        }
    }

    fn right_page(&mut self, ui: &mut egui::Ui, doc: &mut Doc, lookup: &Lookup, r: &Recipe) {
        let p = ui::pal(ui);
        ui.spacing_mut().item_spacing.y = 10.0;
        let mut kick: Vec<&str> = Vec::new();
        if let Some(c) = lookup.chapter(r.chapter) {
            kick.push(c);
        }
        for c in &self.collections {
            if let Some(n) = lookup.collection(*c) {
                kick.push(n);
            }
        }
        let number = format!("No. {}", r.index_no);
        if !r.index_no.is_empty() {
            kick.push(&number);
        }
        if !kick.is_empty() {
            ui::kicker(ui, &kick.join(" · "));
        }
        ui::h1(ui, &r.name, 38.0);
        if !r.description.is_empty() {
            ui::para(ui, r.description.as_str(), theme::body(15.0), p.ink2, 640.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let fact = |ui: &mut egui::Ui, label: &str, value: String| {
                ui.label(
                    egui::RichText::new(format!("{label} {value}").trim_start().to_string())
                        .font(theme::body(14.0))
                        .color(p.ink2),
                );
            };
            if let Some(m) = r.prep_min {
                fact(ui, "Prep", minutes(m));
            }
            if let Some(m) = r.cook_min {
                fact(ui, "Cook", minutes(m));
            }
            if let (Some(_), Some(_)) = (r.prep_min, r.cook_min) {
                fact(ui, "Total", minutes(r.total_min().unwrap_or(0)));
            }
            if let Some(e) = cookbook_core::print::energy(r.kcal, r.kj) {
                fact(ui, "", e);
            }
            if let Some(new) = ui::stars(ui, r.rating, 18.0, true) {
                doc.change("change the rating", |b| b.set_rating(r.id, new));
            }
        });
        if !r.source.is_empty() {
            ui::small(ui, format!("From {}", r.source), p.ink2);
        }
        ui.add_space(6.0);

        let narrow = ui.available_width() < 560.0;
        let ing_w = if narrow {
            ui.available_width()
        } else {
            (ui.available_width() * 0.42).clamp(230.0, 320.0)
        };
        let mut ingredients = |ui: &mut egui::Ui| {
            ui.set_width(ing_w);
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            ui::h2(ui, "Ingredients");
            if let Some(base) = r.serves {
                ui.horizontal(|ui| {
                    let now = self.serves.unwrap_or(base);
                    if ui::round(ui, "−", "Fewer people").clicked() && now > 1 {
                        self.serves = Some(now - 1);
                    }
                    ui.label(
                        egui::RichText::new(format!("Serves {now}"))
                            .font(theme::medium(14.0))
                            .color(p.ink),
                    );
                    if ui::round(ui, "+", "More people").clicked() {
                        self.serves = Some(now + 1);
                    }
                });
            }
            let base = r.serves.unwrap_or(0);
            let factor = match (r.serves, self.serves) {
                (Some(a), Some(b)) if a > 0 && a != b => b as f64 / a as f64,
                _ => 1.0,
            };
            if factor != 1.0 {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Changed from {base}"))
                            .font(theme::body(13.0))
                            .color(p.accent),
                    );
                    if ui::link(ui, "Back to as written").clicked() {
                        self.serves = None;
                    }
                });
            }
            let list = r.ingredient_list();
            if list.is_empty() {
                ui::muted(ui, "No ingredients yet.");
            }
            for ing in &list {
                match ing {
                    Ingredient::Heading(h) => {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(h)
                                .font(theme::serif_medium(15.0))
                                .color(p.ink),
                        );
                    }
                    _ => {
                        let (lead, rest) = ing.parts(factor);
                        let mut job = egui::text::LayoutJob::default();
                        let fmt = |font, color| egui::TextFormat {
                            font_id: font,
                            color,
                            ..Default::default()
                        };
                        if !lead.is_empty() {
                            job.append(&lead, 0.0, fmt(theme::semi(15.0), p.ink));
                            job.append(" ", 0.0, fmt(theme::body(15.0), p.ink));
                        }
                        job.append(&rest, 0.0, fmt(theme::body(15.0), p.ink));
                        job.wrap.max_width = ing_w;
                        ui.add(egui::Label::new(job).wrap());
                    }
                }
            }
            if !list.is_empty() {
                ui.add_space(6.0);
                if ui::button(ui, "Add to shopping list", Btn::Secondary).clicked() {
                    if let Some(n) = doc.change("add to the shopping list", |b| {
                        b.add_recipe_to_shopping(r, factor)
                    }) {
                        doc.toast(match n {
                            1 => "Added 1 thing to the shopping list".to_string(),
                            n => format!("Added {n} things to the shopping list"),
                        });
                    }
                }
            }
        };
        let method = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            ui::h2(ui, "Method");
            let steps = r.steps();
            if steps.is_empty() {
                ui::muted(ui, "No method yet.");
            }
            for (i, s) in steps.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui::fixed_label(ui, 20.0, format!("{}", i + 1), theme::serif(17.0), p.accent);
                    let w = ui.available_width();
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.add_space(1.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(s)
                                    .font(theme::body(15.0))
                                    .color(p.ink)
                                    .line_height(Some(22.0)),
                            )
                            .wrap(),
                        );
                    });
                });
            }
            if !r.microwave.is_empty() {
                ui.add_space(2.0);
                ui::small(ui, format!("Microwave {}", r.microwave), p.ink2);
            }
        };
        if narrow {
            ingredients(ui);
            ui.add_space(12.0);
            method(ui);
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 30.0;
                ui.vertical(|ui| ingredients(ui));
                ui.vertical(|ui| method(ui));
            });
        }
        if !r.notes.trim().is_empty() {
            ui.add_space(14.0);
            ui::h2(ui, "Cook's notes");
            for line in r.notes.lines().filter(|l| !l.trim().is_empty()) {
                ui::para(ui, line.trim(), theme::body(15.0), p.ink, 720.0);
            }
        }
    }
}
