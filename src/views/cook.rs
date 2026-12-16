//! Cook mode: the recipe one step at a time, in big type, for the kitchen
//! bench. Beside each step are the ingredients it uses; the times in a step
//! can be started as timers, which keep going from step to step. The screen
//! stays on while it's open.

use std::time::{Duration, Instant};

use cookbook_core::cook::{self, clock};
use cookbook_core::model::Recipe;
use cookbook_core::qty::Ingredient;
use eframe::egui::{
    self, vec2, Align, Align2, CornerRadius, CursorIcon, Frame, Key, Layout, Margin, Response,
    Sense, Stroke, StrokeKind, Ui,
};

use crate::awake::{chime, Awake};
use crate::theme;
use crate::ui;

/// Timers anyone might want, whatever the step says.
const PRESETS: [u32; 9] = [1, 2, 3, 5, 10, 15, 20, 30, 60];

pub struct CookMode {
    recipe: Recipe,
    /// Made for this many people, when not as written.
    serves: Option<u32>,
    steps: Vec<String>,
    list: Vec<Ingredient>,
    step: usize,
    timers: Vec<Timer>,
    all_ingredients: bool,
    /// The row of ready-made timers is showing.
    presets: bool,
    /// Leaving was asked for while a timer runs.
    confirm_leave: bool,
    _awake: Awake,
}

struct Timer {
    /// "Step 6 · 12–15 minutes".
    label: String,
    total: u32,
    /// Running until then, or paused with this much left.
    ends: Option<Instant>,
    left: u32,
    /// When it ran out, and how many times it has chimed since.
    done: Option<(Instant, u32)>,
}

impl Timer {
    fn left(&self, now: Instant) -> u32 {
        match self.ends {
            Some(e) => e.saturating_duration_since(now).as_secs_f32().ceil() as u32,
            None => self.left,
        }
    }
}

/// What the window should do after a frame.
pub enum Outcome {
    Stay,
    Leave,
}

impl CookMode {
    pub fn new(recipe: Recipe, serves: Option<u32>) -> CookMode {
        CookMode {
            steps: recipe.steps(),
            list: recipe.ingredient_list(),
            recipe,
            serves,
            step: 0,
            timers: Vec::new(),
            all_ingredients: false,
            presets: false,
            confirm_leave: false,
            _awake: Awake::new(),
        }
    }

    pub fn recipe_id(&self) -> cookbook_core::model::Id {
        self.recipe.id
    }

    fn factor(&self) -> f64 {
        match (self.recipe.serves, self.serves) {
            (Some(a), Some(b)) if a > 0 && a != b => b as f64 / a as f64,
            _ => 1.0,
        }
    }

    fn running(&self) -> bool {
        self.timers.iter().any(|t| t.done.is_none())
    }

