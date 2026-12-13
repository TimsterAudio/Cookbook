//! Phil's Imports: recipes from the family's Word recipe template.
//!
//! The template has the recipe's number and name in the page header
//! ("[12] LEMON SLICE"), the day it was first written in the footer
//! ("Inception Monday, May 06, 2019"), then a table with a label down the
//! left (SERVES, PREP & COOKING TIME, MICROWAVE, a group for each kind of
//! ingredient, COOKS NOTE) and what goes with it on the right, and the
//! method under the table, a ticked paragraph a step. A recipe written out
//! again for a different number of people follows on the next page; it's
//! left out, since Cookbook scales the first.

use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::model::{Chapter, Id, IngredientRow, Recipe};
use crate::word::{self, Block, WordDoc};

/// A recipe read from a file, ready to check and add.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub recipe: Recipe,
    /// Things worth a look, such as no name in the header.
    pub warnings: Vec<String>,
}

/// Read one Word file.
pub fn read_file(path: &Path, today: Date) -> Result<Draft, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("It can't be read: {e}."))?;
    let doc = word::read(&bytes)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    from_word(&doc, &stem, today)
}

/// The Word files in what was chosen: files as they are, folders searched
/// all the way down. Word's own "~$" lock files are left out.
pub fn find_files(chosen: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(p: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if p.is_dir() {
            if depth > 20 {
                return;
            }
            let Ok(rd) = std::fs::read_dir(p) else { return };
            let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
            entries.sort();
            for e in entries {
                walk(&e, out, depth + 1);
            }
        } else if is_word(p) {
            out.push(p.to_path_buf());
        }
    }
    let mut out = Vec::new();
    for p in chosen {
        walk(p, &mut out, 0);
    }
    out.dedup();
    out
}

fn is_word(p: &Path) -> bool {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    !name.starts_with("~$") && (name.ends_with(".doc") || name.ends_with(".docx"))
}

/// The recipe in a Word document laid out as the template.
pub fn from_word(doc: &WordDoc, file_stem: &str, today: Date) -> Result<Draft, String> {
    let mut r = Recipe::new(today);
    r.serves = None;
    let mut warnings = Vec::new();

    // Number and name, from the header.
    let header = doc.headers.join("\n");
    let (no, name) = header_name(&header);
    r.index_no = no.unwrap_or_else(|| file_stem.chars().take_while(char::is_ascii_digit).collect());
    r.name = match name {
        Some(n) => n,
        None => {
            warnings.push("No name in the page header, so the file name is used.".into());
            file_stem.trim().to_string()
        }
    };
    if let Some(d) = doc.footers.iter().find_map(|f| find_date(f)) {
        if d <= today {
            r.added = d;
        }
    }

    // The first table, and the paragraphs after it up to the next page.
    let first = doc.body.iter().position(|b| matches!(b, Block::Table(_)));
    let mut notes: Vec<String> = Vec::new();
    let mut steps: Vec<String> = Vec::new();
    let mut bulleted_steps = false;
    if let Some(t) = first {
        if let Block::Table(cells) = &doc.body[t] {
            read_table(cells, &mut r, &mut notes, &mut steps);
        }
        for b in &doc.body[t + 1..] {
            match b {
                Block::Para(p) => {
                    for line in p.lines() {
                        let line = line.trim();
                        if line.is_empty() {
                            continue;
                        }
                        match strip_tick(line) {
                            Some(s) => {
                                bulleted_steps = true;
                                steps.push(s.to_string());
                            }
                            None => match steps.last_mut() {
                                // A step carried onto a new line.
                                Some(last) if bulleted_steps => {
                                    last.push(' ');
                                    last.push_str(line);
                                }
                                _ => steps.push(line.to_string()),
                            },
                        }
                    }
                }
                Block::Table(_) | Block::Break => break,
            }
        }
        if doc.body[t + 1..]
            .iter()
            .any(|b| matches!(b, Block::Table(_)))
        {
            warnings.push(
                "The recipe is written out again further on, probably for a different number of people; only the first is imported."
                    .into(),
            );
        }
    }
    r.method = steps;
    r.notes = notes.join("\n");
    if r.ingredients.iter().all(|i| i.heading) {
        r.ingredients.clear();
    }

    if r.ingredients.is_empty() && r.method.is_empty() {
        return Err(
            "There's no recipe in it: no ingredients and no method. It may be the blank template."
                .into(),
        );
    }
    if r.ingredients.is_empty() {
        warnings.push("No ingredients were found.".into());
    }
    if r.method.is_empty() {
        warnings.push("No method was found.".into());
    }
    if r.name.is_empty() {
        r.name = "Untitled recipe".into();
    }
    Ok(Draft {
        recipe: r,
        warnings,
    })
}

