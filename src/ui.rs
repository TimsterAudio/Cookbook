//! Shared pieces of the interface: headings, buttons, chips, stars, fields
//! and the open page that recipes sit on.

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout,
    Margin, Response, Sense, Stroke, StrokeKind, Ui,
};

use crate::theme::{self, alpha, mix, Palette, RADIUS};

pub fn pal(ui: &Ui) -> Palette {
    Palette::of(ui.ctx())
}

/// The open page: the frame round a recipe, a form or a list.
pub fn page<R>(ui: &mut Ui, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    Frame::new()
        .fill(p.page)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn h1(ui: &mut Ui, text: &str, size: f32) -> Response {
    let p = pal(ui);
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::serif(size))
                .color(p.ink),
        )
        .wrap(),
    )
}

pub fn h2(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    ui.label(
        egui::RichText::new(text)
            .font(theme::serif(19.0))
            .color(p.ink),
    )
}

/// Small capitals over a heading: "MAINS · WEEKNIGHTS".
pub fn kicker(ui: &mut Ui, text: &str) {
    let p = pal(ui);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(theme::semi(12.0))
            .extra_letter_spacing(1.4)
            .color(p.accent),
    );
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    let p = pal(ui);
    ui.add(
        egui::Label::new(
            egui::RichText::new(text.into())
                .font(theme::body(14.0))
                .color(p.ink2),
        )
        .wrap(),
    )
}

pub fn small(ui: &mut Ui, text: impl Into<String>, color: Color32) -> Response {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text.into())
                .font(theme::body(13.0))
                .color(color),
        )
        .wrap(),
    )
}

pub fn text(ui: &mut Ui, text: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(text.into()).font(font).color(color)).wrap())
}

/// Wrapped text no wider than `max`.
pub fn para(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32, max: f32) {
    let w = ui.available_width().min(max);
    ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_max_width(w);
        ui.add(egui::Label::new(egui::RichText::new(s.into()).font(font).color(color)).wrap());
    });
}

/// Text cut short with … to fit `width`.
pub fn fixed_label(
    ui: &mut Ui,
    width: f32,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Response {
    ui.allocate_ui_with_layout(
        vec2(width, 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            ui.add(
                egui::Label::new(egui::RichText::new(text.into()).font(font).color(color))
                    .truncate(),
            )
        },
    )
    .inner
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Primary,
    Secondary,
    Danger,
}

/// A pill-shaped button.
pub fn button(ui: &mut Ui, label: &str, kind: Btn) -> Response {
    let p = pal(ui);
    let font = theme::medium(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.ink);
    let size = vec2(galley.size().x + 30.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let h = response.hovered();
    let (fill, border, color) = match kind {
        Btn::Primary => {
            let f = if h {
                mix(p.accent, p.ink, 0.18)
            } else {
                p.accent
            };
            (f, f, p.on_accent)
        }
        Btn::Secondary => (
            if h { p.tint } else { p.page },
            if h { p.ink2 } else { p.line2 },
            p.ink,
        ),
        Btn::Danger => (p.page, if h { p.heat } else { p.line2 }, p.heat),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(18),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A small round button holding one symbol (−, +, ×, ‹).
pub fn round(ui: &mut Ui, symbol: &str, tip: &str) -> Response {
    let p = pal(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let h = r.hovered();
    ui.painter().circle(
        rect.center(),
        13.5,
        if h { p.tint } else { p.page },
        Stroke::new(1.0, if h { p.ink2 } else { p.line2 }),
    );
    ui.painter().text(
        rect.center() - vec2(0.0, 1.0),
        Align2::CENTER_CENTER,
        symbol,
        theme::medium(16.0),
        p.ink,
    );
    r.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tip)
}

/// A choice shaped like a pill, filled when chosen.
pub fn chip(ui: &mut Ui, label: &str, on: bool) -> Response {
    let p = pal(ui);
    let font = theme::medium(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.ink);
    let size = vec2(galley.size().x + 24.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = response.hovered();
    let (fill, border, color) = if on {
        (p.ink, p.ink, p.paper)
    } else if hovered {
        (p.tint, p.ink2, p.ink)
    } else {
        (p.page, p.line2, p.ink2)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(15),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A text link in the accent colour.
pub fn link(ui: &mut Ui, label: &str) -> Response {
    let p = pal(ui);
    ui.add(
        egui::Label::new(
            egui::RichText::new(label)
                .font(theme::medium(14.0))
                .color(p.accent),
        )
        .sense(Sense::click()),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Five stars. When `edit`, clicking one sets the rating (clicking the
/// rating again clears it); returns the new rating.
pub fn stars(ui: &mut Ui, rating: u8, size: f32, edit: bool) -> Option<u8> {
    let p = pal(ui);
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let sense = if edit { Sense::click() } else { Sense::hover() };
        let cells: Vec<(egui::Rect, Response)> = (0..5)
            .map(|_| ui.allocate_exact_size(vec2(size, size), sense))
            .collect();
        let hover = if edit {
            cells
                .iter()
                .position(|(_, r)| r.hovered())
                .map(|i| i as u8 + 1)
        } else {
            None
        };
        for (i, (rect, r)) in cells.into_iter().enumerate() {
            let n = i as u8 + 1;
            let lit = n <= hover.unwrap_or(rating);
            let color = if lit { p.accent } else { alpha(p.ink2, 0.35) };
            star(ui.painter(), rect.center(), size * 0.46, color, lit);
            if edit && r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                out = Some(if rating == n { 0 } else { n });
            }
        }
    });
    out
}

fn star(painter: &egui::Painter, c: egui::Pos2, r: f32, color: Color32, filled: bool) {
    let pts: Vec<egui::Pos2> = (0..10)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32) / 5.0 - std::f32::consts::FRAC_PI_2;
            let rr = if i % 2 == 0 { r } else { r * 0.45 };
            pos2(c.x + rr * a.cos(), c.y + rr * a.sin())
        })
        .collect();
    if filled {
        // A star isn't convex: fill it as five triangles round the middle.
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            painter.add(egui::Shape::convex_polygon(
                vec![c, a, b],
                color,
                Stroke::NONE,
            ));
        }
    } else {
        let mut closed = pts.clone();
        closed.push(pts[0]);
        painter.add(egui::Shape::line(closed, Stroke::new(1.2, color)));
    }
}

/// A labelled form field.
pub fn field<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.label(
            egui::RichText::new(label)
                .font(theme::medium(13.0))
                .color(p.ink2),
        );
        add(ui)
    })
    .inner
}

