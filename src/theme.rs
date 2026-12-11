//! Cookbook's look: warm paper, brown ink, terracotta for the thing that
//! matters on a screen (the chosen chapter, the main button), Fraunces for
//! headings and Inter for everything else.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Theme,
};

/// One corner radius runs through the app.
pub const RADIUS: u8 = 8;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// The window background.
    pub paper: Color32,
    /// The open book, inputs and cards.
    pub page: Color32,
    /// Lines between things.
    pub line: Color32,
    /// Stronger lines: input borders, buttons.
    pub line2: Color32,
    /// A tinted fill: the chosen row, empty picture boxes.
    pub tint: Color32,
    pub ink: Color32,
    pub ink2: Color32,
    pub accent: Color32,
    /// Text on the accent.
    pub on_accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub heat: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const LIGHT: Palette = Palette {
    dark: false,
    paper: hex(0xf7f1e6),
    page: hex(0xfffaf1),
    line: hex(0xe3d7c3),
    line2: hex(0xd9ccb6),
    tint: hex(0xefe2cc),
    ink: hex(0x2b2118),
    ink2: hex(0x6b5d4f),
    accent: hex(0x9c4223),
    on_accent: hex(0xffffff),
    ok: hex(0x4f6b3a),
    warn: hex(0xa8700c),
    heat: hex(0xb3362b),
};

pub const DARK: Palette = Palette {
    dark: true,
    paper: hex(0x1d1814),
    page: hex(0x26201b),
    line: hex(0x3a3129),
    line2: hex(0x4d4136),
    tint: hex(0x342a21),
    ink: hex(0xf1e8da),
    ink2: hex(0xb5a796),
    accent: hex(0xe08a63),
    on_accent: hex(0x1d1814),
    ok: hex(0x9cc27f),
    warn: hex(0xe2b04e),
    heat: hex(0xf0806c),
};

impl Palette {
    pub fn of(ctx: &egui::Context) -> Palette {
        match ctx.theme() {
            Theme::Dark => DARK,
            Theme::Light => LIGHT,
        }
    }
}

/// `c` at opacity `a` (0–1).
pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A mix of `a` and `b`, `t` of the way to `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    let (a, b) = (a.to_array(), b.to_array());
    Color32::from_rgba_unmultiplied(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3]))
}

// ---------------------------------------------------------------- fonts

const F_BODY: &str = "inter";
const F_MEDIUM: &str = "inter-medium";
const F_SEMI: &str = "inter-semibold";
const F_SERIF: &str = "fraunces-semibold";
const F_SERIF_MEDIUM: &str = "fraunces-medium";

/// Inter, regular.
pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_BODY.into()))
}

/// Inter, medium.
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_MEDIUM.into()))
}

/// Inter, semibold.
pub fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_SEMI.into()))
}

/// Fraunces, semibold: headings and recipe names.
pub fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_SERIF.into()))
}

/// Fraunces, medium: smaller headings.
pub fn serif_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_SERIF_MEDIUM.into()))
}

/// The fonts are built into the program. egui's own fonts stay behind them
/// for the few symbols they lack.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 5] = [
        (F_BODY, include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        (F_MEDIUM, include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        (F_SEMI, include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        (
            F_SERIF,
            include_bytes!("../assets/fonts/Fraunces-SemiBold.ttf"),
        ),
        (
            F_SERIF_MEDIUM,
            include_bytes!("../assets/fonts/Fraunces-Medium.ttf"),
        ),
    ];
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (name, bytes) in faces {
        defs.font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![name.to_owned()];
        // Inter for anything the serif lacks, then egui's own.
        if name != F_BODY {
            chain.push(F_BODY.to_owned());
        }
        chain.extend(fallback.iter().cloned());
        defs.families.insert(FontFamily::Name(name.into()), chain);
    }
    defs.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, F_BODY.to_owned());
    ctx.set_fonts(defs);
}

// ---------------------------------------------------------------- egui style

fn visuals(p: &Palette) -> egui::Visuals {
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let r = CornerRadius::same(RADIUS);
    v.override_text_color = Some(p.ink);
    v.panel_fill = p.paper;
    v.window_fill = p.page;
    v.window_stroke = Stroke::new(1.0, p.line2);
    v.window_corner_radius = r;
    v.menu_corner_radius = r;
    v.window_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: alpha(Color32::BLACK, if p.dark { 0.4 } else { 0.12 }),
    };
    v.popup_shadow = v.window_shadow;
    v.extreme_bg_color = p.page;
    v.faint_bg_color = p.tint;
    v.code_bg_color = p.tint;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = alpha(p.accent, 0.25);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.heat;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.page;
    w.noninteractive.weak_bg_fill = p.page;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
    for (state, border) in [
        (&mut w.inactive, p.line2),
        (&mut w.hovered, p.ink2),
        (&mut w.active, p.accent),
        (&mut w.open, p.ink2),
    ] {
        state.bg_fill = p.page;
        state.weak_bg_fill = p.page;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.5, p.ink);
        state.corner_radius = CornerRadius::same(5);
        state.expansion = 0.0;
    }
    w.hovered.weak_bg_fill = mix(p.page, p.tint, 0.6);
    w.hovered.bg_fill = mix(p.page, p.tint, 0.6);
    w.active.fg_stroke = Stroke::new(1.5, p.accent);
    v
}

fn style(p: &Palette) -> egui::Style {
    let mut s = egui::Style {
        visuals: visuals(p),
        ..Default::default()
    };
    s.text_styles = [
        (TextStyle::Small, body(13.0)),
        (TextStyle::Body, body(15.0)),
        (TextStyle::Button, medium(14.0)),
        (TextStyle::Heading, serif(32.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    s.spacing.item_spacing = egui::vec2(8.0, 8.0);
    s.spacing.button_padding = egui::vec2(10.0, 7.0);
    s.spacing.interact_size.y = 34.0;
    s.spacing.combo_width = 160.0;
    s.spacing.text_edit_width = 280.0;
    s.spacing.menu_margin = egui::Margin::same(6);
    s.spacing.icon_width = 18.0;
    s.spacing.icon_width_inner = 11.0;
    s.spacing.scroll = egui::style::ScrollStyle::solid();
    s.interaction.selectable_labels = false;
    s.url_in_tooltip = false;
    s
}

/// Install both looks; egui picks one from the theme preference.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_style_of(Theme::Light, style(&LIGHT));
    ctx.set_style_of(Theme::Dark, style(&DARK));
}
