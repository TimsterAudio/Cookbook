//! Printing: a recipe, or the shopping list, laid out on A4 pages and made
//! into a PDF by Cookbook itself, with its own fonts. The window sends the
//! PDF to a printer, or saves it.
//!
//! A recipe prints as one column: the heading (with the main picture to
//! the right), then the ingredients, then the method underneath, then the
//! cook's notes and the family's notes. Each page has the recipe's name,
//! the day it was printed and the page number at the foot.

use std::collections::HashMap;

use jiff::civil::Date;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, TextDirection};
use krilla::Document;

use crate::fonts;
use crate::model::{Note, Recipe, ShoppingItem};
use crate::qty::Ingredient;

/// What to print of one recipe.
pub struct RecipePage<'a> {
    pub recipe: &'a Recipe,
    pub chapter: Option<&'a str>,
    /// Made for this many people; the ingredients are scaled to suit.
    pub serves: Option<u32>,
    /// The main picture's JPEG, if it has one.
    pub picture: Option<&'a [u8]>,
    pub notes: &'a [Note],
    pub today: Date,
}

/// A recipe as a PDF.
pub fn recipe(page: &RecipePage) -> Result<Vec<u8>, String> {
    let m = Measure::new();
    let pages = recipe_pages(&m, page);
    render(&pages, page.picture, &page.recipe.name)
}

/// The shopping list as a PDF, ticked items left off.
pub fn shopping(title: &str, items: &[ShoppingItem], today: Date) -> Result<Vec<u8>, String> {
    let m = Measure::new();
    let pages = shopping_pages(&m, title, items, today);
    render(&pages, None, "Shopping list")
}

/// Calories and kilojoules a serve, "410 Cal · 1716 kJ a serve".
pub fn energy(kcal: Option<u32>, kj: Option<u32>) -> Option<String> {
    let parts: Vec<String> = [
        kcal.map(|c| format!("{c} Cal")),
        kj.map(|k| format!("{k} kJ")),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| format!("{} a serve", parts.join(" · ")))
}

pub fn minutes(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} hr"),
        (h, m) => format!("{h} hr {m} min"),
    }
}

// ------------------------------------------------------------ the page

const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const LEFT: f32 = 51.0;
const WIDTH: f32 = PAGE_W - 2.0 * LEFT;
const TOP: f32 = 48.0;
/// Text stops here; the footer is below.
const BOTTOM: f32 = PAGE_H - 64.0;
const PIC_W: f32 = 170.0;
const PIC_H: f32 = 150.0;

type Rgb = [u8; 3];
const INK: Rgb = [0x2b, 0x21, 0x18];
const INK2: Rgb = [0x6b, 0x5d, 0x4f];
const ACCENT: Rgb = [0x9c, 0x42, 0x23];
const LINE: Rgb = [0xd9, 0xcc, 0xb6];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    Body,
    Semi,
    Serif,
    SerifMedium,
}

impl Face {
    const ALL: [Face; 4] = [Face::Body, Face::Semi, Face::Serif, Face::SerifMedium];

    fn bytes(self) -> &'static [u8] {
        match self {
            Face::Body => fonts::INTER_REGULAR,
            Face::Semi => fonts::INTER_SEMIBOLD,
            Face::Serif => fonts::FRAUNCES_SEMIBOLD,
            Face::SerifMedium => fonts::FRAUNCES_MEDIUM,
        }
    }
}

/// Something drawn on a page; `y` is from the top, and a text's `y` is its
/// baseline.
#[derive(Debug, Clone, PartialEq)]
enum Cmd {
    Text {
        x: f32,
        y: f32,
        face: Face,
        size: f32,
        color: Rgb,
        text: String,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        width: f32,
        color: Rgb,
    },
    /// A box to tick.
    Square { x: f32, y: f32, size: f32 },
    /// The recipe's picture.
    Picture { x: f32, y: f32, w: f32, h: f32 },
}

/// How wide text is, from the fonts' own measurements.
struct Measure {
    faces: HashMap<Face, ttf_parser::Face<'static>>,
}

impl Measure {
    fn new() -> Measure {
        Measure {
            faces: Face::ALL
                .iter()
                .filter_map(|f| Some((*f, ttf_parser::Face::parse(f.bytes(), 0).ok()?)))
                .collect(),
        }
    }

