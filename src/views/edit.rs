//! Adding or changing a recipe: its details, ingredients and method typed
//! one to a line, its pictures, and the collections it's in. Nothing is
//! changed until Save.

use std::collections::BTreeSet;
use std::path::PathBuf;

use cookbook_core::model::{Id, Recipe};
use cookbook_core::picture::{self, Prepared};
use eframe::egui::{self, vec2, Margin, TextureHandle};

use crate::app::{Action, Route};
use crate::doc::Doc;
use crate::pictures::{self, Pictures};
use crate::theme;
use crate::ui::{self, Btn};
use crate::views::{today, Lookup};

enum Pic {
    Kept(Id),
    New(Box<Prepared>, Option<TextureHandle>),
}

pub struct Editor {
    draft: Recipe,
    prep: String,
    cook: String,
    serves: String,
    collections: BTreeSet<Id>,
    pics: Vec<Pic>,
    removed: Vec<Id>,
    confirm_delete: bool,
    error: Option<String>,
    focus_name: bool,
}

/// Read and add picture files to a recipe straight away (dropped on it).
pub fn add_pictures_now(ctx: &egui::Context, doc: &mut Doc, recipe: Id, paths: &[PathBuf]) {
    let _ = ctx;
    let mut added = 0;
    for path in paths {
        match std::fs::read(path)
            .map_err(|e| cookbook_core::Error::Io(path.clone(), e))
            .and_then(|b| picture::prepare(&b))
        {
            Ok(p) => {
                if doc
                    .change("add the picture", |b| b.add_picture(recipe, &p))
                    .is_some()
                {
                    added += 1;
                }
            }
            Err(e) => doc.toast(e.to_string()),
        }
    }
    if added > 0 {
        doc.toast(match added {
            1 => "Picture added".to_string(),
            n => format!("{n} pictures added"),
        });
    }
}

fn num(s: &str) -> Result<Option<u32>, ()> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<u32>().map(Some).map_err(|_| ())
}

impl Editor {
    pub fn new(doc: &Doc, lookup: &Lookup, id: Option<Id>) -> Editor {
        let b = &doc.book;
        let draft = id
            .and_then(|id| b.recipe(id).ok().flatten())
            .unwrap_or_else(|| Recipe::new(today()));
        let show = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        Editor {
            prep: show(draft.prep_min),
            cook: show(draft.cook_min),
            serves: show(draft.serves),
            collections: id
                .and_then(|id| b.recipe_collections(id).ok())
                .unwrap_or_default()
                .into_iter()
                .filter(|c| lookup.collections.iter().any(|x| x.id == *c))
                .collect(),
            pics: id
                .and_then(|id| b.pictures(id).ok())
                .unwrap_or_default()
                .into_iter()
                .map(Pic::Kept)
                .collect(),
            removed: Vec::new(),
            confirm_delete: false,
            error: None,
            focus_name: id.is_none(),
            draft,
        }
    }

    /// Read picture files and add them to the recipe being edited.
    pub fn add_files(&mut self, ctx: &egui::Context, doc: &mut Doc, paths: &[PathBuf]) {
        for path in paths {
            match std::fs::read(path)
                .map_err(|e| cookbook_core::Error::Io(path.clone(), e))
                .and_then(|b| picture::prepare(&b))
            {
                Ok(p) => {
                    let tex = pictures::texture(ctx, &format!("new-{}", path.display()), &p.thumb);
                    self.pics.push(Pic::New(Box::new(p), tex));
                }
                Err(e) => doc.toast(e.to_string()),
            }
        }
    }