/// A one-line text box.
pub fn text_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let p = pal(ui);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(egui::RichText::new(hint).color(alpha(p.ink2, 0.8)))
            .font(theme::body(15.0))
            .desired_width(width)
            .margin(Margin::symmetric(10, 8)),
    )
}

/// A box for several lines.
pub fn text_area(ui: &mut Ui, value: &mut String, hint: &str, rows: usize) -> Response {
    let p = pal(ui);
    ui.add(
        egui::TextEdit::multiline(value)
            .hint_text(egui::RichText::new(hint).color(alpha(p.ink2, 0.8)))
            .font(theme::body(15.0))
            .desired_width(f32::INFINITY)
            .desired_rows(rows)
            .margin(Margin::symmetric(10, 8)),
    )
}

/// A drop-down of `options`, showing the chosen one's label.
pub fn select<T: PartialEq + Clone>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    options: &[(T, String)],
    width: f32,
) -> bool {
    let current = options
        .iter()
        .find(|o| o.0 == *value)
        .map(|o| o.1.clone())
        .unwrap_or_default();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(egui::RichText::new(current).font(theme::body(14.0)))
        .width(width)
        .height(420.0)
        .show_ui(ui, |ui| {
            for (v, label) in options {
                if ui
                    .selectable_label(
                        *v == *value,
                        egui::RichText::new(label).font(theme::body(14.0)),
                    )
                    .clicked()
                    && *v != *value
                {
                    *value = v.clone();
                    changed = true;
                }
            }
        });
    changed
}

/// A full-width rule.
pub fn rule(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, color),
    );
}

/// A box with a short message, for "no recipes yet".
pub fn empty(ui: &mut Ui, title: &str, body: &str) {
    let p = pal(ui);
    ui.add_space(36.0);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(
            egui::RichText::new(title)
                .font(theme::serif(22.0))
                .color(p.ink),
        );
        let w = 440.0f32.min(ui.available_width());
        ui.allocate_ui(vec2(w, 0.0), |ui| {
            ui.set_max_width(w);
            ui.vertical_centered(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(body)
                            .font(theme::body(15.0))
                            .color(p.ink2),
                    )
                    .wrap(),
                );
            });
        });
    });
    ui.add_space(36.0);
}

/// A tinted box standing in for a picture, with the recipe's first letter.
pub fn no_picture(ui: &mut Ui, size: egui::Vec2, name: &str, big: bool) -> Response {
    let p = pal(ui);
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS), p.tint);
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        theme::serif(if big { 64.0 } else { 26.0 }),
        alpha(p.accent, 0.55),
    );
    r
}

/// A day written the way people say it: "2 November", with the year when
/// it isn't this one.
pub fn day(d: jiff::civil::Date, today: jiff::civil::Date) -> String {
    if d == today {
        "today".into()
    } else if Some(d) == today.yesterday().ok() {
        "yesterday".into()
    } else if d.year() == today.year() {
        d.strftime("%-d %B").to_string()
    } else {
        d.strftime("%-d %B %Y").to_string()
    }
}
