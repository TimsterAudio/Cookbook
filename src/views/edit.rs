//! Adding or changing a recipe: its details, ingredients and method typed
//! one to a line, its pictures, and the collections it's in. Nothing is
//! changed until Save.

use std::collections::BTreeSet;
use std::path::PathBuf;

use cookbook_core::model::{steps, Id, IngredientRow, Recipe};
use cookbook_core::picture::{self, Prepared};
use cookbook_core::qty;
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
    kcal: String,
    kj: String,
    collections: BTreeSet<Id>,
    /// Collections typed in that don't exist yet; made on Save.
    new_collections: Vec<String>,
    collection_text: String,
    pics: Vec<Pic>,
    removed: Vec<Id>,
    confirm_delete: bool,
    error: Option<String>,
    focus_name: bool,
    /// A row being dragged to a new place.
    drag: Option<(List, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum List {
    Ingredients,
    Steps,
}

const QTY_W: f32 = 64.0;
const UNIT_W: f32 = 84.0;
const HANDLE_W: f32 = 18.0;

fn ing_id(i: usize, field: &str) -> egui::Id {
    egui::Id::new(("edit-ingredient", i, field))
}

fn step_id(i: usize) -> egui::Id {
    egui::Id::new(("edit-step", i))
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
            kcal: show(draft.kcal),
            kj: show(draft.kj),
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
            new_collections: Vec::new(),
            collection_text: String::new(),
            drag: None,
            draft: {
                let mut d = draft;
                if d.ingredients.is_empty() {
                    d.ingredients.push(IngredientRow::default());
                }
                if d.method.is_empty() {
                    d.method.push(String::new());
                }
                d
            },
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
        let (Ok(kcal), Ok(kj)) = (num(&self.kcal), num(&self.kj)) else {
            self.error = Some("Calories and kilojoules need whole numbers, or nothing.".into());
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
        r.kcal = kcal;
        r.kj = kj;
        let collections = self.collections.clone();
        let new_collections = self.new_collections.clone();
        let removed = self.removed.clone();
        let today = today();
        let pics = &self.pics;
        let id = doc.change("save the recipe", |b| {
            let id = b.save_recipe(&r, today)?;
            for c in b.collections()? {
                b.set_in_collection(id, c.id, collections.contains(&c.id))?;
            }
            for name in &new_collections {
                let existing = b
                    .collections()?
                    .into_iter()
                    .find(|c| c.name.eq_ignore_ascii_case(name.trim()));
                let cid = match existing {
                    Some(c) => c.id,
                    None => b.add_collection(name)?,
                };
                b.set_in_collection(id, cid, true)?;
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

        let w = ui.available_width();
        let gap = 18.0;
        if w >= 1180.0 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(290.0);
                    self.pictures_card(ui, doc, pics);
                });
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    self.details_card(ui, lookup);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    self.lists_card(ui);
                });
            });
        } else if w >= 780.0 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(320.0);
                    self.details_card(ui, lookup);
                    ui.add_space(14.0);
                    self.pictures_card(ui, doc, pics);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    self.lists_card(ui);
                });
            });
        } else {
            self.details_card(ui, lookup);
            ui.add_space(14.0);
            self.lists_card(ui);
            ui.add_space(14.0);
            self.pictures_card(ui, doc, pics);
        }
    }

    // ------------------------------------------------------------ details

    fn details_card(&mut self, ui: &mut egui::Ui, lookup: &Lookup) {
        ui::page(ui, Margin::same(20), |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui::h2(ui, "Details");
            let w = ui.available_width();
            ui::field(ui, "Name", |ui| {
                let r = ui::text_input(ui, &mut self.draft.name, "e.g. Lemon chicken traybake", w);
                if self.focus_name {
                    r.request_focus();
                    self.focus_name = false;
                }
            });
            ui::field(ui, "Chapter", |ui| {
                let mut options: Vec<(Option<Id>, String)> = vec![(None, "No chapter".into())];
                options.extend(lookup.chapters.iter().map(|c| (Some(c.id), c.name.clone())));
                ui::select(ui, "chapter", &mut self.draft.chapter, &options, w - 16.0);
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let col = ((w - 20.0) / 3.0).floor();
                for (label, value, hint) in [
                    ("Prep (min)", &mut self.prep, "15"),
                    ("Cook (min)", &mut self.cook, "30"),
                    ("Serves", &mut self.serves, "4"),
                ] {
                    ui.vertical(|ui| {
                        ui.set_width(col);
                        ui::field(ui, label, |ui| {
                            ui::text_input(ui, value, hint, col);
                        });
                    });
                }
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let col = ((w - 20.0) / 3.0).floor();
                for (label, value, hint) in [
                    ("Index no.", &mut self.draft.index_no, "12"),
                    ("Cal a serve", &mut self.kcal, "410"),
                    ("kJ a serve", &mut self.kj, "1716"),
                ] {
                    ui.vertical(|ui| {
                        ui.set_width(col);
                        ui::field(ui, label, |ui| {
                            ui::text_input(ui, value, hint, col);
                        });
                    });
                }
            });
            ui::field(ui, "Where it's from", |ui| {
                ui::text_input(ui, &mut self.draft.source, "e.g. Nan's card box", w);
            });
            ui::field(ui, "Description", |ui| {
                ui::text_area(
                    ui,
                    &mut self.draft.description,
                    "A line or two about it (optional)",
                    2,
                );
            });
            ui::field(ui, "Rating", |ui| {
                if let Some(r) = ui::stars(ui, self.draft.rating, 24.0, true) {
                    self.draft.rating = r;
                }
            });
            ui::field(ui, "Collections", |ui| self.collections_ui(ui, lookup, w));
            ui.checkbox(
                &mut self.draft.favourite,
                egui::RichText::new("Favourite").font(theme::body(15.0)),
            );
        });
    }

    /// The collections it's in as chips (click to take it out), the others
    /// to click to put it in, and a box to make a new one.
    fn collections_ui(&mut self, ui: &mut egui::Ui, lookup: &Lookup, w: f32) {
        let p = ui::pal(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for c in &lookup.collections {
                let on = self.collections.contains(&c.id);
                let label = if on {
                    format!("{}  ×", c.name)
                } else {
                    format!("+ {}", c.name)
                };
                let tip = if on {
                    "Take it out of this collection"
                } else {
                    "Put it in this collection"
                };
                if ui::chip(ui, &label, on).on_hover_text(tip).clicked() {
                    if on {
                        self.collections.remove(&c.id);
                    } else {
                        self.collections.insert(c.id);
                    }
                }
            }
            let mut drop = None;
            for (i, name) in self.new_collections.iter().enumerate() {
                if ui::chip(ui, &format!("{name}  ×"), true)
                    .on_hover_text("New: made when you save")
                    .clicked()
                {
                    drop = Some(i);
                }
            }
            if let Some(i) = drop {
                self.new_collections.remove(i);
            }
        });
        let r = ui::text_input(
            ui,
            &mut self.collection_text,
            "New collection, e.g. Christmas",
            w,
        );
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let name = self.collection_text.trim().to_string();
            if !name.is_empty() {
                match lookup
                    .collections
                    .iter()
                    .find(|c| c.name.eq_ignore_ascii_case(&name))
                {
                    Some(c) => {
                        self.collections.insert(c.id);
                    }
                    None => {
                        if !self
                            .new_collections
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(&name))
                        {
                            self.new_collections.push(name);
                        }
                    }
                }
                self.collection_text.clear();
                r.request_focus();
            }
        }
        if lookup.collections.is_empty() && self.new_collections.is_empty() {
            ui::small(
                ui,
                "Type a name and press Enter to make a collection.",
                p.ink2,
            );
        }
    }

    // ------------------------------------------------------------ ingredients and method

    fn lists_card(&mut self, ui: &mut egui::Ui) {
        let p = ui::pal(ui);
        ui::page(ui, Margin::same(20), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui::h2(ui, "Ingredients");
            ui::small(
                ui,
                "Amount, unit and ingredient in their own boxes, so the recipe can be made for more or fewer people. Paste a whole list into any box and it's split into rows.",
                p.ink2,
            );
            self.ingredients_ui(ui);
            ui.add_space(14.0);
            ui::h2(ui, "Method");
            ui::small(
                ui,
                "A box for each step. Enter starts the next one. Drag the dots at the left of a row to move it.",
                p.ink2,
            );
            self.steps_ui(ui);
            ui.add_space(14.0);
            ui::field(ui, "Microwave", |ui| {
                ui::text_input(
                    ui,
                    &mut self.draft.microwave,
                    "e.g. 1100 watt: adjust the times to suit your oven",
                    ui.available_width(),
                );
            });
            ui.add_space(6.0);
            ui::h2(ui, "Cook's notes");
            ui::text_area(
                ui,
                &mut self.draft.notes,
                "Tips, swaps, what to serve it with, where it came from",
                4,
            );
        });
    }

    fn ingredients_ui(&mut self, ui: &mut egui::Ui) {
        let p = ui::pal(ui);
        let w = ui.available_width();
        let name_w = (w - HANDLE_W - QTY_W - UNIT_W - 28.0 - 4.0 * 6.0).max(120.0);

        // A list pasted into one of the boxes becomes rows.
        let mut ids = Vec::new();
        for (i, row) in self.draft.ingredients.iter().enumerate() {
            ids.push((i, ing_id(i, "name")));
            if !row.heading {
                ids.push((i, ing_id(i, "qty")));
                ids.push((i, ing_id(i, "unit")));
            }
        }
        if let Some((i, text)) = take_paste(ui, &ids) {
            let rows = qty::rows(&text);
            if !rows.is_empty() {
                // Into an empty row, the list takes its place; otherwise it
                // goes after it.
                if self.draft.ingredients[i].is_empty() {
                    self.draft.ingredients.splice(i..=i, rows);
                } else {
                    self.draft.ingredients.splice(i + 1..i + 1, rows);
                }
                ui.memory_mut(|m| m.stop_text_input());
            }
        }

        // Column labels.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_space(HANDLE_W);
            for (label, width) in [("Amount", QTY_W), ("Unit", UNIT_W), ("Ingredient", name_w)] {
                ui.allocate_ui(vec2(width, 16.0), |ui| {
                    ui.set_width(width);
                    ui.label(
                        egui::RichText::new(label)
                            .font(theme::medium(12.0))
                            .color(p.ink2),
                    );
                });
            }
        });

        let mut rects = Vec::new();
        let mut remove = None;
        let mut add_after = None;
        let mut focus = None;
        let n = self.draft.ingredients.len();
        for i in 0..n {
            let r = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if handle(ui, egui::Id::new(("ing-handle", i))).drag_started() {
                    self.drag = Some((List::Ingredients, i));
                }
                let row = &mut self.draft.ingredients[i];
                if row.heading {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut row.name)
                            .id(ing_id(i, "name"))
                            .hint_text("Heading, e.g. For the sauce")
                            .font(theme::semi(15.0))
                            .desired_width(QTY_W + UNIT_W + name_w + 12.0)
                            .margin(Margin::symmetric(8, 6)),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        add_after = Some(i);
                    }
                } else {
                    // Hints only in an empty row, so they aren't taken for
                    // something typed.
                    let blank = row.is_empty();
                    let hint = |h: &'static str| if blank { h } else { "" };
                    let a = cell(ui, &mut row.qty, ing_id(i, "qty"), hint("2"), QTY_W);
                    let b = cell(ui, &mut row.unit, ing_id(i, "unit"), hint("cups"), UNIT_W);
                    let c = cell(
                        ui,
                        &mut row.name,
                        ing_id(i, "name"),
                        hint("Ingredient"),
                        name_w,
                    );
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if a.lost_focus() && enter {
                        focus = Some(ing_id(i, "unit"));
                    } else if b.lost_focus() && enter {
                        focus = Some(ing_id(i, "name"));
                    } else if c.lost_focus() && enter {
                        add_after = Some(i);
                    }
                }
                if ui::round(ui, "×", "Take this line out").clicked() {
                    remove = Some(i);
                }
            });
            rects.push(r.response.rect);
        }
        if let Some(i) = remove {
            self.draft.ingredients.remove(i);
            if self.draft.ingredients.is_empty() {
                self.draft.ingredients.push(IngredientRow::default());
            }
        }
        if let Some(i) = add_after {
            self.draft
                .ingredients
                .insert(i + 1, IngredientRow::default());
            focus = Some(ing_id(i + 1, "qty"));
        }
        if let Some(id) = focus {
            ui.memory_mut(|m| m.request_focus(id));
        }
        self.drop_drag(ui, List::Ingredients, &rects);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ui::button(ui, "+ Ingredient", Btn::Secondary).clicked() {
                self.draft.ingredients.push(IngredientRow::default());
                let i = self.draft.ingredients.len() - 1;
                ui.memory_mut(|m| m.request_focus(ing_id(i, "qty")));
            }
            if ui::button(ui, "+ Heading", Btn::Secondary)
                .on_hover_text("A line such as “For the sauce” to group the ingredients under")
                .clicked()
            {
                self.draft.ingredients.push(IngredientRow::heading(""));
                let i = self.draft.ingredients.len() - 1;
                ui.memory_mut(|m| m.request_focus(ing_id(i, "name")));
            }
        });
    }

    fn steps_ui(&mut self, ui: &mut egui::Ui) {
        let p = ui::pal(ui);
        let w = ui.available_width();
        let box_w = (w - HANDLE_W - 22.0 - 28.0 - 3.0 * 6.0).max(120.0);
        let mut rects = Vec::new();
        let mut remove = None;
        let mut split = None;
        let n = self.draft.method.len();
        for i in 0..n {
            let r = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if handle(ui, egui::Id::new(("step-handle", i))).drag_started() {
                    self.drag = Some((List::Steps, i));
                }
                ui.allocate_ui(vec2(22.0, 30.0), |ui| {
                    ui.set_width(22.0);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!("{}", i + 1))
                            .font(theme::serif(18.0))
                            .color(p.accent),
                    );
                });
                let r = ui.add(
                    egui::TextEdit::multiline(&mut self.draft.method[i])
                        .id(step_id(i))
                        .hint_text(if i == 0 {
                            "e.g. Heat the oven to 220°C."
                        } else {
                            ""
                        })
                        .font(theme::body(15.0))
                        .desired_width(box_w)
                        .desired_rows(2)
                        .margin(Margin::symmetric(8, 6)),
                );
                if r.changed() && self.draft.method[i].contains('\n') {
                    split = Some(i);
                }
                if ui::round(ui, "×", "Take this step out").clicked() {
                    remove = Some(i);
                }
            });
            rects.push(r.response.rect);
        }
        if let Some(i) = split {
            // Enter starts a new step; a pasted list becomes a step a line.
            let text = std::mem::take(&mut self.draft.method[i]);
            let ends_open = text.ends_with('\n');
            let mut parts: Vec<String> = text
                .split('\n')
                .flat_map(|l| steps(l).into_iter().next())
                .collect();
            if parts.is_empty() || ends_open {
                parts.push(String::new());
            }
            let last = i + parts.len() - 1;
            self.draft.method.splice(i..=i, parts);
            ui.memory_mut(|m| m.request_focus(step_id(last)));
        }
        if let Some(i) = remove {
            self.draft.method.remove(i);
            if self.draft.method.is_empty() {
                self.draft.method.push(String::new());
            }
        }
        self.drop_drag(ui, List::Steps, &rects);
        if ui::button(ui, "+ Step", Btn::Secondary).clicked() {
            self.draft.method.push(String::new());
            let i = self.draft.method.len() - 1;
            ui.memory_mut(|m| m.request_focus(step_id(i)));
        }
    }

    /// While a row of `list` is dragged, show where it would go; when it's
    /// let go, move it there.
    fn drop_drag(&mut self, ui: &mut egui::Ui, list: List, rects: &[egui::Rect]) {
        let Some((l, from)) = self.drag else { return };
        if l != list || rects.is_empty() {
            return;
        }
        let p = ui::pal(ui);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let y = ui
            .ctx()
            .pointer_interact_pos()
            .map(|p| p.y)
            .unwrap_or(rects[from].center().y);
        let to = rects.iter().filter(|r| r.center().y < y).count();
        let line_y = if to == 0 {
            rects[0].top() - 2.0
        } else {
            rects[to - 1].bottom() + 2.0
        };
        let r0 = rects[0];
        ui.painter().line_segment(
            [
                egui::pos2(r0.left(), line_y),
                egui::pos2(r0.right(), line_y),
            ],
            egui::Stroke::new(2.5, p.accent),
        );
        if !ui.input(|i| i.pointer.any_down()) {
            self.drag = None;
            let to = if to > from { to - 1 } else { to };
            if to != from {
                match list {
                    List::Ingredients => {
                        let row = self.draft.ingredients.remove(from);
                        self.draft.ingredients.insert(to, row);
                    }
                    List::Steps => {
                        let step = self.draft.method.remove(from);
                        self.draft.method.insert(to, step);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ pictures

    fn pictures_card(&mut self, ui: &mut egui::Ui, doc: &mut Doc, pics: &mut Pictures) {
        let p = ui::pal(ui);
        ui::page(ui, Margin::same(20), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui::h2(ui, "Pictures");
            let w = ui.available_width();
            let big = vec2(w, (w * 0.75).round());
            let tex_of = |pic: &Pic, pics: &mut Pictures, ui: &egui::Ui, thumb: bool| match pic {
                Pic::Kept(id) => pics.get(ui.ctx(), &doc.book, *id, thumb),
                Pic::New(_, t) => t.clone(),
            };
            match self
                .pics
                .first()
                .and_then(|pic| tex_of(pic, pics, ui, false))
            {
                Some(t) => {
                    pictures::show(ui, &t, big, true);
                }
                None => {
                    ui::no_picture(ui, big, &self.draft.name, true);
                }
            }
            // Small pictures: click one to make it the main one; × takes
            // it off. The last tile adds more.
            let per_row = 4;
            let gap = 8.0;
            let tile = ((w - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
            let mut make_main = None;
            let mut remove = None;
            let mut add = false;
            let count = self.pics.len() + 1;
            for start in (0..count).step_by(per_row) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for i in start..(start + per_row).min(count) {
                        let size = vec2(tile, (tile * 0.75).round());
                        if i == self.pics.len() {
                            let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
                            let h = r.hovered();
                            ui.painter().rect(
                                rect,
                                egui::CornerRadius::same(theme::RADIUS),
                                if h { p.tint } else { p.page },
                                egui::Stroke::new(1.0, if h { p.ink2 } else { p.line2 }),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "+",
                                theme::medium(22.0),
                                p.ink2,
                            );
                            if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Add pictures…")
                                .clicked()
                            {
                                add = true;
                            }
                            continue;
                        }
                        let r = match tex_of(&self.pics[i], pics, ui, true) {
                            Some(t) => pictures::show(ui, &t, size, true),
                            None => ui::no_picture(ui, size, "?", false),
                        };
                        let r = r.interact(egui::Sense::click());
                        if i == 0 {
                            ui.painter().rect_stroke(
                                r.rect.expand(1.5),
                                egui::CornerRadius::same(theme::RADIUS + 2),
                                egui::Stroke::new(2.0, p.accent),
                                egui::StrokeKind::Outside,
                            );
                        }
                        let x = egui::Rect::from_center_size(
                            r.rect.right_top() + vec2(-11.0, 11.0),
                            vec2(18.0, 18.0),
                        );
                        let xr = ui
                            .interact(x, egui::Id::new(("pic-x", i)), egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Take this picture off");
                        if r.hovered() || xr.hovered() {
                            ui.painter()
                                .circle_filled(x.center(), 9.0, theme::alpha(p.ink, 0.75));
                            ui.painter().text(
                                x.center() - vec2(0.0, 1.0),
                                egui::Align2::CENTER_CENTER,
                                "×",
                                theme::medium(13.0),
                                p.paper,
                            );
                        }
                        if xr.clicked() {
                            remove = Some(i);
                        } else if r
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if i == 0 {
                                "The main picture"
                            } else {
                                "Make this the main picture"
                            })
                            .clicked()
                        {
                            make_main = Some(i);
                        }
                    }
                });
            }
            if let Some(i) = remove {
                if let Pic::Kept(id) = self.pics.remove(i) {
                    self.removed.push(id);
                }
            } else if let Some(i) = make_main {
                let pic = self.pics.remove(i);
                self.pics.insert(0, pic);
            }
            if add {
                if let Some(files) = rfd::FileDialog::new()
                    .set_title("Add pictures")
                    .add_filter("Pictures", &picture::EXTENSIONS)
                    .pick_files()
                {
                    let ctx = ui.ctx().clone();
                    self.add_files(&ctx, doc, &files);
                }
            }
            ui::small(
                ui,
                "Drop pictures onto the window, or click +. The first is the main one, shown in the list and printed; click another to make it the main one. A photo of the original handwritten card can go here too.",
                p.ink2,
            );
        });
    }
}

/// A box in an ingredient row.
fn cell(
    ui: &mut egui::Ui,
    value: &mut String,
    id: egui::Id,
    hint: &str,
    width: f32,
) -> egui::Response {
    let p = ui::pal(ui);
    ui.add(
        egui::TextEdit::singleline(value)
            .id(id)
            .hint_text(egui::RichText::new(hint).color(theme::alpha(p.ink2, 0.6)))
            .font(theme::body(15.0))
            .desired_width(width)
            .margin(Margin::symmetric(8, 6)),
    )
}

/// The dotted handle that drags a row to a new place.
fn handle(ui: &mut egui::Ui, id: egui::Id) -> egui::Response {
    let p = ui::pal(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(HANDLE_W, 30.0), egui::Sense::hover());
    let r = ui.interact(rect, id, egui::Sense::drag());
    let color = if r.hovered() || r.dragged() {
        p.ink
    } else {
        theme::alpha(p.ink2, 0.6)
    };
    for dx in [-3.0, 3.0] {
        for dy in [-6.0, 0.0, 6.0] {
            ui.painter()
                .circle_filled(rect.center() + vec2(dx, dy), 1.6, color);
        }
    }
    r.on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text("Drag to move")
}

/// A paste of several lines into one of `ids` (row, box): taken before the
/// box sees it, since a one-line box would join the lines up.
fn take_paste(ui: &egui::Ui, ids: &[(usize, egui::Id)]) -> Option<(usize, String)> {
    let focused = ui.memory(|m| m.focused())?;
    let row = ids.iter().find(|(_, id)| *id == focused)?.0;
    ui.input_mut(|inp| {
        let at = inp
            .events
            .iter()
            .position(|e| matches!(e, egui::Event::Paste(t) if t.trim().contains('\n')))?;
        match inp.events.remove(at) {
            egui::Event::Paste(t) => Some((row, t)),
            _ => None,
        }
    })
}