    fn leave(&mut self) -> Outcome {
        if self.running() {
            self.confirm_leave = true;
            Outcome::Stay
        } else {
            Outcome::Leave
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Outcome {
        let ctx = ui.ctx().clone();
        let p = ui::pal(ui);
        let now = Instant::now();
        let mut outcome = Outcome::Stay;
        let last = self.steps.len().saturating_sub(1);

        // Timers that have just run out chime, and again a few times.
        for t in &mut self.timers {
            if t.done.is_none() && t.ends.is_some_and(|e| e <= now) {
                t.done = Some((now, 1));
                t.left = 0;
                t.ends = None;
                chime();
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                    egui::UserAttentionType::Critical,
                ));
            }
            if let Some((at, n)) = &mut t.done {
                if *n < 3 && now.duration_since(*at) >= Duration::from_secs(4 * *n as u64) {
                    *n += 1;
                    chime();
                }
            }
        }
        if !self.timers.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // Keys: arrows or space to move, Escape to leave.
        if !self.confirm_leave && !ctx.egui_wants_keyboard_input() {
            ctx.input(|i| {
                if (i.key_pressed(Key::ArrowRight)
                    || i.key_pressed(Key::Space)
                    || i.key_pressed(Key::PageDown))
                    && self.step < last
                {
                    self.step += 1;
                }
                if (i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::PageUp)) && self.step > 0 {
                    self.step -= 1;
                }
            });
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                outcome = self.leave();
            }
        }

        let full = ui.max_rect();
        let bottom_h = 96.0;
        // The bar across the top.
        let top = egui::Rect::from_min_size(full.min, vec2(full.width(), 64.0));
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(top.shrink2(vec2(28.0, 0.0))),
            |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if ui::button(ui, "×  Leave cook mode", ui::Btn::Secondary).clicked() {
                        outcome = self.leave();
                    }
                    ui.add_space(18.0);
                    ui.label(
                        egui::RichText::new(&self.recipe.name)
                            .font(theme::serif(22.0))
                            .color(p.ink),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.steps.is_empty() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Step {} of {}",
                                    self.step + 1,
                                    self.steps.len()
                                ))
                                .font(theme::medium(16.0))
                                .color(p.ink2),
                            );
                        }
                    });
                });
            },
        );
        ui.painter()
            .hline(full.x_range(), top.bottom(), Stroke::new(1.0, p.line));
        // Progress along the top line.
        if self.steps.len() > 1 {
            let done = (self.step + 1) as f32 / self.steps.len() as f32;
            ui.painter().line_segment(
                [
                    egui::pos2(full.left(), top.bottom()),
                    egui::pos2(full.left() + full.width() * done, top.bottom()),
                ],
                Stroke::new(3.0, p.accent),
            );
        }

        // The ingredients down the left, the step on the right.
        let body = egui::Rect::from_min_max(
            egui::pos2(full.left(), top.bottom() + 1.0),
            egui::pos2(full.right(), full.bottom() - bottom_h),
        );
        let side_w = (body.width() * 0.3).clamp(260.0, 380.0);
        let side = egui::Rect::from_min_size(body.min, vec2(side_w, body.height()));
        ui.painter().rect_filled(side, 0.0, p.page);
        ui.painter()
            .vline(side.right(), body.y_range(), Stroke::new(1.0, p.line));
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(side.shrink2(vec2(26.0, 24.0))),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("cook-ingredients")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.ingredients(ui));
            },
        );

        let main = egui::Rect::from_min_max(egui::pos2(side.right() + 1.0, body.top()), body.max);
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(main.shrink2(vec2(48.0, 32.0))),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("cook-step", self.step))
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.step_text(ui, now));
            },
        );

        // Timers and the buttons along the bottom.
        let foot =
            egui::Rect::from_min_max(egui::pos2(full.left(), full.bottom() - bottom_h), full.max);
        ui.painter()
            .hline(full.x_range(), foot.top(), Stroke::new(1.0, p.line));
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(foot.shrink2(vec2(28.0, 18.0))),
            |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let buttons_w = 380.0;
                    let timers_w = (ui.available_width() - buttons_w).max(0.0);
                    ui.allocate_ui_with_layout(
                        vec2(timers_w, ui.available_height()),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("cook-timers")
                                .show(ui, |ui| self.timer_cards(ui, now));
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.step < last {
                            if big_button(ui, "Next step  ›", true).clicked() {
                                self.step += 1;
                            }
                        } else if big_button(ui, "Finished", true).clicked() {
                            outcome = self.leave();
                        }
                        ui.add_space(12.0);
                        if self.step > 0 && big_button(ui, "‹  Back", false).clicked() {
                            self.step -= 1;
                        }
                    });
                });
            },
        );

        if self.confirm_leave {
            let modal = egui::Modal::new(egui::Id::new("cook-leave"))
                .frame(
                    egui::Frame::popup(&ctx.global_style())
                        .inner_margin(Margin::same(24))
                        .corner_radius(10),
                )
                .show(&ctx, |ui| {
                    ui.set_width(380.0);
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui::h2(ui, "A timer is still going");
                    ui::para(
                        ui,
                        "Leaving cook mode stops the timers.",
                        theme::body(15.0),
                        p.ink2,
                        380.0,
                    );
                    ui.horizontal(|ui| {
                        if ui::button(ui, "Stop them and leave", ui::Btn::Danger).clicked() {
                            outcome = Outcome::Leave;
                        }
                        if ui::button(ui, "Keep cooking", ui::Btn::Secondary).clicked() {
                            self.confirm_leave = false;
                        }
                    });
                });
            if modal.should_close() {
                self.confirm_leave = false;
            }
        }
        if let Outcome::Leave = outcome {
            self.timers.clear();
        }
        outcome
    }

    fn ingredients(&mut self, ui: &mut Ui) {
        let p = ui::pal(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        let factor = self.factor();
        let step = self.steps.get(self.step).map(String::as_str).unwrap_or("");
        let used = cook::for_step(&self.list, step);
        if let (Some(a), Some(b)) = (self.recipe.serves, self.serves) {
            if a != b {
                ui::small(
                    ui,
                    format!("Amounts for {b}; the recipe is for {a}."),
                    p.accent,
                );
                ui.add_space(4.0);
            }
        }
        if !self.all_ingredients {
            ui::kicker(ui, "For this step");
            ui.add_space(2.0);
            if used.is_empty() {
                ui::para(
                    ui,
                    "Nothing from the list.",
                    theme::body(16.0),
                    p.ink2,
                    f32::INFINITY,
                );
            }
            for &i in &used {
                ingredient(ui, &self.list[i], factor, 19.0);
            }
            ui.add_space(10.0);
            if ui::link(ui, "All the ingredients").clicked() {
                self.all_ingredients = true;
            }
        } else {
            ui::kicker(ui, "All the ingredients");
            ui.add_space(2.0);
            for (n, i) in self.list.iter().enumerate() {
                match i {
                    Ingredient::Heading(h) => {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(h)
                                .font(theme::serif_medium(17.0))
                                .color(p.ink),
                        );
                    }
                    _ => {
                        let r = ingredient(ui, i, factor, 16.0);
                        if used.contains(&n) {
                            let rect = r.rect.expand2(vec2(10.0, 2.0));
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
                                1.0,
                                p.accent,
                            );
                        }
                    }
                }
            }
            ui.add_space(10.0);
            if ui::link(ui, "Just this step's").clicked() {
                self.all_ingredients = false;
            }
        }
    }

    fn step_text(&mut self, ui: &mut Ui, now: Instant) {
        let p = ui::pal(ui);
        let width = ui.available_width().min(900.0);
        if self.steps.is_empty() {
            ui::para(
                ui,
                "This recipe has no method yet. Add its steps with Edit.",
                theme::body(22.0),
                p.ink2,
                width,
            );
            return;
        }
        let step = self.steps[self.step].clone();
        ui.label(
            egui::RichText::new(format!("Step {}", self.step + 1))
                .font(theme::serif_medium(22.0))
                .color(p.accent),
        );
        ui.add_space(6.0);
        ui::para(ui, step.as_str(), theme::body(34.0), p.ink, width);
        ui.add_space(18.0);

        // Timers for the times in this step.
        let found = cook::timers(&step);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for t in &found {
                let label = format!("Start a timer: {}", t.text);
                if ui::button(ui, &label, ui::Btn::Secondary).clicked() {
                    self.start(format!("Step {} · {}", self.step + 1, t.text), t.secs, now);
                }
            }
            let label = if self.presets {
                "Close"
            } else {
                "Another timer…"
            };
            if ui::button(ui, label, ui::Btn::Secondary).clicked() {
                self.presets = !self.presets;
            }
        });
        if self.presets {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for m in PRESETS {
                    let text = if m == 60 {
                        "1 hour".to_string()
                    } else {
                        format!("{m} min")
                    };
                    if ui::chip(ui, &text, false).clicked() {
                        self.start(text, m * 60, now);
                        self.presets = false;
                    }
                }
            });
        }

        if let Some(next) = self.steps.get(self.step + 1) {
            ui.add_space(26.0);
            ui::rule(ui, p.line);
            ui.add_space(10.0);
            ui::para(
                ui,
                format!("Next: {next}"),
                theme::body(18.0),
                p.ink2,
                width,
            );
        }
        if let Some(m) = Some(self.recipe.microwave.trim()).filter(|m| !m.is_empty()) {
            if self.step == self.steps.len() - 1 {
                ui.add_space(20.0);
                ui::para(
                    ui,
                    format!("Microwave {m}"),
                    theme::body(17.0),
                    p.ink2,
                    width,
                );
            }
        }
    }

    fn start(&mut self, label: String, secs: u32, now: Instant) {
        self.timers.push(Timer {
            label,
            total: secs,
            ends: Some(now + Duration::from_secs(secs as u64)),
            left: secs,
            done: None,
        });
    }

    fn timer_cards(&mut self, ui: &mut Ui, now: Instant) {
        let p = ui::pal(ui);
        let mut remove = None;
        ui.spacing_mut().item_spacing.x = 12.0;
        if self.timers.is_empty() {
            ui::small(ui, "Timers you start show here.", p.ink2);
        }
        for (i, t) in self.timers.iter_mut().enumerate() {
            let done = t.done.is_some();
            // A finished timer flashes until it's put away.
            let flash = t.done.is_some_and(|(at, _)| {
                (now.duration_since(at).as_millis() / 500).is_multiple_of(2)
            });
            let fill = if flash {
                p.accent
            } else if done {
                theme::mix(p.page, p.accent, 0.25)
            } else {
                p.page
            };
            let ink = if flash { p.on_accent } else { p.ink };
            let ink2 = if flash { p.on_accent } else { p.ink2 };
            Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.0, if done { p.accent } else { p.line2 }))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(
                                egui::RichText::new(&t.label)
                                    .font(theme::body(12.5))
                                    .color(ink2),
                            );
                            let big = if done {
                                "Done".to_string()
                            } else {
                                clock(t.left(now))
                            };
                            ui.label(egui::RichText::new(big).font(theme::semi(24.0)).color(ink));
                        });
                        ui.add_space(4.0);
                        if done {
                            if ui::button(ui, "OK", ui::Btn::Secondary).clicked() {
                                remove = Some(i);
                            }
                        } else {
                            let paused = t.ends.is_none();
                            if ui::round(
                                ui,
                                if paused { "▶" } else { "⏸" },
                                if paused { "Carry on" } else { "Pause" },
                            )
                            .clicked()
                            {
                                if paused {
                                    t.ends = Some(now + Duration::from_secs(t.left as u64));
                                } else {
                                    t.left = t.left(now);
                                    t.ends = None;
                                }
                            }
                            if ui::round(ui, "×", "Stop this timer").clicked() {
                                remove = Some(i);
                            }
                        }
                    });
                })
                .response
                .on_hover_text(format!("A {} timer", clock(t.total)));
        }
        if let Some(i) = remove {
            self.timers.remove(i);
        }
    }
}

