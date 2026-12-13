//! Printing: a recipe, or the shopping list, as a page that opens in the
//! web browser and asks to print straight away. Browsers print well on
//! every system, so Cookbook doesn't need its own printing.

use jiff::civil::Date;

use crate::model::{Note, Recipe, ShoppingItem};
use crate::qty::Ingredient;

const HEADING_FONT: &[u8] = include_bytes!("../../../assets/fonts/Fraunces-SemiBold.ttf");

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

pub fn recipe(page: &RecipePage) -> String {
    let r = page.recipe;
    let factor = match (r.serves, page.serves) {
        (Some(a), Some(b)) if a > 0 => b as f64 / a as f64,
        _ => 1.0,
    };
    let mut body = String::new();
    body.push_str("<header><div class=\"words\">");
    let mut kicker: Vec<String> = page.chapter.map(esc).into_iter().collect();
    if !r.index_no.is_empty() {
        kicker.push(format!("No. {}", esc(&r.index_no)));
    }
    if !kicker.is_empty() {
        body.push_str(&format!(
            "<div class=\"kicker\">{}</div>",
            kicker.join(" · ")
        ));
    }
    body.push_str(&format!("<h1>{}</h1>", esc(&r.name)));
    if !r.description.is_empty() {
        body.push_str(&format!("<p class=\"intro\">{}</p>", esc(&r.description)));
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
        facts.push(esc(&e));
    }
    if !facts.is_empty() {
        body.push_str(&format!(
            "<div class=\"facts\">{}</div>",
            facts
                .iter()
                .map(|f| format!("<span>{f}</span>"))
                .collect::<String>()
        ));
    }
    if !r.source.is_empty() {
        body.push_str(&format!(
            "<div class=\"source\">From {}</div>",
            esc(&r.source)
        ));
    }
    body.push_str("</div>");
    if let Some(p) = page.picture {
        body.push_str(&format!(
            "<img src=\"data:image/jpeg;base64,{}\" alt=\"\">",
            base64(p)
        ));
    }
    body.push_str("</header><main><section class=\"ingredients\"><h2>Ingredients</h2>");
    for ing in r.ingredient_list() {
        match &ing {
            Ingredient::Heading(h) => body.push_str(&format!("<h3>{}</h3>", esc(h))),
            _ => {
                let (lead, rest) = ing.parts(factor);
                if lead.is_empty() {
                    body.push_str(&format!("<div>{}</div>", esc(&rest)));
                } else {
                    body.push_str(&format!("<div><b>{}</b> {}</div>", esc(&lead), esc(&rest)));
                }
            }
        }
    }
    body.push_str("</section><section class=\"method\"><h2>Method</h2><ol>");
    for s in r.steps() {
        body.push_str(&format!("<li>{}</li>", esc(&s)));
    }
    body.push_str("</ol>");
    if !r.microwave.is_empty() {
        body.push_str(&format!(
            "<p class=\"microwave\">Microwave {}</p>",
            esc(&r.microwave)
        ));
    }
    body.push_str("</section></main>");
    if !r.notes.trim().is_empty() {
        body.push_str("<aside><h2>Cook's notes</h2>");
        for line in r.notes.lines().filter(|l| !l.trim().is_empty()) {
            body.push_str(&format!("<p>{}</p>", esc(line.trim())));
        }
        body.push_str("</aside>");
    }
    if !page.notes.is_empty() {
        body.push_str("<aside><h2>Our notes</h2>");
        for n in page.notes {
            body.push_str(&format!(
                "<p>{} <span>· {}</span></p>",
                esc(&n.text),
                n.day.strftime("%-d %B %Y")
            ));
        }
        body.push_str("</aside>");
    }
    body.push_str(&format!(
        "<footer><span>{}</span><span>Printed {}</span></footer>",
        esc(&r.name),
        page.today.strftime("%-d/%m/%Y")
    ));
    document(&r.name, &body)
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

/// The shopping list, ticked items left off.
pub fn shopping(title: &str, items: &[ShoppingItem], today: Date) -> String {
    let mut body = String::new();
    body.push_str(&format!(
        "<header><div class=\"words\"><div class=\"kicker\">{}</div><h1>Shopping list</h1></div></header><ul class=\"shopping\">",
        esc(title)
    ));
    for i in items.iter().filter(|i| !i.ticked) {
        body.push_str(&format!("<li><span class=\"box\"></span>{}", esc(&i.text)));
        if !i.recipe.is_empty() {
            body.push_str(&format!(" <small>{}</small>", esc(&i.recipe)));
        }
        body.push_str("</li>");
    }
    body.push_str(&format!(
        "</ul><footer><span>{}</span><span>Printed {}</span></footer>",
        esc(title),
        today.strftime("%-d/%m/%Y")
    ));
    document("Shopping list", &body)
}

fn document(title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="en-AU"><head><meta charset="utf-8"><title>{title}</title>
<style>
@font-face {{ font-family: "Fraunces"; font-weight: 600; src: url(data:font/ttf;base64,{font}) format("truetype"); }}
@page {{ size: A4; margin: 16mm 16mm 14mm; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0 auto; max-width: 178mm; font: 11pt/1.45 "Segoe UI", "Inter", "Helvetica Neue", Arial, sans-serif; color: #2b2118; }}
h1, h2, h3 {{ font-family: "Fraunces", Georgia, serif; font-weight: 600; margin: 0; }}
h1 {{ font-size: 28pt; line-height: 1.05; }}
h2 {{ font-size: 15pt; margin-bottom: 8px; }}
h3 {{ font-size: 11pt; margin: 10px 0 4px; }}
header {{ display: flex; gap: 20px; align-items: flex-start; padding: 10mm 0 6mm; border-bottom: 1px solid #d9ccb6; margin-bottom: 7mm; }}
header .words {{ flex: 1; display: flex; flex-direction: column; gap: 6px; }}
header img {{ width: 62mm; max-height: 48mm; object-fit: cover; border-radius: 4px; }}
.kicker {{ font-size: 9pt; letter-spacing: 1.5px; text-transform: uppercase; color: #9c4223; font-weight: 600; }}
.intro {{ margin: 0; color: #4a3f35; }}
.facts {{ display: flex; gap: 18px; color: #6b5d4f; font-size: 10pt; }}
.source {{ color: #6b5d4f; font-size: 10pt; }}
.microwave {{ color: #6b5d4f; font-size: 10pt; margin-top: 10pt; }}
main {{ display: flex; gap: 10mm; }}
.ingredients {{ width: 62mm; flex-shrink: 0; }}
.ingredients div {{ padding: 2px 0; }}
.method {{ flex: 1; }}
.method ol {{ margin: 0; padding-left: 20px; }}
.method li {{ margin-bottom: 8px; break-inside: avoid; }}
aside {{ margin-top: 8mm; padding: 4mm 5mm; border: 1px solid #d9ccb6; border-radius: 4px; break-inside: avoid; }}
aside p {{ margin: 4px 0; }}
aside span {{ color: #6b5d4f; font-size: 9pt; }}
footer {{ margin-top: 10mm; padding-top: 3mm; border-top: 1px solid #d9ccb6; display: flex; justify-content: space-between; font-size: 8.5pt; color: #6b5d4f; }}
ul.shopping {{ list-style: none; padding: 0; margin: 0; columns: 2; column-gap: 12mm; }}
ul.shopping li {{ padding: 5px 0; border-bottom: 1px solid #efe2cc; break-inside: avoid; display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }}
ul.shopping small {{ color: #6b5d4f; font-size: 8.5pt; width: 100%; padding-left: 22px; }}
.box {{ width: 12px; height: 12px; border: 1.5px solid #6b5d4f; border-radius: 2px; flex-shrink: 0; }}
</style></head>
<body>{body}
<script>window.addEventListener("load", function () {{ setTimeout(function () {{ window.print(); }}, 300); }});</script>
</body></html>"#,
        title = esc(title),
        font = base64(HEADING_FONT),
        body = body
    )
}

pub fn minutes(m: u32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} hr"),
        (h, m) => format!("{h} hr {m} min"),
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn a_recipe_page_is_scaled_and_escaped() {
        let today = Date::constant(2026, 12, 11);
        let mut r = Recipe::new(today);
        r.name = "Fish & chips".into();
        r.serves = Some(4);
        r.ingredients = crate::qty::rows("For the batter:\n200 g flour\nSalt");
        r.method = vec!["Mix.".into(), "Fry <hot>.".into()];
        r.index_no = "31".into();
        r.kcal = Some(520);
        r.kj = Some(2176);
        r.microwave = "Not for the microwave".into();
        r.notes = "Use fresh oil.\nServe with lemon.".into();
        let html = recipe(&RecipePage {
            recipe: &r,
            chapter: Some("Mains"),
            serves: Some(2),
            picture: None,
            notes: &[],
            today,
        });
        assert!(html.contains("<h1>Fish &amp; chips</h1>"));
        assert!(html.contains("<b>100 g</b> flour"));
        assert!(html.contains("<h3>For the batter</h3>"));
        assert!(html.contains("<li>Fry &lt;hot&gt;.</li>"));
        assert!(html.contains("Serves 2"));
        assert!(html.contains("Printed 11/12/2026"));
        assert!(html.contains("Mains · No. 31"));
        assert!(html.contains("520 Cal · 2176 kJ a serve"));
        assert!(html.contains("Microwave Not for the microwave"));
        assert!(html.contains("<h2>Cook's notes</h2><p>Use fresh oil.</p><p>Serve with lemon.</p>"));
    }

    #[test]
    fn the_shopping_list_leaves_off_ticked_items() {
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
        let html = shopping("Our cookbook", &items, Date::constant(2026, 12, 11));
        assert!(html.contains("Milk"));
        assert!(!html.contains("Bread"));
    }

    #[test]
    fn minutes_read_naturally() {
        assert_eq!(minutes(40), "40 min");
        assert_eq!(minutes(60), "1 hr");
        assert_eq!(minutes(135), "2 hr 15 min");
    }
}
