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

/// A page or pages to print, and anything to tell the person about them.
pub struct Pdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// How it was made to fit on one page, or why it couldn't be.
    pub note: Option<String>,
}

/// The smallest a recipe prints to fit on one page; and the smallest
/// it prints with its picture, before the picture is left off for room.
const SMALLEST: f32 = 0.8;
const SMALLEST_WITH_PICTURE: f32 = 0.9;

/// A recipe as a PDF, on one A4 page if it can be made to fit.
pub fn recipe(page: &RecipePage) -> Result<Pdf, String> {
    let m = Measure::new();
    let (pages, note) = fit(&m, page);
    let bytes = render(&pages, page.picture, &page.recipe.name)?;
    Ok(Pdf {
        bytes,
        pages: pages.len(),
        note,
    })
}

/// The recipe on one page, as large as will fit, leaving the picture off
/// if it must; failing that, at its full size over more pages, with the
/// reason.
fn fit(m: &Measure, page: &RecipePage) -> (Vec<Vec<Cmd>>, Option<String>) {
    let full = recipe_pages(m, page, 1.0, true);
    if full.0.len() == 1 {
        return (full.0, None);
    }
    let has_picture = page.picture.and_then(picture_size).is_some();
    let tries: &[(f32, bool)] = if has_picture {
        &[(SMALLEST_WITH_PICTURE, true), (SMALLEST, false)]
    } else {
        &[(SMALLEST, false)]
    };
    for &(lowest, picture) in tries {
        let small = recipe_pages(m, page, lowest, picture);
        if small.0.len() > 1 {
            continue;
        }
        // The largest size between that fits, to within a few percent.
        let (mut lo, mut hi, mut best) = (lowest, 1.0, small.0);
        while hi - lo > 0.01 {
            let mid = (lo + hi) / 2.0;
            let (pages, _) = recipe_pages(m, page, mid, picture);
            if pages.len() == 1 {
                lo = mid;
                best = pages;
            } else {
                hi = mid;
            }
        }
        let note = if picture || !has_picture {
            "The text is a little smaller, so it fits on one page."
        } else {
            "The text is a little smaller and the picture is left off, so it fits on one page."
        };
        return (best, Some(note.to_string()));
    }
    let (_, parts) = recipe_pages(m, page, SMALLEST, false);
    let note = too_long(page, &parts, full.0.len());
    (full.0, Some(note))
}

/// Why a recipe needs more than one page, from how much room each part took
/// at its smallest.
fn too_long(page: &RecipePage, parts: &Parts, pages: usize) -> String {
    let r = page.recipe;
    let steps = r.steps().len();
    let items = r
        .ingredient_list()
        .iter()
        .filter(|i| !matches!(i, Ingredient::Heading(_)))
        .count();
    let biggest = [
        (parts.method, format!("the method, with {steps} steps")),
        (parts.ingredients, format!("the {items} ingredients")),
        (parts.cooks, "the cook's notes".to_string()),
        (parts.ours, "our notes".to_string()),
    ]
    .into_iter()
    .max_by(|a, b| a.0.total_cmp(&b.0))
    .map(|(_, what)| what)
    .unwrap_or_default();
    let tried = if page.picture.and_then(picture_size).is_some() {
        "even with smaller text and no picture"
    } else {
        "even with smaller text"
    };
    format!(
        "This recipe is too long for one A4 page, {tried}, so it prints on {pages} pages. Most of the room goes to {biggest}."
    )
}