/// One ingredient: the amount in bold, then what it is.
fn ingredient(ui: &mut Ui, i: &Ingredient, factor: f64, size: f32) -> Response {
    let p = ui::pal(ui);
    let (lead, rest) = i.parts(factor);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    if !lead.is_empty() {
        job.append(
            &lead,
            0.0,
            egui::TextFormat::simple(theme::semi(size), p.ink),
        );
        job.append(" ", 0.0, egui::TextFormat::simple(theme::body(size), p.ink));
    }
    job.append(
        &rest,
        0.0,
        egui::TextFormat::simple(theme::body(size), p.ink),
    );
    ui.label(job)
}

/// A large rounded button, easy to hit with a floury finger.
fn big_button(ui: &mut Ui, label: &str, primary: bool) -> Response {
    let p = ui::pal(ui);
    let font = theme::medium(19.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.ink);
    let size = vec2((galley.size().x + 56.0).max(150.0), 58.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let h = r.hovered();
    let (fill, border, color) = if primary {
        let f = if h {
            theme::mix(p.accent, p.ink, 0.18)
        } else {
            p.accent
        };
        (f, f, p.on_accent)
    } else {
        (
            if h { p.tint } else { p.page },
            if h { p.ink2 } else { p.line2 },
            p.ink,
        )
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(29),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    r.on_hover_cursor(CursorIcon::PointingHand)
}
