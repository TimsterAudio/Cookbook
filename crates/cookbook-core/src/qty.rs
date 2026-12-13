//! Ingredient lines: "600 g baby potatoes", "1½ cups milk", "2-3 cloves
//! garlic", "Salt and pepper". Each is read into an amount, a unit and the
//! rest, so a recipe can be made for more or fewer people and the shopping
//! list can add the same thing up from two recipes.
//!
//! Ingredients are kept as rows (`Row`): an amount, a unit and the
//! ingredient, each as typed, or a heading ("For the sauce"). Lines of text,
//! such as a list pasted in, are read into rows with `rows`.

/// How much: one number, or a range ("2-3").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Amount {
    pub lo: f64,
    pub hi: Option<f64>,
}

impl Amount {
    pub fn times(self, factor: f64) -> Amount {
        Amount {
            lo: self.lo * factor,
            hi: self.hi.map(|h| h * factor),
        }
    }

    /// Written for a recipe: "1½", "2–3", "450".
    pub fn text(self, unit: &str) -> String {
        match self.hi {
            Some(h) => format!("{}–{}", number(self.lo, unit), number(h, unit)),
            None => number(self.lo, unit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ingredient {
    /// "For the sauce", from a line ending in ':'.
    Heading(String),
    Item {
        amount: Option<Amount>,
        /// The amount as it was typed, shown when the recipe isn't scaled.
        amount_text: String,
        unit: String,
        name: String,
    },
}

impl Ingredient {
    /// The amount and unit to show in bold ("1½ cups"), and the rest
    /// ("milk"), made for `factor` times as many people.
    pub fn parts(&self, factor: f64) -> (String, String) {
        match self {
            Ingredient::Heading(h) => (String::new(), h.clone()),
            Ingredient::Item {
                amount,
                amount_text,
                unit,
                name,
            } => {
                let scaled = amount.filter(|_| (factor - 1.0).abs() > 1e-9);
                let amt = match scaled {
                    Some(a) => a.times(factor).text(unit),
                    None => amount_text.clone(),
                };
                // "1 Cups" made from "2 Cups" for half as many: one cup.
                let unit = match scaled {
                    Some(a) if a.times(factor).lo <= 1.0 && a.times(factor).hi.is_none() => {
                        let key = unit_key(unit);
                        if unit.len() == key.len() + 1 && unit.to_lowercase() == format!("{key}s") {
                            unit[..key.len()].to_string()
                        } else {
                            unit.clone()
                        }
                    }
                    _ => unit.clone(),
                };
                let lead = [amt.as_str(), unit.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" ");
                (lead, name.clone())
            }
        }
    }

    /// The whole line, for `factor` times as many people.
    pub fn line(&self, factor: f64) -> String {
        let (lead, rest) = self.parts(factor);
        match (lead.is_empty(), rest.is_empty()) {
            (true, _) => rest,
            (false, true) => lead,
            (false, false) => format!("{lead} {rest}"),
        }
    }

    pub fn is_heading(&self) -> bool {
        matches!(self, Ingredient::Heading(_))
    }
}

/// One ingredient as it's kept: the amount, unit and ingredient each as
/// typed, or a heading such as "For the sauce".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub heading: bool,
    pub qty: String,
    pub unit: String,
    pub name: String,
}

impl Row {
    pub fn heading(name: &str) -> Row {
        Row {
            heading: true,
            name: name.trim().to_string(),
            ..Row::default()
        }
    }

    pub fn item(qty: &str, unit: &str, name: &str) -> Row {
        Row {
            heading: false,
            qty: qty.trim().to_string(),
            unit: unit.trim().to_string(),
            name: name.trim().to_string(),
        }
    }

    /// Nothing typed in it.
    pub fn is_empty(&self) -> bool {
        self.qty.trim().is_empty() && self.unit.trim().is_empty() && self.name.trim().is_empty()
    }

    /// Read for showing and scaling.
    pub fn ingredient(&self) -> Ingredient {
        if self.heading {
            return Ingredient::Heading(self.name.trim().trim_end_matches(':').to_string());
        }
        let qty = self.qty.trim();
        // The amount only counts if it's the whole box: "2-3" or "1½", not
        // "a few".
        let amount = read_amount(qty).and_then(|(a, n)| qty[n..].trim().is_empty().then_some(a));
        Ingredient::Item {
            amount,
            amount_text: qty.to_string(),
            unit: self.unit.trim().to_string(),
            name: self.name.trim().to_string(),
        }
    }

    /// The row for a line of text: "600 g baby potatoes", "For the sauce:".
    pub fn from_line(line: &str) -> Option<Row> {
        Some(match parse_line(line)? {
            Ingredient::Heading(h) => Row::heading(&h),
            Ingredient::Item {
                amount_text,
                unit,
                name,
                ..
            } => Row::item(&amount_text, &unit, &name),
        })
    }

    /// The row written as one line, as `from_line` reads it.
    pub fn line(&self) -> String {
        if self.heading {
            format!("{}:", self.name.trim())
        } else {
            self.ingredient().line(1.0)
        }
    }
}

/// Read lines of text into rows, skipping blank lines.
pub fn rows(text: &str) -> Vec<Row> {
    text.lines().filter_map(Row::from_line).collect()
}

/// Read every line of a recipe's ingredients, skipping blank lines.
pub fn parse_list(text: &str) -> Vec<Ingredient> {
    text.lines().filter_map(parse_line).collect()
}

/// Read one line. Blank lines are `None`.
pub fn parse_line(line: &str) -> Option<Ingredient> {
    let line = line.trim().trim_start_matches(['-', '•', '*']).trim();
    if line.is_empty() {
        return None;
    }
    if let Some(h) = line.strip_suffix(':') {
        return Some(Ingredient::Heading(h.trim().to_string()));
    }
    let (amount, used) = match read_amount(line) {
        Some((a, n)) => (Some(a), n),
        None => (None, 0),
    };
    let amount_text = line[..used].trim().to_string();
    let rest = line[used..].trim_start();
    let (unit, rest) = if amount.is_some() {
        read_unit(rest)
    } else {
        (String::new(), rest)
    };
    Some(Ingredient::Item {
        amount,
        amount_text,
        unit,
        name: rest.trim().to_string(),
    })
}

/// Units that are read off the front of the name, with the singular each
/// stands for (so "2 cups" and "1 cup" add up).
const UNITS: &[(&str, &str)] = &[
    ("g", "g"),
    ("gm", "g"),
    ("gms", "g"),
    ("gram", "g"),
    ("grams", "g"),
    ("kg", "kg"),
    ("kgs", "kg"),
    ("mg", "mg"),
    ("ml", "ml"),
    ("mls", "ml"),
    ("l", "L"),
    ("litre", "L"),
    ("litres", "L"),
    ("liter", "L"),
    ("liters", "L"),
    ("tsp", "tsp"),
    ("tsps", "tsp"),
    ("tspn", "tsp"),
    ("tspns", "tsp"),
    ("teaspoon", "tsp"),
    ("teaspoons", "tsp"),
    ("tbsp", "tbsp"),
    ("tbsps", "tbsp"),
    ("tbs", "tbsp"),
    ("tblspn", "tbsp"),
    ("tblspns", "tbsp"),
    ("tblsp", "tbsp"),
    ("tblsps", "tbsp"),
    ("tbls", "tbsp"),
    ("tablespoon", "tbsp"),
    ("tablespoons", "tbsp"),
    ("cup", "cup"),
    ("cups", "cup"),
    ("oz", "oz"),
    ("lb", "lb"),
    ("lbs", "lb"),
    ("pinch", "pinch"),
    ("pinches", "pinch"),
    ("handful", "handful"),
    ("handfuls", "handful"),
    ("clove", "clove"),
    ("cloves", "clove"),
    ("can", "can"),
    ("cans", "can"),
    ("tin", "tin"),
    ("tins", "tin"),
    ("head", "head"),
    ("heads", "head"),
    ("sprig", "sprig"),
    ("sprigs", "sprig"),
    ("bunch", "bunch"),
    ("bunches", "bunch"),
    ("slice", "slice"),
    ("slices", "slice"),
    ("stalk", "stalk"),
    ("stalks", "stalk"),
    ("packet", "packet"),
    ("packets", "packet"),
    ("pkt", "packet"),
    ("pkts", "packet"),
    ("sheet", "sheet"),
    ("sheets", "sheet"),
];

/// The unit in its plain form, for adding up: "Cups" → "cup".
pub fn unit_key(unit: &str) -> String {
    let u = unit.trim().trim_end_matches('.').to_lowercase();
    UNITS
        .iter()
        .find(|(w, _)| *w == u)
        .map(|(_, k)| k.to_string())
        .unwrap_or(u)
}

fn read_unit(s: &str) -> (String, &str) {
    let end = s
        .find(|c: char| !c.is_alphabetic() && c != '.')
        .unwrap_or(s.len());
    let word = &s[..end];
    let bare = word.trim_end_matches('.').to_lowercase();
    if !bare.is_empty() && UNITS.iter().any(|(w, _)| *w == bare) {
        let rest = s[end..].trim_start();
        // "2 cups of flour": the "of" goes too.
        let rest = rest.strip_prefix("of ").unwrap_or(rest);
        (word.trim_end_matches('.').to_string(), rest)
    } else {
        (String::new(), s)
    }
}

fn vulgar(c: char) -> Option<f64> {
    Some(match c {
        '½' => 0.5,
        '⅓' => 1.0 / 3.0,
        '⅔' => 2.0 / 3.0,
        '¼' => 0.25,
        '¾' => 0.75,
        '⅕' => 0.2,
        '⅛' => 0.125,
        '⅜' => 0.375,
        '⅝' => 0.625,
        '⅞' => 0.875,
        _ => return None,
    })
}

/// A number at the start of `s`: "2", "1.5", "1,5", "½", "1½", "1/2",
/// "1 1/2". Returns it and how many bytes it took.
fn read_number(s: &str) -> Option<(f64, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i].is_ascii_digit() || ((b[i] == b'.' || b[i] == b',') && i > 0)) {
        i += 1;
    }
    // A trailing "." or "," isn't part of the number ("2, finely chopped").
    while i > 0 && (b[i - 1] == b'.' || b[i - 1] == b',') {
        i -= 1;
    }
    let mut value = if i > 0 {
        s[..i].replace(',', ".").parse::<f64>().ok()?
    } else {
        0.0
    };
    let whole = i > 0;
    // "1½" or "½"
    if let Some(c) = s[i..].chars().next() {
        if let Some(f) = vulgar(c) {
            return Some((value + f, i + c.len_utf8()));
        }
    }
    if !whole {
        return None;
    }
    // "1/2"
    let sl = slash_len(&s[i..]);
    if sl > 0 {
        if let Some(f) = fraction(&s[..i + sl]) {
            return Some((f, i + sl));
        }
    }
    // "1 1/2" or "1 ½"
    let after = &s[i..];
    let trimmed = after.trim_start_matches(' ');
    let spaces = after.len() - trimmed.len();
    if spaces > 0 {
        if let Some(c) = trimmed.chars().next() {
            if let Some(f) = vulgar(c) {
                return Some((value + f, i + spaces + c.len_utf8()));
            }
        }
        let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            if let Some(f) = fraction(&trimmed[..digits + slash_len(&trimmed[digits..])]) {
                let n = digits + slash_len(&trimmed[digits..]);
                if n > digits {
                    value += f;
                    return Some((value, i + spaces + n));
                }
            }
        }
    }
    Some((value, i))
}