    fn width(&self, face: Face, size: f32, text: &str) -> f32 {
        let Some(f) = self.faces.get(&face) else {
            return text.chars().count() as f32 * size * 0.55;
        };
        let units: f32 = text
            .chars()
            .map(|c| {
                f.glyph_index(c)
                    .or_else(|| f.glyph_index('?'))
                    .and_then(|g| f.glyph_hor_advance(g))
                    .unwrap_or(0) as f32
            })
            .sum();
        units * size / f.units_per_em() as f32
    }
}

/// A stretch of text in one face and colour.
#[derive(Clone)]
struct Run {
    face: Face,
    color: Rgb,
    text: String,
}

fn run(face: Face, color: Rgb, text: impl Into<String>) -> Run {
    Run {
        face,
        color,
        text: text.into(),
    }
}

/// Part of a line: where it starts, and its text.
#[derive(Debug, PartialEq)]
struct Seg {
    dx: f32,
    face: Face,
    color: Rgb,
    text: String,
}

/// Break runs of text into lines no wider than `width`.
fn wrap(m: &Measure, runs: &[Run], size: f32, width: f32) -> Vec<Vec<Seg>> {
    // Words, each with its face and whether a space comes before it.
    let mut words: Vec<(Face, Rgb, String, bool)> = Vec::new();
    let mut space = false;
    for r in runs {
        let text = r.text.replace(['\n', '\t'], " ");
        for (i, piece) in text.split(' ').enumerate() {
            if i > 0 {
                space = true;
            }
            if piece.is_empty() {
                continue;
            }
            words.push((
                r.face,
                r.color,
                piece.to_string(),
                space && !words.is_empty(),
            ));
            space = false;
        }
    }
    let mut lines: Vec<Vec<Seg>> = Vec::new();
    let mut line: Vec<Seg> = Vec::new();
    let mut x = 0.0;
    for (face, color, word, spaced) in words {
        let mut word = word;
        loop {
            let sp = if spaced && !line.is_empty() {
                m.width(face, size, " ")
            } else {
                0.0
            };
            let w = m.width(face, size, &word);
            if !line.is_empty() && x + sp + w > width {
                lines.push(std::mem::take(&mut line));
                x = 0.0;
                continue;
            }
            if line.is_empty() && w > width {
                // A word wider than the line: as much as fits, then the rest.
                let mut cut = word.len();
                for (i, _) in word.char_indices().rev() {
                    if i > 0 && m.width(face, size, &word[..i]) <= width {
                        cut = i;
                        break;
                    }
                }
                let rest = word.split_off(cut);
                line.push(Seg {
                    dx: 0.0,
                    face,
                    color,
                    text: word,
                });
                lines.push(std::mem::take(&mut line));
                x = 0.0;
                word = rest;
                if word.is_empty() {
                    break;
                }
                continue;
            }
            // Join the last piece when it's in the same face and colour.
            match line.last_mut() {
                Some(last) if last.face == face && last.color == color => {
                    if sp > 0.0 {
                        last.text.push(' ');
                    }
                    last.text.push_str(&word);
                }
                _ => line.push(Seg {
                    dx: x + sp,
                    face,
                    color,
                    text: word,
                }),
            }
            x += sp + w;
            break;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Lays things out down the page, starting a new page when one is full.
struct Flow<'m> {
    m: &'m Measure,
    pages: Vec<Vec<Cmd>>,
    y: f32,
}

impl<'m> Flow<'m> {
    fn new(m: &'m Measure) -> Flow<'m> {
        Flow {
            m,
            pages: vec![Vec::new()],
            y: TOP,
        }
    }

    fn push(&mut self, c: Cmd) {
        if let Some(p) = self.pages.last_mut() {
            p.push(c);
        }
    }

    /// Room for `h` more, or a new page.
    fn need(&mut self, h: f32) {
        if self.y + h > BOTTOM && self.y > TOP + 1.0 {
            self.pages.push(Vec::new());
            self.y = TOP;
        }
    }

    fn gap(&mut self, h: f32) {
        if self.y > TOP + 1.0 {
            self.y += h;
        }
    }

    /// Text wrapped to `width` at `x`. `keep` is room wanted after its
    /// first line, so a heading isn't left alone at the foot of a page.
    fn text(&mut self, x: f32, width: f32, runs: &[Run], size: f32, leading: f32, keep: f32) {
        let lines = wrap(self.m, runs, size, width);
        for (i, line) in lines.into_iter().enumerate() {
            self.need(leading + if i == 0 { keep } else { 0.0 });
            let base = self.y + size;
            for s in line {
                self.push(Cmd::Text {
                    x: x + s.dx,
                    y: base,
                    face: s.face,
                    size,
                    color: s.color,
                    text: s.text,
                });
            }
            self.y += leading;
        }
    }

    fn lines(&self, runs: &[Run], size: f32, width: f32) -> usize {
        wrap(self.m, runs, size, width).len()
    }

    fn rule(&mut self, color: Rgb, width: f32) {
        self.push(Cmd::Line {
            x1: LEFT,
            y1: self.y,
            x2: LEFT + WIDTH,
            width,
            color,
        });
    }

    fn heading(&mut self, text: &str) {
        self.gap(16.0);
        self.text(
            LEFT,
            WIDTH,
            &[run(Face::Serif, INK, text)],
            15.0,
            21.0,
            40.0,
        );
        self.y += 3.0;
    }

    /// The name, date and page number at the foot of every page.
    fn finish(mut self, name: &str, today: Date) -> Vec<Vec<Cmd>> {
        let n = self.pages.len();
        let date = today.strftime("%-d/%m/%Y").to_string();
        for (i, page) in self.pages.iter_mut().enumerate() {
            let y = PAGE_H - 44.0;
            page.push(Cmd::Line {
                x1: LEFT,
                y1: y,
                x2: LEFT + WIDTH,
                width: 0.5,
                color: LINE,
            });
            let right = if n > 1 {
                format!("Printed {date} · Page {} of {n}", i + 1)
            } else {
                format!("Printed {date}")
            };
            let rw = self.m.width(Face::Body, 8.0, &right);
            let mut left = name.to_string();
            while !left.is_empty() && self.m.width(Face::Body, 8.0, &left) > WIDTH - rw - 20.0 {
                left.pop();
            }
            page.push(Cmd::Text {
                x: LEFT,
                y: y + 14.0,
                face: Face::Body,
                size: 8.0,
                color: INK2,
                text: left,
            });
            page.push(Cmd::Text {
                x: LEFT + WIDTH - rw,
                y: y + 14.0,
                face: Face::Body,
                size: 8.0,
                color: INK2,
                text: right,
            });
        }
        self.pages
    }
}

/// A JPEG's or PNG's width and height in pixels.
fn picture_size(bytes: &[u8]) -> Option<(f32, f32)> {
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    (w > 0 && h > 0).then_some((w as f32, h as f32))
}

fn recipe_pages(m: &Measure, page: &RecipePage) -> Vec<Vec<Cmd>> {
    let r = page.recipe;
    let factor = match (r.serves, page.serves) {
        (Some(a), Some(b)) if a > 0 => b as f64 / a as f64,
        _ => 1.0,
    };
    let mut f = Flow::new(m);

    // The heading, with the picture to its right.
    let pic = page.picture.and_then(picture_size).map(|(w, h)| {
        let s = (PIC_W / w).min(PIC_H / h);
        (w * s, h * s)
    });
    let text_w = match pic {
        Some((w, _)) => WIDTH - w - 18.0,
        None => WIDTH,
    };
    let top = f.y;
    let mut kicker: Vec<String> = page.chapter.map(str::to_string).into_iter().collect();
    if !r.index_no.is_empty() {
        kicker.push(format!("No. {}", r.index_no));
    }
    if !kicker.is_empty() {
        let k = kicker.join(" · ").to_uppercase();
        f.text(LEFT, text_w, &[run(Face::Semi, ACCENT, k)], 8.5, 14.0, 0.0);
        f.y += 4.0;
    }
    f.text(
        LEFT,
        text_w,
        &[run(Face::Serif, INK, &r.name)],
        24.0,
        29.0,
        0.0,
    );
    f.y += 4.0;
    if !r.description.trim().is_empty() {
        f.text(
            LEFT,
            text_w,
            &[run(Face::Body, INK2, r.description.trim())],
            11.0,
            15.0,
            0.0,
        );
        f.y += 4.0;
    }
    let mut facts = Vec::new();
    if let Some(m) = r.prep_min {
        facts.push(format!("Prep {}", minutes(m)));
    }
    if let Some(m) = r.cook_min {
        facts.push(format!("Cook {}", minutes(m)));
    }
    if let Some(s) = page.serves.or(r.serves) {
        facts.push(format!("Serves {s}"));
    }
    if let Some(e) = energy(r.kcal, r.kj) {
        facts.push(e);
    }
    if !facts.is_empty() {
        f.text(
            LEFT,
            text_w,
            &[run(Face::Body, INK2, facts.join("  ·  "))],
            10.0,
            14.0,
            0.0,
        );
    }
    if !r.source.trim().is_empty() {
        f.text(
            LEFT,
            text_w,
            &[run(Face::Body, INK2, format!("From {}", r.source.trim()))],
            10.0,
            14.0,
            0.0,
        );
    }
    if let Some((w, h)) = pic {
        f.push(Cmd::Picture {
            x: LEFT + WIDTH - w,
            y: top,
            w,
            h,
        });
        f.y = f.y.max(top + h);
    }
    f.y += 12.0;
    f.rule(LINE, 0.8);
    f.y += 4.0;

    // Ingredients, then the method underneath.
    f.heading("Ingredients");
    if factor != 1.0 {
        if let (Some(a), Some(b)) = (r.serves, page.serves) {
            f.text(
                LEFT,
                WIDTH,
                &[run(
                    Face::Body,
                    ACCENT,
                    format!("Amounts for {b}; the recipe is written for {a}."),
                )],
                9.5,
                14.0,
                0.0,
            );
            f.y += 2.0;
        }
    }
    let list = r.ingredient_list();
    if list.is_empty() {
        f.text(
            LEFT,
            WIDTH,
            &[run(Face::Body, INK2, "No ingredients.")],
            10.5,
            15.0,
            0.0,
        );
    }
    for ing in &list {
        match ing {
            Ingredient::Heading(h) => {
                f.gap(5.0);
                f.text(
                    LEFT,
                    WIDTH,
                    &[run(Face::SerifMedium, INK, h)],
                    11.0,
                    16.0,
                    15.0,
                );
            }
            _ => {
                let (lead, rest) = ing.parts(factor);
                let runs = if lead.is_empty() {
                    vec![run(Face::Body, INK, rest)]
                } else {
                    vec![
                        run(Face::Semi, INK, lead),
                        run(Face::Body, INK, format!(" {rest}")),
                    ]
                };
                f.text(LEFT, WIDTH, &runs, 10.5, 15.0, 0.0);
            }
        }
    }

    f.heading("Method");
    let steps = r.steps();
    if steps.is_empty() {
        f.text(
            LEFT,
            WIDTH,
            &[run(Face::Body, INK2, "No method.")],
            10.5,
            15.0,
            0.0,
        );
    }
    for (i, s) in steps.iter().enumerate() {
        let runs = [run(Face::Body, INK, s)];
        let n = f.lines(&runs, 10.5, WIDTH - 24.0);
        // A step of a few lines stays together.
        f.need((n as f32 * 15.0).min(120.0));
        f.push(Cmd::Text {
            x: LEFT,
            y: f.y + 10.5,
            face: Face::SerifMedium,
            size: 11.5,
            color: ACCENT,
            text: format!("{}", i + 1),
        });
        f.text(LEFT + 24.0, WIDTH - 24.0, &runs, 10.5, 15.0, 0.0);
        f.y += 6.0;
    }
    if !r.microwave.trim().is_empty() {
        f.text(
            LEFT,
            WIDTH,
            &[run(
                Face::Body,
                INK2,
                format!("Microwave {}", r.microwave.trim()),
            )],
            9.5,
            14.0,
            0.0,
        );
    }

    // Notes.
    let cooks: Vec<&str> = r
        .notes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if !cooks.is_empty() {
        f.heading("Cook's notes");
        for line in cooks {
            f.text(LEFT, WIDTH, &[run(Face::Body, INK, line)], 10.5, 15.0, 0.0);
            f.y += 3.0;
        }
    }
    if !page.notes.is_empty() {
        f.heading("Our notes");
        for n in page.notes {
            f.text(
                LEFT,
                WIDTH,
                &[
                    run(Face::Body, INK, n.text.trim()),
                    run(
                        Face::Body,
                        INK2,
                        format!("  ·  {}", n.day.strftime("%-d %B %Y")),
                    ),
                ],
                10.5,
                15.0,
                0.0,
            );
            f.y += 3.0;
        }
    }
    f.finish(&r.name, page.today)
}

fn shopping_pages(m: &Measure, title: &str, items: &[ShoppingItem], today: Date) -> Vec<Vec<Cmd>> {
    let mut f = Flow::new(m);
    f.text(
        LEFT,
        WIDTH,
        &[run(Face::Semi, ACCENT, title.to_uppercase())],
        8.5,
        14.0,
        0.0,
    );
    f.y += 4.0;
    f.text(
        LEFT,
        WIDTH,
        &[run(Face::Serif, INK, "Shopping list")],
        24.0,
        29.0,
        0.0,
    );
    f.y += 10.0;
    f.rule(LINE, 0.8);
    f.y += 10.0;
    let left: Vec<&ShoppingItem> = items.iter().filter(|i| !i.ticked).collect();
    if left.is_empty() {
        f.text(
            LEFT,
            WIDTH,
            &[run(Face::Body, INK2, "Nothing left to get.")],
            11.0,
            16.0,
            0.0,
        );
    }
    for i in left {
        let h = if i.recipe.is_empty() { 22.0 } else { 34.0 };
        f.need(h);
        f.push(Cmd::Square {
            x: LEFT,
            y: f.y + 3.0,
            size: 9.0,
        });
        f.text(
            LEFT + 18.0,
            WIDTH - 18.0,
            &[run(Face::Body, INK, &i.text)],
            11.0,
            16.0,
            0.0,
        );
        if !i.recipe.is_empty() {
            f.text(
                LEFT + 18.0,
                WIDTH - 18.0,
                &[run(Face::Body, INK2, &i.recipe)],
                8.5,
                12.0,
                0.0,
            );
        }
        f.y += 4.0;
        f.rule([0xef, 0xe2, 0xcc], 0.5);
        f.y += 4.0;
    }
    f.finish(title, today)
}

// ------------------------------------------------------------ the PDF

fn color(c: Rgb) -> krilla::paint::Paint {
    rgb::Color::new(c[0], c[1], c[2]).into()
}

fn render(pages: &[Vec<Cmd>], picture: Option<&[u8]>, title: &str) -> Result<Vec<u8>, String> {
    let mut doc = Document::new();
    doc.set_metadata(
        Metadata::new()
            .title(title.to_string())
            .creator("Cookbook".to_string()),
    );
    let mut fonts = HashMap::new();
    for f in Face::ALL {
        let font = Font::new(f.bytes().into(), 0).ok_or("A font couldn't be read.")?;
        fonts.insert(f, font);
    }
    let image = match picture {
        Some(p) if p.starts_with(&[0xFF, 0xD8]) => Image::from_jpeg(p.to_vec().into(), true).ok(),
        Some(p) => Image::from_png(p.to_vec().into(), true).ok(),
        None => None,
    };
    let page_size = PageSettings::from_wh(PAGE_W, PAGE_H).ok_or("Bad page size")?;
    for cmds in pages {
        let mut page = doc.start_page_with(page_size.clone());
        let mut s = page.surface();
        for c in cmds {
            match c {
                Cmd::Text {
                    x,
                    y,
                    face,
                    size,
                    color: c,
                    text,
                } => {
                    s.set_stroke(None);
                    s.set_fill(Some(Fill {
                        paint: color(*c),
                        opacity: NormalizedF32::ONE,
                        rule: Default::default(),
                    }));
                    s.draw_text(
                        Point::from_xy(*x, *y),
                        fonts[face].clone(),
                        *size,
                        text,
                        false,
                        TextDirection::Auto,
                    );
                }
                Cmd::Line {
                    x1,
                    y1,
                    x2,
                    width,
                    color: c,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(*x1, *y1);
                    pb.line_to(*x2, *y1);
                    if let Some(path) = pb.finish() {
                        s.set_fill(None);
                        s.set_stroke(Some(Stroke {
                            paint: color(*c),
                            width: *width,
                            ..Default::default()
                        }));
                        s.draw_path(&path);
                    }
                }
                Cmd::Square { x, y, size } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(*x, *y);
                    pb.line_to(x + size, *y);
                    pb.line_to(x + size, y + size);
                    pb.line_to(*x, y + size);
                    pb.close();
                    if let Some(path) = pb.finish() {
                        s.set_fill(None);
                        s.set_stroke(Some(Stroke {
                            paint: color(INK2),
                            width: 1.0,
                            ..Default::default()
                        }));
                        s.draw_path(&path);
                    }
                }
                Cmd::Picture { x, y, w, h } => {
                    if let (Some(img), Some(size)) = (&image, Size::from_wh(*w, *h)) {
                        s.push_transform(&Transform::from_translate(*x, *y));
                        s.draw_image(img.clone(), size);
                        s.pop();
                    }
                }
            }
        }
        s.finish();
        page.finish();
    }
    doc.finish()
        .map_err(|e| format!("The PDF couldn't be made: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(pages: &[Vec<Cmd>]) -> Vec<String> {
        pages
            .iter()
            .flatten()
            .filter_map(|c| match c {
                Cmd::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn fish(today: Date) -> Recipe {
        let mut r = Recipe::new(today);
        r.name = "Fish & chips".into();
        r.serves = Some(4);
        r.ingredients = crate::qty::rows("For the batter:\n200 g flour\nSalt");
        r.method = vec!["Mix.".into(), "Fry until golden.".into()];
        r.index_no = "31".into();
        r.kcal = Some(520);
        r.kj = Some(2176);
        r.microwave = "Not for the microwave".into();
        r.notes = "Use fresh oil.\nServe with lemon.".into();
        r
    }

    fn page_for<'a>(
        r: &'a Recipe,
        chapter: Option<&'a str>,
        serves: Option<u32>,
    ) -> RecipePage<'a> {
        RecipePage {
            recipe: r,
            chapter,
            serves,
            picture: None,
            notes: &[],
            today: Date::constant(2026, 12, 11),
        }
    }

    #[test]
    fn a_recipe_page_is_scaled_with_ingredients_above_the_method() {
        let r = fish(Date::constant(2026, 12, 11));
        let m = Measure::new();
        let pages = recipe_pages(&m, &page_for(&r, Some("Mains"), Some(2)));
        let t = texts(&pages);
        let at = |s: &str| {
            t.iter()
                .position(|x| x == s)
                .unwrap_or_else(|| panic!("{s} in {t:?}"))
        };
        assert_eq!(pages.len(), 1);
        at("MAINS · NO. 31");
        at("Fish & chips");
        at("100 g");
        at("flour");
        at("For the batter");
        assert!(at("Ingredients") < at("Method"));
        assert!(at("flour") < at("Fry until golden."));
        assert!(t
            .iter()
            .any(|x| x.contains("Serves 2") && x.contains("520 Cal · 2176 kJ a serve")));
        at("Microwave Not for the microwave");
        assert!(at("Cook's notes") < at("Use fresh oil."));
        at("Printed 11/12/2026");
        // Nothing runs past the right-hand margin.
        for c in pages.iter().flatten() {
            if let Cmd::Text {
                x,
                size,
                face,
                text,
                ..
            } = c
            {
                assert!(
                    x + m.width(*face, *size, text) <= LEFT + WIDTH + 0.5,
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn a_long_recipe_goes_onto_more_pages() {
        let mut r = fish(Date::constant(2026, 12, 11));
        r.method = (1..=60)
            .map(|i| format!("Step {i}: stir it gently and keep stirring until it thickens and coats the back of a spoon."))
            .collect();
        let m = Measure::new();
        let pages = recipe_pages(&m, &page_for(&r, None, None));
        assert!(pages.len() >= 2);
        let t = texts(&pages);
        assert!(t.contains(&format!("Printed 11/12/2026 · Page 1 of {}", pages.len())));
        for c in pages.iter().flatten() {
            if let Cmd::Text { y, .. } = c {
                assert!(*y <= PAGE_H - 20.0);
            }
        }
    }

    #[test]
    fn wrapping_keeps_words_whole() {
        let m = Measure::new();
        let lines = wrap(
            &m,
            &[run(
                Face::Body,
                INK,
                "the quick brown fox jumps over the lazy dog",
            )],
            11.0,
            80.0,
        );
        assert!(lines.len() > 1);
        let joined: Vec<String> = lines.iter().map(|l| l[0].text.clone()).collect();
        assert_eq!(
            joined.join(" "),
            "the quick brown fox jumps over the lazy dog"
        );
    }

    #[test]
    fn pdfs_are_made() {
        let today = Date::constant(2026, 12, 11);
        let r = fish(today);
        let pdf = recipe(&page_for(&r, None, None)).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let items = vec![
            ShoppingItem {
                id: 1,
                text: "Milk".into(),
                recipe: String::new(),
                ticked: false,
            },
            ShoppingItem {
                id: 2,
                text: "Bread".into(),
                recipe: String::new(),
                ticked: true,
            },
        ];
        let t = texts(&shopping_pages(
            &Measure::new(),
            "Our cookbook",
            &items,
            today,
        ));
        assert!(t.contains(&"Milk".to_string()));
        assert!(!t.contains(&"Bread".to_string()));
        assert!(shopping("Our cookbook", &items, today)
            .unwrap()
            .starts_with(b"%PDF"));
    }

    #[test]
    fn minutes_read_naturally() {
        assert_eq!(minutes(40), "40 min");
        assert_eq!(minutes(60), "1 hr");
        assert_eq!(minutes(135), "2 hr 15 min");
    }
}