    fn save(&mut self, doc: &mut Doc) -> Option<Id> {
        let (Ok(prep), Ok(cook), Ok(serves)) =
            (num(&self.prep), num(&self.cook), num(&self.serves))
        else {
            self.error =
                Some("Prep, cook and serves need whole numbers, such as 20, or nothing.".into());
            return None;
        };
        if self.draft.name.trim().is_empty() {
            self.error = Some("Give the recipe a name.".into());
            return None;
        }
        let mut r = self.draft.clone();
        r.prep_min = prep;
        r.cook_min = cook;
        r.serves = serves;
        let collections = self.collections.clone();
        let removed = self.removed.clone();
        let today = today();
        let pics = &self.pics;
        let id = doc.change("save the recipe", |b| {
            let id = b.save_recipe(&r, today)?;
            for c in b.collections()? {
                b.set_in_collection(id, c.id, collections.contains(&c.id))?;
            }
            for p in &removed {
                b.delete_picture(*p)?;
            }
            let mut order = Vec::new();
            for p in pics {
                order.push(match p {
                    Pic::Kept(pid) => *pid,
                    Pic::New(prepared, _) => b.add_picture(id, prepared)?,
                });
            }
            b.order_pictures(&order)?;
            Ok(id)
        })?;
        Some(id)
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        lookup: &Lookup,
        pics: &mut Pictures,
        actions: &mut Vec<Action>,
    ) {
        let p = ui::pal(ui);
        let id = (self.draft.id != 0).then_some(self.draft.id);
        ui.horizontal(|ui| {
            ui::h1(
                ui,
                if id.is_some() {
                    "Edit recipe"
                } else {
                    "New recipe"
                },
                30.0,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::button(ui, "Save", Btn::Primary).clicked() {
                    if let Some(id) = self.save(doc) {
                        actions.push(Action::Go(Route::Recipe(id)));
                    }
                }
                if ui::button(ui, "Cancel", Btn::Secondary).clicked() {
                    actions.push(Action::Go(match id {
                        Some(id) => Route::Recipe(id),
                        None => Route::Browse,
                    }));
                }
                if id.is_some()
                    && !self.confirm_delete
                    && ui::button(ui, "Delete recipe", Btn::Danger).clicked()
                {
                    self.confirm_delete = true;
                }
            });
        });
        if let (true, Some(rid)) = (self.confirm_delete, id) {
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(theme::mix(p.paper, p.heat, 0.12))
                .corner_radius(egui::CornerRadius::same(theme::RADIUS))
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Delete “{}” with its pictures and notes? This can't be undone.",
                                self.draft.name
                            ))
                            .font(theme::body(15.0)),
                        );
                        if ui::button(ui, "Delete it", Btn::Danger).clicked()
                            && doc
                                .change("delete the recipe", |b| b.delete_recipe(rid))
                                .is_some()
                        {
                            doc.toast(format!("Deleted “{}”", self.draft.name));
                            actions.push(Action::Go(Route::Browse));
                        }
                        if ui::button(ui, "Keep it", Btn::Secondary).clicked() {
                            self.confirm_delete = false;
                        }
                    });
                });
        }
        if let Some(e) = &self.error {
            ui.add_space(6.0);
            ui::small(ui, e.as_str(), p.heat);
        }
        ui.add_space(12.0);

        let wide = ui.available_width() >= 940.0;
        let side_w = if wide { 340.0 } else { ui.available_width() };
        let mut side = |ui: &mut egui::Ui, me: &mut Editor| {
            ui.set_width(side_w);
            ui::page(ui, Margin::same(20), |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                ui::h2(ui, "Pictures");
                me.pictures_ui(ui, doc, pics);
            });
            ui.add_space(14.0);
            ui::page(ui, Margin::same(20), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui::h2(ui, "Collections");
                if lookup.collections.is_empty() {
                    ui::muted(ui, "No collections yet. Make one in the list on the left, such as Christmas or Weeknights.");
                }
                for c in &lookup.collections {
                    let mut on = me.collections.contains(&c.id);
                    if ui
                        .checkbox(
                            &mut on,
                            egui::RichText::new(&c.name).font(theme::body(15.0)),
                        )
                        .changed()
                    {
                        if on {
                            me.collections.insert(c.id);
                        } else {
                            me.collections.remove(&c.id);
                        }
                    }
                }
                ui.add_space(6.0);
                ui.checkbox(
                    &mut me.draft.favourite,
                    egui::RichText::new("Favourite").font(theme::body(15.0)),
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Rating").font(theme::body(15.0)));
                    if let Some(r) = ui::stars(ui, me.draft.rating, 22.0, true) {
                        me.draft.rating = r;
                    }
                });
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.vertical(|ui| side(ui, self));
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    self.main_ui(ui, lookup);
                });
            });
        } else {
            self.main_ui(ui, lookup);
            ui.add_space(14.0);
            side(ui, self);
        }
    }

    fn main_ui(&mut self, ui: &mut egui::Ui, lookup: &Lookup) {
        let p = ui::pal(ui);
        ui::page(ui, Margin::same(22), |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;
            ui::field(ui, "Name", |ui| {
                let r = ui::text_input(
                    ui,
                    &mut self.draft.name,
                    "e.g. Lemon chicken traybake",
                    f32::INFINITY,
                );
                if self.focus_name {
                    r.request_focus();
                    self.focus_name = false;
                }
            });
            let w = ui.available_width();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let col = (w - 14.0) / 2.0;
                ui.vertical(|ui| {
                    ui.set_width(col);
                    ui::field(ui, "Chapter", |ui| {
                        let mut options: Vec<(Option<Id>, String)> =
                            vec![(None, "No chapter".into())];
                        options
                            .extend(lookup.chapters.iter().map(|c| (Some(c.id), c.name.clone())));
                        ui::select(ui, "chapter", &mut self.draft.chapter, &options, col - 16.0);
                    });
                });
                ui.vertical(|ui| {
                    ui.set_width(col);
                    ui::field(ui, "Where it's from", |ui| {
                        ui::text_input(
                            ui,
                            &mut self.draft.source,
                            "e.g. Nan's card box",
                            f32::INFINITY,
                        );
                    });
                });
            });
            ui::field(ui, "Description", |ui| {
                ui::text_area(
                    ui,
                    &mut self.draft.description,
                    "A line or two about it (optional)",
                    2,
                );
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (label, value, hint) in [
                    ("Prep (minutes)", &mut self.prep, "15"),
                    ("Cook (minutes)", &mut self.cook, "30"),
                    ("Serves", &mut self.serves, "4"),
                ] {
                    ui.vertical(|ui| {
                        ui.set_width(130.0);
                        ui::field(ui, label, |ui| {
                            ui::text_input(ui, value, hint, 110.0);
                        });
                    });
                }
            });
            ui::field(ui, "Ingredients", |ui| {
                ui::small(
                    ui,
                    "One to a line, amount first: “600 g baby potatoes”, “1½ cups milk”, “Salt and pepper”. A line ending in “:” is a heading, such as “For the sauce:”.",
                    p.ink2,
                );
                ui::text_area(
                    ui,
                    &mut self.draft.ingredients,
                    "8 chicken thighs\n600 g baby potatoes\n2 lemons",
                    8,
                );
            });
            ui::field(ui, "Method", |ui| {
                ui::small(ui, "One step to a line. They're numbered for you.", p.ink2);
                ui::text_area(
                    ui,
                    &mut self.draft.method,
                    "Heat the oven to 220°C.\nToss the potatoes in the oil…",
                    8,
                );
            });
        });
    }

    fn pictures_ui(&mut self, ui: &mut egui::Ui, doc: &mut Doc, pics: &mut Pictures) {
        let p = ui::pal(ui);
        let w = ui.available_width();
        if self.pics.is_empty() {
            ui::no_picture(ui, vec2(w, (w * 0.6).round()), &self.draft.name, true);
        }
        let mut make_main = None;
        let mut remove = None;
        let n = self.pics.len();
        let cell = ((w - 8.0) / 2.0).floor();
        if n > 0 {
            egui::Grid::new("edit-pics")
                .spacing(vec2(8.0, 8.0))
                .show(ui, |ui| {
                    for (i, pic) in self.pics.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            let size = vec2(cell, (cell * 0.75).round());
                            let tex = match pic {
                                Pic::Kept(id) => pics.get(ui.ctx(), &doc.book, *id, true),
                                Pic::New(_, t) => t.clone(),
                            };
                            match tex {
                                Some(t) => {
                                    pictures::show(ui, &t, size, true);
                                }
                                None => {
                                    ui::no_picture(ui, size, "?", false);
                                }
                            }
                            ui.horizontal(|ui| {
                                if i == 0 {
                                    ui.label(
                                        egui::RichText::new("Main picture")
                                            .font(theme::medium(12.0))
                                            .color(p.accent),
                                    );
                                } else if ui::link(ui, "Make main").clicked() {
                                    make_main = Some(i);
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let r = ui.add(
                                            egui::Label::new(
                                                egui::RichText::new("Remove")
                                                    .font(theme::body(12.0))
                                                    .color(p.heat),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            remove = Some(i);
                                        }
                                    },
                                );
                            });
                        });
                        if i % 2 == 1 || i + 1 == n {
                            ui.end_row();
                        }
                    }
                });
        }
        if let Some(i) = make_main {
            let pic = self.pics.remove(i);
            self.pics.insert(0, pic);
        }
        if let Some(i) = remove {
            if let Pic::Kept(id) = self.pics.remove(i) {
                self.removed.push(id);
            }
        }
        if ui::button(ui, "Add pictures…", Btn::Secondary).clicked() {
            if let Some(files) = rfd::FileDialog::new()
                .set_title("Add pictures")
                .add_filter("Pictures", &picture::EXTENSIONS)
                .pick_files()
            {
                let ctx = ui.ctx().clone();
                self.add_files(&ctx, doc, &files);
            }
        }
        ui::small(ui, "Or drop picture files onto the window. A photo of the original handwritten card works well too.", p.ink2);
    }
}