/// "/2" at the start of `s`: its length, or 0.
fn slash_len(s: &str) -> usize {
    let b = s.as_bytes();
    if b.first() == Some(&b'/') {
        let d = b[1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if d > 0 {
            return 1 + d;
        }
    }
    0
}

/// "3/4" → 0.75.
fn fraction(s: &str) -> Option<f64> {
    let (a, b) = s.split_once('/')?;
    let a: f64 = a.parse().ok()?;
    let b: f64 = b.parse().ok()?;
    (b != 0.0).then_some(a / b)
}

/// The amount at the start of a line, with a range ("2-3", "2 to 3"), and
/// how many bytes it took. A number stuck to a unit ("600g") is read too.
fn read_amount(s: &str) -> Option<(Amount, usize)> {
    let (lo, mut n) = read_number(s)?;
    let mut hi = None;
    let rest = &s[n..];
    let t = rest.trim_start();
    for sep in ["-", "–", "to "] {
        if let Some(after) = t.strip_prefix(sep) {
            let after_t = after.trim_start();
            if let Some((h, m)) = read_number(after_t) {
                hi = Some(h);
                n += (rest.len() - t.len()) + sep.len() + (after.len() - after_t.len()) + m;
                break;
            }
        }
    }
    Some((Amount { lo, hi }, n))
}

/// A number written for a recipe: fractions cooks use (½, ⅓, ¼, ¾), whole
/// grams and millilitres, and no long decimals.
pub fn number(x: f64, unit: &str) -> String {
    if x <= 0.0 {
        return "0".into();
    }
    let u = unit_key(unit);
    if (u == "g" || u == "ml") && x >= 10.0 {
        let step = if x >= 100.0 { 5.0 } else { 1.0 };
        return format!("{}", ((x / step).round() * step) as i64);
    }
    if x >= 10.0 {
        return format!("{}", x.round() as i64);
    }
    let whole = x.floor();
    let frac = x - whole;
    const NICE: [(f64, &str); 8] = [
        (0.0, ""),
        (0.125, "⅛"),
        (0.25, "¼"),
        (1.0 / 3.0, "⅓"),
        (0.5, "½"),
        (2.0 / 3.0, "⅔"),
        (0.75, "¾"),
        (1.0, ""),
    ];
    let (best, glyph) = NICE
        .iter()
        .min_by(|a, b| (a.0 - frac).abs().total_cmp(&(b.0 - frac).abs()))
        .copied()
        .unwrap_or((0.0, ""));
    if (best - frac).abs() <= 0.04 {
        let w = if best == 1.0 { whole + 1.0 } else { whole } as i64;
        return match (w, glyph) {
            (0, "") => "0".into(),
            (0, g) => g.into(),
            (w, g) => format!("{w}{g}"),
        };
    }
    let s = format!("{x:.1}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(line: &str) -> (Option<Amount>, String, String) {
        match parse_line(line).unwrap() {
            Ingredient::Item {
                amount, unit, name, ..
            } => (amount, unit, name),
            h => panic!("{h:?}"),
        }
    }

    fn one(x: f64) -> Option<Amount> {
        Some(Amount { lo: x, hi: None })
    }

    #[test]
    fn halving_cups_and_quarters() {
        let half = |q: &str, u: &str, n: &str| Row::item(q, u, n).ingredient().line(0.5);
        assert_eq!(half("2", "Cups", "icing sugar"), "1 Cup icing sugar");
        assert_eq!(half("1/4", "Cup", "coconut"), "⅛ Cup coconut");
        assert_eq!(half("6", "Cups", "flour"), "3 Cups flour");
    }

    #[test]
    fn reads_amounts_units_and_names() {
        assert_eq!(
            item("600 g baby potatoes"),
            (one(600.0), "g".into(), "baby potatoes".into())
        );
        assert_eq!(
            item("600g baby potatoes"),
            (one(600.0), "g".into(), "baby potatoes".into())
        );
        assert_eq!(
            item("1½ cups milk"),
            (one(1.5), "cups".into(), "milk".into())
        );
        assert_eq!(
            item("1 1/2 cups of milk"),
            (one(1.5), "cups".into(), "milk".into())
        );
        assert_eq!(
            item("3/4 tsp salt"),
            (one(0.75), "tsp".into(), "salt".into())
        );
        assert_eq!(item("½ lemon"), (one(0.5), "".into(), "lemon".into()));
        assert_eq!(item("2 lemons"), (one(2.0), "".into(), "lemons".into()));
        assert_eq!(
            item("1.5 kg pumpkin"),
            (one(1.5), "kg".into(), "pumpkin".into())
        );
        assert_eq!(
            item("Salt and pepper"),
            (None, "".into(), "Salt and pepper".into())
        );
        assert_eq!(
            item("2-3 cloves garlic"),
            (
                Some(Amount {
                    lo: 2.0,
                    hi: Some(3.0)
                }),
                "cloves".into(),
                "garlic".into()
            )
        );
        assert_eq!(
            item("2 to 3 tbsp. honey"),
            (
                Some(Amount {
                    lo: 2.0,
                    hi: Some(3.0)
                }),
                "tbsp".into(),
                "honey".into()
            )
        );
        // A word that only starts like a unit stays in the name.
        assert_eq!(
            item("2 large eggs"),
            (one(2.0), "".into(), "large eggs".into())
        );
        assert_eq!(
            item("4 grapefruit"),
            (one(4.0), "".into(), "grapefruit".into())
        );
        assert_eq!(item("- 1 onion"), (one(1.0), "".into(), "onion".into()));
    }

    #[test]
    fn headings_and_blank_lines() {
        let list = parse_list("For the sauce:\n\n  2 tbsp butter\n");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], Ingredient::Heading("For the sauce".into()));
    }

    #[test]
    fn unscaled_lines_stay_as_typed() {
        let i = parse_line("1 1/2 cups milk").unwrap();
        assert_eq!(i.line(1.0), "1 1/2 cups milk");
    }

    #[test]
    fn scales() {
        let s = |line: &str, f: f64| parse_line(line).unwrap().line(f);
        assert_eq!(s("600 g baby potatoes", 1.5), "900 g baby potatoes");
        assert_eq!(s("2 lemons", 1.5), "3 lemons");
        assert_eq!(s("1 head garlic", 1.5), "1½ head garlic");
        assert_eq!(s("3 tbsp olive oil", 0.5), "1½ tbsp olive oil");
        assert_eq!(s("1 cup flour", 1.0 / 3.0), "⅓ cup flour");
        assert_eq!(s("2-3 cloves garlic", 2.0), "4–6 cloves garlic");
        assert_eq!(s("150 g green beans", 1.5), "225 g green beans");
        assert_eq!(s("75 ml cream", 0.5), "38 ml cream");
        assert_eq!(s("Salt and pepper", 2.0), "Salt and pepper");
        assert_eq!(s("1 egg", 0.7), "⅔ egg");
        assert_eq!(s("1 egg", 0.6), "0.6 egg");
    }

    #[test]
    fn numbers() {
        assert_eq!(number(0.25, ""), "¼");
        assert_eq!(number(2.0, ""), "2");
        assert_eq!(number(2.98, ""), "3");
        assert_eq!(number(12.4, ""), "12");
        assert_eq!(number(1234.0, "g"), "1235");
        assert_eq!(number(1.5, "kg"), "1½");
    }

    #[test]
    fn rows_from_lines_and_back() {
        let r = rows("For the sauce:\n1½ cups milk\n\n2-3 cloves garlic\nSalt and pepper");
        assert_eq!(r.len(), 4);
        assert_eq!(r[0], Row::heading("For the sauce"));
        assert_eq!(r[1], Row::item("1½", "cups", "milk"));
        assert_eq!(r[2], Row::item("2-3", "cloves", "garlic"));
        assert_eq!(r[3], Row::item("", "", "Salt and pepper"));
        assert_eq!(r[0].line(), "For the sauce:");
        assert_eq!(r[1].line(), "1½ cups milk");
        // A row scales from its own boxes.
        assert_eq!(r[1].ingredient().line(2.0), "3 cups milk");
        assert_eq!(
            Row::item("a few", "", "olives").ingredient().line(2.0),
            "a few olives"
        );
        assert!(Row::item(" ", "", "").is_empty());
    }

    #[test]
    fn units_have_one_key() {
        assert_eq!(unit_key("Cups"), "cup");
        assert_eq!(unit_key("tbsp."), "tbsp");
        assert_eq!(unit_key("grams"), "g");
    }
}