/// The shopping list as a PDF, ticked items left off.
pub fn shopping(title: &str, items: &[ShoppingItem], today: Date) -> Result<Pdf, String> {
    let m = Measure::new();
    let pages = shopping_pages(&m, title, items, today);
    Ok(Pdf {
        bytes: render(&pages, None, "Shopping list")?,
        pages: pages.len(),
        note: None,
    })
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
const PIC_W: f32 = 140.0;
const PIC_H: f32 = 105.0;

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

impl Cmd {
    /// Made `k` times the size, towards the top left of the page.
    fn shrink(&mut self, k: f32) {
        let x = |v: &mut f32| *v = LEFT + (*v - LEFT) * k;
        let y = |v: &mut f32| *v = TOP + (*v - TOP) * k;
        match self {
            Cmd::Text {
                x: tx, y: ty, size, ..
            } => {
                x(tx);
                y(ty);
                *size *= k;
            }
            Cmd::Line {
                x1, y1, x2, width, ..
            } => {
                x(x1);
                x(x2);
                y(y1);
                *width *= k;
            }
            Cmd::Square { x: sx, y: sy, size } => {
                x(sx);
                y(sy);
                *size *= k;
            }
            Cmd::Picture { x: px, y: py, w, h } => {
                x(px);
                y(py);
                *w *= k;
                *h *= k;
            }
        }
    }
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
    /// Laid out this much larger than it prints, and shrunk to the page
    /// at the end, so that a long recipe can be made smaller to fit.
    k: f32,
    /// The width of the text and where it stops, before shrinking.
    width: f32,
    bottom: f32,
}

impl<'m> Flow<'m> {
    fn new(m: &'m Measure) -> Flow<'m> {
        Flow::scaled(m, 1.0)
    }

    /// Everything printed at `k` times its size.
    fn scaled(m: &'m Measure, k: f32) -> Flow<'m> {
        Flow {
            m,
            pages: vec![Vec::new()],
            y: TOP,
            k,
            width: WIDTH / k,
            bottom: TOP + (BOTTOM - TOP) / k,
        }
    }

    /// How far down the whole run of pages, for measuring parts of it.
    fn at(&self) -> f32 {
        (self.pages.len() - 1) as f32 * (self.bottom - TOP) + self.y
    }

    fn push(&mut self, c: Cmd) {
        if let Some(p) = self.pages.last_mut() {
            p.push(c);
        }
    }

    /// Room for `h` more, or a new page.
    fn need(&mut self, h: f32) {
        if self.y + h > self.bottom && self.y > TOP + 1.0 {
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
            x2: LEFT + self.width,
            width,
            color,
        });
    }

    fn heading(&mut self, text: &str) {
        self.gap(11.0);
        self.text(
            LEFT,
            self.width,
            &[run(Face::Serif, INK, text)],
            12.5,
            17.0,
            30.0,
        );
        self.y += 2.0;
    }

    /// The name, date and page number at the foot of every page.
    fn finish(mut self, name: &str, today: Date) -> Vec<Vec<Cmd>> {
        if self.k != 1.0 {
            let k = self.k;
            for c in self.pages.iter_mut().flatten() {
                c.shrink(k);
            }
        }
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

/// How tall each part of a recipe came out, to say what takes the room.
#[derive(Default)]
struct Parts {
    ingredients: f32,
    method: f32,
    cooks: f32,
    ours: f32,
}

/// A recipe laid out at `k` times its size, with or without its picture.
fn recipe_pages(m: &Measure, page: &RecipePage, k: f32, picture: bool) -> (Vec<Vec<Cmd>>, Parts) {
    let r = page.recipe;
    let factor = match (r.serves, page.serves) {
        (Some(a), Some(b)) if a > 0 => b as f64 / a as f64,
        _ => 1.0,
    };
    let mut f = Flow::scaled(m, k);
    let w = f.width;
    let mut parts = Parts::default();

    // The heading, with the picture to its right.
    let pic = page
        .picture
        .filter(|_| picture)
        .and_then(picture_size)
        .map(|(pw, ph)| {
            let s = (PIC_W / pw).min(PIC_H / ph);
            (pw * s, ph * s)
        });
    let text_w = match pic {
        Some((pw, _)) => w - pw - 16.0,
        None => w,
    };
    let top = f.y;
    let mut kicker: Vec<String> = page.chapter.map(str::to_string).into_iter().collect();
    if !r.index_no.is_empty() {
        kicker.push(format!("No. {}", r.index_no));
    }
    if !kicker.is_empty() {
        let k = kicker.join(" · ").to_uppercase();
        f.text(LEFT, text_w, &[run(Face::Semi, ACCENT, k)], 7.5, 11.0, 0.0);
        f.y += 3.0;
    }
    f.text(
        LEFT,
        text_w,
        &[run(Face::Serif, INK, &r.name)],
        19.0,
        23.0,
        0.0,
    );
    f.y += 2.0;
    if !r.description.trim().is_empty() {
        f.text(
            LEFT,
            text_w,
            &[run(Face::Body, INK2, r.description.trim())],
            9.5,
            13.0,
            0.0,
        );
        f.y += 2.0;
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
            9.0,
            12.5,
            0.0,
        );
    }
    if !r.source.trim().is_empty() {
        f.text(
            LEFT,
            text_w,
            &[run(Face::Body, INK2, format!("From {}", r.source.trim()))],
            9.0,
            12.5,
            0.0,
        );
    }
    if let Some((pw, ph)) = pic {
        f.push(Cmd::Picture {
            x: LEFT + w - pw,
            y: top,
            w: pw,
            h: ph,
        });
        f.y = f.y.max(top + ph);
    }
    f.y += 8.0;
    f.rule(LINE, 0.8);
    f.y += 2.0;

    // Ingredients, as a table across the page, then the method underneath.
    let start = f.at();
    f.heading("Ingredients");
    if factor != 1.0 {
        if let (Some(a), Some(b)) = (r.serves, page.serves) {
            f.text(
                LEFT,
                w,
                &[run(
                    Face::Body,
                    ACCENT,
                    format!("Amounts for {b}; the recipe is written for {a}."),
                )],
                8.5,
                12.0,
                0.0,
            );
            f.y += 2.0;
        }
    }
    let list = r.ingredient_list();
    if list.is_empty() {
        f.text(
            LEFT,
            w,
            &[run(Face::Body, INK2, "No ingredients.")],
            9.5,
            13.0,
            0.0,
        );
    } else {
        ingredient_table(&mut f, &list, factor);
    }
    parts.ingredients = f.at() - start;

    let start = f.at();
    f.heading("Method");
    let steps = r.steps();
    if steps.is_empty() {
        f.text(
            LEFT,
            w,
            &[run(Face::Body, INK2, "No method.")],
            9.5,
            13.0,
            0.0,
        );
    }
    for (i, s) in steps.iter().enumerate() {
        let runs = [run(Face::Body, INK, s)];
        let n = f.lines(&runs, 9.5, w - 20.0);
        // A step of a few lines stays together.
        f.need((n as f32 * 13.0).min(104.0));
        f.push(Cmd::Text {
            x: LEFT,
            y: f.y + 9.5,
            face: Face::SerifMedium,
            size: 10.0,
            color: ACCENT,
            text: format!("{}", i + 1),
        });
        f.text(LEFT + 20.0, w - 20.0, &runs, 9.5, 13.0, 0.0);
        f.y += 3.5;
    }
    if !r.microwave.trim().is_empty() {
        f.gap(2.0);
        f.text(
            LEFT,
            w,
            &[run(
                Face::Body,
                INK2,
                format!("Microwave {}", r.microwave.trim()),
            )],
            8.5,
            12.0,
            0.0,
        );
    }
    parts.method = f.at() - start;

    // Notes.
    let cooks: Vec<&str> = r
        .notes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if !cooks.is_empty() {
        let start = f.at();
        f.heading("Cook's notes");
        for line in cooks {
            f.text(LEFT, w, &[run(Face::Body, INK, line)], 9.5, 13.0, 0.0);
            f.y += 2.0;
        }
        parts.cooks = f.at() - start;
    }
    if !page.notes.is_empty() {
        let start = f.at();
        f.heading("Our notes");
        for n in page.notes {
            f.text(
                LEFT,
                w,
                &[
                    run(Face::Body, INK, n.text.trim()),
                    run(
                        Face::Body,
                        INK2,
                        format!("  ·  {}", n.day.strftime("%-d %B %Y")),
                    ),
                ],
                9.5,
                13.0,
                0.0,
            );
            f.y += 2.0;
        }
        parts.ours = f.at() - start;
    }
    (f.finish(&r.name, page.today), parts)
}

/// Space between the two columns of ingredients.
const GUTTER: f32 = 22.0;

/// One row of the ingredients table: a group's heading, or an amount and
/// what it is, with the lines the name wraps to.
enum Row {
    Heading(Vec<Vec<Seg>>),
    Item(String, Vec<Vec<Seg>>),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Heading(lines) => 5.0 + lines.len() as f32 * 13.0,
            Row::Item(_, lines) => lines.len().max(1) as f32 * 12.5,
        }
    }
}

/// The ingredients in two columns, amounts lined up on the left of each,
/// filled down the first column and then the second, a group's heading kept
/// with its first ingredient. A list too tall for one page goes down the
/// page in one column instead.
fn ingredient_table(f: &mut Flow, list: &[Ingredient], factor: f64) {
    let col = (f.width - GUTTER) / 2.0;
    let parts: Vec<(String, String)> = list
        .iter()
        .map(|i| match i {
            Ingredient::Heading(h) => (String::new(), h.clone()),
            _ => i.parts(factor),
        })
        .collect();
    // The amount column fits the widest amount, up to a third of the column.
    let amount_w = parts
        .iter()
        .zip(list)
        .filter(|(_, i)| !matches!(i, Ingredient::Heading(_)))
        .map(|((lead, _), _)| f.m.width(Face::Semi, 9.5, lead))
        .fold(0.0_f32, f32::max)
        .min(col / 3.0);
    let name_x = if amount_w > 0.0 { amount_w + 6.0 } else { 0.0 };
    let rows: Vec<Row> = parts
        .into_iter()
        .zip(list)
        .map(|((lead, rest), i)| match i {
            Ingredient::Heading(_) => {
                Row::Heading(wrap(f.m, &[run(Face::SerifMedium, INK, rest)], 9.5, col))
            }
            _ => {
                // An amount too wide for its column starts the name's line.
                let (lead, runs) = if f.m.width(Face::Semi, 9.5, &lead) > amount_w + 0.5 {
                    (
                        String::new(),
                        vec![
                            run(Face::Semi, INK, lead),
                            run(Face::Body, INK, format!(" {rest}")),
                        ],
                    )
                } else {
                    (lead, vec![run(Face::Body, INK, rest)])
                };
                Row::Item(lead, wrap(f.m, &runs, 9.5, col - name_x))
            }
        })
        .collect();
    let heights: Vec<f32> = rows.iter().map(Row::height).collect();
    let total: f32 = heights.iter().sum();

    // Where the second column starts: as even as can be, but at the start
    // of a group when that's nearly as even, and never straight after a
    // group's heading.
    let mut split = rows.len();
    let mut best = f32::MAX;
    let mut group = None::<(usize, f32)>;
    let mut above = 0.0_f32;
    for i in 0..=rows.len() {
        let tallest = above.max(total - above);
        let after_heading = i > 0 && matches!(rows[i - 1], Row::Heading(_));
        if i > 0 && !after_heading && tallest < best {
            best = tallest;
            split = i;
        }
        if i > 0
            && i < rows.len()
            && matches!(rows[i], Row::Heading(_))
            && group.is_none_or(|(_, t)| tallest < t)
        {
            group = Some((i, tallest));
        }
        if i < rows.len() {
            above += heights[i];
        }
    }
    if let Some((i, tallest)) = group {
        if tallest <= best + 3.0 * 12.5 {
            split = i;
            best = tallest;
        }
    }
    let one_page = f.bottom - TOP;
    let (columns, height) = if best <= one_page - 20.0 {
        (vec![&rows[..split], &rows[split..]], best)
    } else {
        (vec![&rows[..]], total)
    };
    if columns.len() == 2 {
        f.need(height);
    }
    let top = f.y;
    let mut lowest = top;
    for (c, rows) in columns.iter().enumerate() {
        let x0 = LEFT + c as f32 * (col + GUTTER);
        if columns.len() == 2 {
            f.y = top;
        }
        for (i, row) in rows.iter().enumerate() {
            match row {
                Row::Heading(lines) => {
                    if i > 0 {
                        f.y += 5.0;
                    }
                    for line in lines {
                        f.need(13.0 + 12.5);
                        put(f, x0, line, 9.5);
                        f.y += 13.0;
                    }
                }
                Row::Item(lead, lines) => {
                    f.need(12.5);
                    if !lead.is_empty() {
                        let base = f.y + 9.5;
                        f.push(Cmd::Text {
                            x: x0,
                            y: base,
                            face: Face::Semi,
                            size: 9.5,
                            color: INK,
                            text: lead.clone(),
                        });
                    }
                    for line in lines {
                        f.need(12.5);
                        put(f, x0 + name_x, line, 9.5);
                        f.y += 12.5;
                    }
                }
            }
        }
        lowest = lowest.max(f.y);
    }
    f.y = lowest;
}

/// One line of wrapped text at `x`, on the flow's current line.
fn put(f: &mut Flow, x: f32, line: &[Seg], size: f32) {
    let base = f.y + size;
    for s in line {
        f.push(Cmd::Text {
            x: x + s.dx,
            y: base,
            face: s.face,
            size,
            color: s.color,
            text: s.text.clone(),
        });
    }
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
        let pages = recipe_pages(&m, &page_for(&r, Some("Mains"), Some(2)), 1.0, true).0;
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
        let pages = recipe_pages(&m, &page_for(&r, None, None), 1.0, true).0;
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
    fn ingredients_sit_in_two_columns() {
        let mut r = fish(Date::constant(2026, 12, 11));
        r.ingredients = crate::qty::rows(
            "200 g flour\n1 egg\n250 ml milk\n1 lemon\n2 tbsp oil\nSalt\n4 potatoes\n1 cup peas",
        );
        let m = Measure::new();
        let pages = recipe_pages(&m, &page_for(&r, None, None), 1.0, true).0;
        let x_of = |s: &str| {
            pages
                .iter()
                .flatten()
                .find_map(|c| match c {
                    Cmd::Text { x, text, .. } if text == s => Some(*x),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{s}"))
        };
        assert!(x_of("flour") < LEFT + WIDTH / 2.0);
        assert!(x_of("peas") > LEFT + WIDTH / 2.0);
        // The amounts line up, and the names after them.
        assert_eq!(x_of("200 g"), x_of("1"));
        assert_eq!(x_of("flour"), x_of("egg"));
    }

    #[test]
    fn a_longer_recipe_is_made_smaller_to_fit_one_page() {
        let mut r = fish(Date::constant(2026, 12, 11));
        r.method = (1..=40)
            .map(|i| format!("Step {i}: stir it gently and keep stirring until it thickens and coats the back of a spoon."))
            .collect();
        let m = Measure::new();
        assert!(
            recipe_pages(&m, &page_for(&r, None, None), 1.0, true)
                .0
                .len()
                > 1
        );
        let (pages, note) = fit(&m, &page_for(&r, None, None));
        assert_eq!(pages.len(), 1);
        assert!(note.unwrap().contains("a little smaller"));
        for c in pages.iter().flatten() {
            if let Cmd::Text { y, .. } = c {
                assert!(*y <= PAGE_H - 20.0);
            }
        }
    }

    #[test]
    fn a_recipe_too_long_for_one_page_says_why() {
        let mut r = fish(Date::constant(2026, 12, 11));
        r.method = (1..=70)
            .map(|i| format!("Step {i}: stir it gently and keep stirring until it thickens and coats the back of a spoon."))
            .collect();
        let m = Measure::new();
        let (pages, note) = fit(&m, &page_for(&r, None, None));
        assert!(pages.len() > 1);
        let note = note.unwrap();
        assert!(
            note.contains(&format!("prints on {} pages", pages.len())),
            "{note}"
        );
        assert!(note.contains("the method, with 70 steps"), "{note}");
        // Printed at full size, since it needs more pages anyway.
        assert!(texts(&pages).iter().any(|t| t == "Method"));
    }

    #[test]
    fn a_short_recipe_needs_no_note() {
        let r = fish(Date::constant(2026, 12, 11));
        let m = Measure::new();
        let (pages, note) = fit(&m, &page_for(&r, None, None));
        assert_eq!(pages.len(), 1);
        assert!(note.is_none());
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
        assert!(pdf.bytes.starts_with(b"%PDF"));
        assert_eq!(pdf.pages, 1);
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
            .bytes
            .starts_with(b"%PDF"));
    }

    #[test]
    fn minutes_read_naturally() {
        assert_eq!(minutes(40), "40 min");
        assert_eq!(minutes(60), "1 hr");
        assert_eq!(minutes(135), "2 hr 15 min");
    }
}