/// "[12]" and the name from the header's lines, leaving out "Page 1 of 2"
/// and the template's "[NUMBER]" and "TITLE".
fn header_name(header: &str) -> (Option<String>, Option<String>) {
    let mut no = None;
    let mut name = Vec::new();
    for line in header.lines() {
        let mut line = line.trim().to_string();
        if let (Some(a), Some(b)) = (line.find('['), line.find(']')) {
            if a < b {
                let inside = line[a + 1..b].trim();
                if !inside.is_empty() && inside.chars().all(|c| c.is_ascii_alphanumeric()) {
                    if inside.chars().any(|c| c.is_ascii_digit()) && no.is_none() {
                        no = Some(inside.to_string());
                    }
                    line = format!("{} {}", &line[..a], &line[b + 1..]);
                }
            }
        }
        let lower = line.to_lowercase();
        if let Some(i) = lower.find("page ") {
            let rest = &lower[i + 5..];
            if rest
                .split_whitespace()
                .next()
                .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()))
            {
                line.truncate(i);
            }
        }
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() && line != "TITLE" {
            name.push(line);
        }
    }
    let name = name.join(" ");
    (no, (!name.is_empty()).then(|| title_case(&name)))
}

/// Capitals tidied, if it's written all in capitals: "LEMON AND LIME
/// SLICE" becomes "Lemon and Lime Slice". Anything else is left alone.
pub fn title_case(s: &str) -> String {
    let s = s.trim();
    if s.chars().any(char::is_lowercase) {
        return s.to_string();
    }
    const SMALL: [&str; 17] = [
        "a", "an", "and", "as", "at", "but", "by", "for", "from", "in", "into", "of", "on", "or",
        "the", "to", "with",
    ];
    s.split_whitespace()
        .enumerate()
        .map(|(i, w)| {
            let lower = w.to_lowercase();
            if i > 0 && SMALL.contains(&lower.as_str()) {
                return lower;
            }
            let mut c = lower.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => lower,
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The text of a ticked line without its tick: the template marks each
/// ingredient and step with a box, which comes through as "O" or a symbol.
fn strip_tick(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let mut chars = line.char_indices();
    let (_, first) = chars.next()?;
    let ticks = matches!(first, 'O' | 'o' | '•' | '·' | '□' | '☐' | 'q' | 'Ø');
    let ticks = ticks || ('\u{F000}'..='\u{F0FF}').contains(&first);
    if !ticks {
        return None;
    }
    let rest = &line[first.len_utf8()..];
    if first as u32 >= 0xF000 || first == '•' || first == '·' || first == '□' || first == '☐'
    {
        return Some(rest.trim());
    }
    // A letter as a tick has to have space after it.
    rest.starts_with([' ', '\t']).then(|| rest.trim())
}

/// Is this paragraph one of the labels down the left of the table?
fn is_label(p: &str) -> bool {
    let p = p.trim();
    strip_tick(p).is_none()
        && p.chars().count() <= 60
        && p.chars().any(char::is_alphabetic)
        && !p.chars().any(char::is_lowercase)
}

fn read_table(
    cells: &[Vec<String>],
    r: &mut Recipe,
    notes: &mut Vec<String>,
    steps: &mut Vec<String>,
) {
    // Label, then the paragraphs that go with it.
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for p in cells.iter().flatten().flat_map(|c| c.lines()) {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        if is_label(p) {
            sections.push((p.to_string(), Vec::new()));
        } else if let Some((_, v)) = sections.last_mut() {
            v.push(p.to_string());
        } else {
            notes.push(p.to_string());
        }
    }
    for (label, values) in sections {
        let up = label.to_uppercase();
        let text = || values.join("\n");
        if up.contains("SUGGEST") || up.contains("SERVICE") {
            if !values.is_empty() {
                notes.push(format!("Suggested service: {}", values.join(" ")));
            }
        } else if up.starts_with("SERVE") || up.starts_with("SERVING") || up.starts_with("MAKES") {
            for v in &values {
                let lower = v.to_lowercase();
                if lower.contains("cal") || lower.contains("kj") {
                    r.kcal = number_before(&lower, "cal");
                    r.kj = number_before(&lower, "kj");
                } else if r.serves.is_none() {
                    r.serves = first_number(v).filter(|n| *n > 0);
                }
            }
        } else if up.contains("TIME") {
            let t = text();
            r.prep_min = bracket_after(&t, "prep").filter(|m| *m > 0);
            r.cook_min = bracket_after(&t, "cook").filter(|m| *m > 0);
            if let Some(m) = bracket_after(&t, "serve").filter(|m| *m > 0) {
                notes.push(format!("Time to serve: {m} min."));
            }
        } else if up.starts_with("MICROWAVE") {
            let watts = label
                .find('(')
                .and_then(|a| label[a + 1..].find(')').map(|b| &label[a + 1..a + 1 + b]))
                .map(|w| w.trim().to_lowercase())
                .filter(|w| !w.is_empty());
            let line = values.join(" ");
            r.microwave = match (watts, line.is_empty()) {
                (Some(w), false) => format!("{w}: {line}"),
                (Some(w), true) => w,
                (None, _) => line,
            };
        } else if up.contains("NOTE") {
            notes.extend(
                values
                    .iter()
                    .map(|v| strip_tick(v).unwrap_or(v).to_string()),
            );
        } else if up.contains("INTEGRATED") {
            if !values.is_empty() {
                notes.push(format!("Goes with: {}", values.join("; ")));
            }
        } else if up == "METHOD" || up == "DIRECTIONS" || up == "INSTRUCTIONS" {
            steps.extend(
                values
                    .iter()
                    .map(|v| strip_tick(v).unwrap_or(v).to_string()),
            );
        } else {
            let items: Vec<IngredientRow> = values
                .iter()
                .filter_map(|v| IngredientRow::from_line(strip_tick(v).unwrap_or(v)))
                .map(|mut row| {
                    // "2 Tsp Each Ground Cinnamon" reads as a heading if it
                    // ends with ":"; in this table every line is an item.
                    if row.heading {
                        row = IngredientRow::item("", "", &format!("{}:", row.name));
                    }
                    row
                })
                .collect();
            if !items.is_empty() {
                r.ingredients
                    .push(IngredientRow::heading(&title_case(&label)));
                r.ingredients.extend(items);
            }
        }
    }
}

/// The first whole number in some text: "8-12" is 8.
fn first_number(s: &str) -> Option<u32> {
    let digits: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The number just before a word: in "410 cal / 1716 kj", 410 before "cal".
fn number_before(s: &str, word: &str) -> Option<u32> {
    let at = s.find(word)?;
    let digits: String = s[..at]
        .trim_end()
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok().filter(|n| *n > 0)
}

/// Minutes in the brackets after a word: "Prep [20]" is 20, "[1 Hour 10
/// Min]" 70.
fn bracket_after(s: &str, word: &str) -> Option<u32> {
    let lower = s.to_lowercase();
    let at = lower.find(word)?;
    let rest = &lower[at..];
    let a = rest.find('[')?;
    let b = rest[a..].find(']')?;
    minutes(&rest[a + 1..a + b])
}

fn minutes(s: &str) -> Option<u32> {
    let mut total = 0;
    let mut any = false;
    let mut num: Option<u32> = None;
    for w in s
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let (digits, letters): (String, String) = w.chars().partition(char::is_ascii_digit);
        if !digits.is_empty() {
            if let Some(n) = num.take() {
                total += n;
            }
            num = digits.parse().ok();
            any = true;
        }
        if !letters.is_empty() {
            if let Some(n) = num.take() {
                total += if letters.starts_with('h') { n * 60 } else { n };
            }
        }
    }
    if let Some(n) = num {
        total += n;
    }
    any.then_some(total)
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// A date written out, "Tuesday, April 09, 2024" or "9 April 2024", or
/// as 9/04/2024 (day first).
pub fn find_date(s: &str) -> Option<Date> {
    let words: Vec<String> = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let month = |w: &str| {
        (w.len() >= 3)
            .then(|| MONTHS.iter().position(|m| w.starts_with(m)))
            .flatten()
            .filter(|_| w.chars().all(char::is_alphabetic))
    };
    let num = |w: &String| w.parse::<i32>().ok();
    for (i, w) in words.iter().enumerate() {
        let Some(m) = month(w) else { continue };
        let before = i.checked_sub(1).and_then(|j| words.get(j)).and_then(num);
        let after = words.get(i + 1).and_then(num);
        let year = |j: usize| words.get(j).and_then(num).filter(|y| *y >= 1900);
        let found = match (before, after) {
            (_, Some(d)) if d <= 31 => year(i + 2).map(|y| (y, d)),
            (Some(d), _) if d <= 31 => year(i + 1).map(|y| (y, d)),
            _ => None,
        };
        if let Some((y, d)) = found {
            if let Ok(date) = Date::new(y as i16, m as i8 + 1, d as i8) {
                return Some(date);
            }
        }
    }
    // 9/04/2024
    for w in s.split_whitespace() {
        let parts: Vec<i32> = w
            .trim_matches(|c: char| !c.is_ascii_digit())
            .split(['/', '.', '-'])
            .filter_map(|p| p.parse().ok())
            .collect();
        if let [d, m, y] = parts[..] {
            if y >= 1900 {
                if let Ok(date) = Date::new(y as i16, m as i8, d as i8) {
                    return Some(date);
                }
            }
        }
    }
    None
}

// ------------------------------------------------------------ chapters

/// Words that put a recipe in one of the starting chapters.
const CHAPTER_WORDS: [(&str, &[&str]); 8] = [
    (
        "Drinks",
        &[
            "drink",
            "smoothie",
            "cocktail",
            "mocktail",
            "punch",
            "lemonade",
            "cordial",
            "milkshake",
            "eggnog",
            "sangria",
            "spritz",
            "tea",
            "coffee",
            "juice",
            "drinks",
        ],
    ),
    (
        "Preserves and sauces",
        &[
            "jam",
            "chutney",
            "relish",
            "pickle",
            "sauce",
            "dressing",
            "marmalade",
            "pesto",
            "gravy",
            "preserve",
            "conserve",
            "salsa",
            "mayonnaise",
            "aioli",
            "dip",
            "marinade",
            "curd",
            "vinaigrette",
            "ketchup",
            "sauces",
            "preserves",
            "condiment",
        ],
    ),
    (
        "Soups",
        &[
            "soup",
            "chowder",
            "broth",
            "bisque",
            "consomme",
            "gazpacho",
            "minestrone",
            "laksa",
            "pho",
        ],
    ),
    (
        "Breakfast",
        &[
            "breakfast",
            "brunch",
            "pancake",
            "pikelet",
            "crepe",
            "waffle",
            "porridge",
            "granola",
            "muesli",
            "omelette",
            "omelet",
            "frittata",
        ],
    ),
    (
        "Desserts",
        &[
            "dessert",
            "pudding",
            "mousse",
            "cheesecake",
            "trifle",
            "pavlova",
            "crumble",
            "custard",
            "sorbet",
            "gelato",
            "tiramisu",
            "parfait",
            "souffle",
            "brulee",
            "cotta",
            "jelly",
            "cobbler",
            "sundae",
            "meringue",
            "flan",
            "strudel",
            "roulade",
            "sweet",
        ],
    ),
    (
        "Baking",
        &[
            "cake",
            "bread",
            "loaf",
            "biscuit",
            "cookie",
            "scone",
            "muffin",
            "slice",
            "brownie",
            "blondie",
            "cupcake",
            "friand",
            "damper",
            "focaccia",
            "bun",
            "pastry",
            "shortbread",
            "tart",
            "macaron",
            "lamington",
            "doughnut",
            "donut",
            "croissant",
            "baking",
            "cakes",
        ],
    ),
    (
        "Sides and salads",
        &[
            "salad",
            "slaw",
            "coleslaw",
            "side",
            "mash",
            "chip",
            "wedge",
            "gratin",
            "vegetable",
            "veg",
            "potato",
            "potatoes",
            "salads",
            "sides",
        ],
    ),
    (
        "Mains",
        &[
            "main",
            "dinner",
            "chicken",
            "beef",
            "lamb",
            "pork",
            "veal",
            "fish",
            "salmon",
            "tuna",
            "prawn",
            "shrimp",
            "seafood",
            "mussel",
            "calamari",
            "steak",
            "sausage",
            "mince",
            "meatball",
            "burger",
            "curry",
            "casserole",
            "stew",
            "roast",
            "pie",
            "lasagne",
            "lasagna",
            "pasta",
            "spaghetti",
            "risotto",
            "noodle",
            "schnitzel",
            "kebab",
            "skewer",
            "tagine",
            "ragu",
            "bolognese",
            "pizza",
            "quiche",
            "rissole",
            "meatloaf",
            "duck",
            "turkey",
            "ham",
            "chop",
            "cutlet",
            "rib",
            "poultry",
            "meat",
            "enchilada",
            "taco",
            "burrito",
            "fajita",
            "stir",
            "mains",
            "meals",
            "meal",
        ],
    ),
];

/// "Cakes" and "cake", "Potatoes" and "potato", alike.
fn stem(w: &str) -> String {
    let w = w.to_lowercase();
    for end in ["ies", "oes", "es", "s"] {
        if w.len() > end.len() + 2 {
            if let Some(s) = w.strip_suffix(end) {
                return match end {
                    "ies" => format!("{s}y"),
                    "oes" => format!("{s}o"),
                    "es" if !s.ends_with(['s', 'x', 'h']) => format!("{s}e"),
                    _ => s.to_string(),
                };
            }
        }
    }
    w
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(stem)
        .collect()
}

/// Which of the cookbook's chapters a word points to, if any: a chapter
/// with that name, or one of the starting chapters it's a word for.
fn chapter_for_word(w: &str, chapters: &[Chapter]) -> Option<Id> {
    if let Some(c) = chapters.iter().find(|c| words(&c.name) == [w.to_string()]) {
        return Some(c.id);
    }
    for (chapter, list) in CHAPTER_WORDS {
        if list.iter().any(|k| stem(k) == w) {
            if let Some(c) = chapters
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(chapter))
            {
                return Some(c.id);
            }
        }
    }
    None
}

/// The chapter a recipe most likely belongs in, from its folder and its
/// name, among the cookbook's chapters; none if nothing points to one.
///
/// The folder comes first: one named like a chapter ("Baking"), or with a
/// word that points to one ("Cakes"). Otherwise the name is read from the
/// end of its main part ("Orange Cake with Almond Crumb" is a cake,
/// "Chicken with Mushroom Sauce" chicken).
pub fn guess_chapter(name: &str, folder: Option<&str>, chapters: &[Chapter]) -> Option<Id> {
    if let Some(f) = folder {
        let fw = words(f);
        if let Some(c) = chapters.iter().find(|c| words(&c.name) == fw) {
            return Some(c.id);
        }
        if let Some(id) = fw.iter().rev().find_map(|w| chapter_for_word(w, chapters)) {
            return Some(id);
        }
    }
    let lower = format!(" {} ", name.to_lowercase());
    let cut = [" with ", " in ", " on ", " served ", " topped "]
        .iter()
        .filter_map(|w| lower.find(w))
        .filter(|i| *i > 0)
        .min()
        .unwrap_or(lower.len());
    for part in [&lower[..cut], lower.as_str()] {
        for w in words(part).iter().rev() {
            if let Some(id) = chapter_for_word(w, chapters) {
                return Some(id);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> Date {
        Date::constant(2026, 12, 13)
    }

    /// A made-up recipe laid out as the template.
    fn sample() -> WordDoc {
        let cell = |s: &str| s.lines().map(str::to_string).collect::<Vec<_>>();
        WordDoc {
            headers: vec!["[12]\nLEMON AND LIME SLICE\nPage 1 of 2".into()],
            footers: vec!["Inception Monday, May 06, 2019\nXYZ".into()],
            body: vec![
                Block::Table(vec![
                    cell("SERVES"),
                    cell("6-8"),
                    cell("410 Cal / 1716 Kj Per Serve (6)"),
                    cell("PREP & COOKING TIME"),
                    cell("Time Total [1 Hour] Prep [15] Cook [35] Serve [5] Min."),
                    cell("MICROWAVE (1100 WATT)"),
                    cell("Adjust The Microwave Times To The Power Of The Oven In Use"),
                    cell("DAIRY"),
                    cell("O  2 Large Eggs\nO  100g Butter, Melted"),
                    cell("FRUITS"),
                    cell(""),
                    cell("FLOURS & SUGARS"),
                    cell("O  1 Cup Plain Flour\nO  2 Tblspn Caster Sugar"),
                    cell("COOKS NOTE"),
                    cell("Keeps a week in a tin."),
                ]),
                Block::Para("".into()),
                Block::Para("O  Heat the oven to 180°C.".into()),
                Block::Para("O  Mix everything and press into a tin; bake".into()),
                Block::Para("until golden.".into()),
                Block::Break,
                Block::Table(vec![cell("SERVES"), cell("3")]),
                Block::Para("O  Something else.".into()),
            ],
        }
    }

    #[test]
    fn reads_the_template() {
        let d = from_word(&sample(), "12", today()).unwrap();
        let r = &d.recipe;
        assert_eq!(r.name, "Lemon and Lime Slice");
        assert_eq!(r.index_no, "12");
        assert_eq!(r.serves, Some(6));
        assert_eq!((r.kcal, r.kj), (Some(410), Some(1716)));
        assert_eq!((r.prep_min, r.cook_min), (Some(15), Some(35)));
        assert_eq!(
            r.microwave,
            "1100 watt: Adjust The Microwave Times To The Power Of The Oven In Use"
        );
        assert_eq!(r.added, Date::constant(2019, 5, 6));
        let rows: Vec<(bool, &str, &str, &str)> = r
            .ingredients
            .iter()
            .map(|i| (i.heading, i.qty.as_str(), i.unit.as_str(), i.name.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (true, "", "", "Dairy"),
                (false, "2", "", "Large Eggs"),
                (false, "100", "g", "Butter, Melted"),
                (true, "", "", "Flours & Sugars"),
                (false, "1", "Cup", "Plain Flour"),
                (false, "2", "Tblspn", "Caster Sugar"),
            ]
        );
        assert_eq!(
            r.method,
            [
                "Heat the oven to 180°C.",
                "Mix everything and press into a tin; bake until golden."
            ]
        );
        assert_eq!(r.notes, "Time to serve: 5 min.\nKeeps a week in a tin.");
        assert_eq!(d.warnings.len(), 1, "{:?}", d.warnings);
    }

    #[test]
    fn the_blank_template_is_not_a_recipe() {
        let blank = WordDoc {
            headers: vec!["[NUMBER]\nTITLE".into()],
            footers: vec![],
            body: vec![Block::Table(vec![
                vec!["SERVES".into()],
                vec!["".into()],
                vec!["DAIRY".into()],
                vec!["".into()],
            ])],
        };
        assert!(from_word(&blank, "Template", today()).is_err());
    }

    #[test]
    fn no_header_uses_the_file_name() {
        let mut doc = sample();
        doc.headers.clear();
        let d = from_word(&doc, "301 Lemon slice", today()).unwrap();
        assert_eq!(d.recipe.name, "301 Lemon slice");
        assert_eq!(d.recipe.index_no, "301");
        assert_eq!(d.warnings.len(), 2);
    }

    #[test]
    fn times_and_dates() {
        assert_eq!(minutes("1 Hour 10 Min"), Some(70));
        assert_eq!(minutes(" 20 "), Some(20));
        assert_eq!(minutes("2 Hours"), Some(120));
        assert_eq!(minutes(""), None);
        assert_eq!(
            find_date("Inception, Monday, December 16, 2013"),
            Some(Date::constant(2013, 12, 16))
        );
        assert_eq!(
            find_date("written 9 April 2024"),
            Some(Date::constant(2024, 4, 9))
        );
        assert_eq!(find_date("on 9/04/2024"), Some(Date::constant(2024, 4, 9)));
        assert_eq!(find_date("nothing"), None);
    }

    #[test]
    fn ticks() {
        assert_eq!(strip_tick("O  2 eggs"), Some("2 eggs"));
        assert_eq!(strip_tick("\u{F06F} 2 eggs"), Some("2 eggs"));
        assert_eq!(strip_tick("Orange juice"), None);
        assert!(is_label("FLOURS & SUGARS"));
        assert!(is_label("MICROWAVE (1100 WATT)"));
        assert!(!is_label("8-12"));
        assert!(!is_label("O  2 EGGS"));
    }

    #[test]
    fn chapters_from_folder_and_name() {
        let chapters: Vec<Chapter> = crate::schema::CHAPTERS
            .iter()
            .enumerate()
            .map(|(i, n)| Chapter {
                id: i as Id + 1,
                name: n.to_string(),
            })
            .collect();
        let id = |n: &str| chapters.iter().find(|c| c.name == n).map(|c| c.id);
        let g = |name: &str, folder: Option<&str>| guess_chapter(name, folder, &chapters);
        assert_eq!(g("Orange Cake with Almond Crumb", None), id("Baking"));
        assert_eq!(g("Chicken with Mushroom Sauce", None), id("Mains"));
        assert_eq!(g("Pumpkin Soup", None), id("Soups"));
        assert_eq!(g("Lemon Cheesecake", None), id("Desserts"));
        assert_eq!(g("Buttermilk Pancakes", None), id("Breakfast"));
        assert_eq!(g("Something Nice", Some("Desserts")), id("Desserts"));
        assert_eq!(g("Something Nice", Some("Main meals")), id("Mains"));
        assert_eq!(g("Something Nice", Some("Misc")), None);
        // The folder wins over the name.
        assert_eq!(g("Chicken Soup", Some("Mains")), id("Mains"));
        assert_eq!(g("Chicken Pie", Some("Cakes")), id("Baking"));
        assert_eq!(g("Chicken Pie", Some("Recipes 2014")), id("Mains"));
    }

    #[test]
    fn capitals() {
        assert_eq!(title_case("LEMON AND LIME SLICE"), "Lemon and Lime Slice");
        assert_eq!(title_case("Nan's pie"), "Nan's pie");
        assert_eq!(title_case("LEGUMES, NUTS"), "Legumes, Nuts");
    }
}
