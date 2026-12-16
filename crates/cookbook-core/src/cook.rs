//! Cook mode's reading of a recipe: which ingredients a step uses, and the
//! times in a step that are worth a timer ("bake for 12–15 minutes").

use crate::qty::Ingredient;

/// Words that say what kind or how cut, not what the ingredient is.
const NOT_THE_THING: &[&str] = &[
    "fresh",
    "large",
    "small",
    "medium",
    "chopped",
    "sliced",
    "diced",
    "grated",
    "ground",
    "plain",
    "whole",
    "extra",
    "finely",
    "roughly",
    "cut",
    "into",
    "and",
    "the",
    "for",
    "with",
    "taste",
    "about",
    "softened",
    "melted",
    "peeled",
    "halved",
    "crushed",
    "minced",
    "packed",
    "cold",
    "warm",
    "hot",
    "boiling",
    "room",
    "temperature",
    "optional",
    "good",
    "quality",
    "pieces",
    "piece",
    "thinly",
    "thickly",
    "lightly",
    "beaten",
    "free",
    "range",
    "dried",
    "frozen",
    "tinned",
    "canned",
    "drained",
    "rinsed",
    "trimmed",
    "some",
    "more",
    "extra",
];

/// The ingredients (by their place in `list`) that a step mentions, such as
/// "the oats" for "1 cup rolled oats". Headings are never in it.
pub fn for_step(list: &[Ingredient], step: &str) -> Vec<usize> {
    let words = words(step);
    list.iter()
        .enumerate()
        .filter(|(_, i)| match i {
            Ingredient::Heading(_) => false,
            Ingredient::Item { name, .. } => {
                names(name).iter().any(|n| words.iter().any(|w| same(n, w)))
            }
        })
        .map(|(i, _)| i)
        .collect()
}

/// Lowercase words of letters.
fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.len() >= 3)
        .map(str::to_string)
        .collect()
}

/// What an ingredient is called, for finding it in a step: the last word of
/// "rolled oats", and the word before "of" in "bicarbonate of soda" or
/// "zest of 1 lemon" as well as the last.
fn names(name: &str) -> Vec<String> {
    let main = name.split([',', '(']).next().unwrap_or(name).to_lowercase();
    let mut out = Vec::new();
    for part in main.split(" of ") {
        if let Some(w) = words(part)
            .into_iter()
            .rev()
            .find(|w| !NOT_THE_THING.contains(&w.as_str()))
        {
            out.push(w);
        }
    }
    out
}

/// The same word, give or take a plural, or one the start of the other
/// ("bicarb" and "bicarbonate").
fn same(a: &str, b: &str) -> bool {
    let a = a.trim_end_matches('s');
    let b = b.trim_end_matches('s');
    a == b || (a.len().min(b.len()) >= 5 && (a.starts_with(b) || b.starts_with(a)))
}

/// A time in a step: the words as written ("12–15 minutes") and how long
/// the timer runs, the shorter time when there's a range, so the cook checks
/// early.
#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub text: String,
    pub secs: u32,
}

/// The times in a step, in the order they're written: "30 seconds",
/// "10 min", "1 hour 10 minutes", "1½ hours", "12-15 minutes", "half an
/// hour".
pub fn timers(step: &str) -> Vec<Timer> {
    let lower = step.to_lowercase().replace(['–', '—'], "-");
    let toks = tokens(&lower);
    let mut out: Vec<Timer> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let Some((n, used)) = number_at(&toks, i) else {
            i += 1;
            continue;
        };
        // A range: "12-15", "12 to 15".
        let mut j = i + used;
        let mut hi = None;
        if j < toks.len() && (toks[j] == "-" || toks[j] == "to" || toks[j] == "or") {
            if let Some((h, u)) = number_at(&toks, j + 1) {
                hi = Some(h);
                j += 1 + u;
            }
        }
        let Some(unit) = toks.get(j).and_then(|t| unit_secs(t)) else {
            i += 1;
            continue;
        };
        let mut secs = n * unit;
        let mut end = j + 1;
        // "1 hour 10 minutes", "1 hour and 10 minutes".
        let mut k = end;
        if toks.get(k).is_some_and(|t| t == "and") {
            k += 1;
        }
        if let Some((m, u)) = number_at(&toks, k) {
            if let Some(unit2) = toks.get(k + u).and_then(|t| unit_secs(t)) {
                if unit2 < unit && hi.is_none() {
                    secs += m * unit2;
                    end = k + u + 1;
                }
            }
        }
        let secs = secs.round() as u32;
        if secs > 0 && secs <= 48 * 3600 {
            let text = toks[i..end]
                .join(" ")
                .replace(" - ", "–")
                .replace(" ½", "½");
            out.push(Timer { text, secs });
        }
        i = end;
    }
    out
}

/// Words, numbers and dashes, each on its own: "12-15 minutes," gives "12",
/// "-", "15", "minutes".
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(std::mem::take(cur));
        }
    };
    let mut prev_digit = false;
    for c in s.chars() {
        let digit = c.is_ascii_digit() || c == '.' && prev_digit || c == '/';
        if c.is_alphanumeric() || digit || "½¼¾⅓⅔".contains(c) {
            let frac = "½¼¾⅓⅔".contains(c);
            if !cur.is_empty()
                && (digit || frac) != (prev_digit || cur.ends_with(['½', '¼', '¾', '⅓', '⅔']))
            {
                flush(&mut cur, &mut out);
            }
            cur.push(c);
            prev_digit = digit || frac;
        } else {
            flush(&mut cur, &mut out);
            if c == '-' {
                out.push("-".into());
            }
            prev_digit = false;
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// A number starting at `toks[i]` and how many tokens it took: "10", "1.5",
/// "1 1/2", "1½", "½", "an" or "a" (one), "half an".
fn number_at(toks: &[String], i: usize) -> Option<(f64, usize)> {
    let t = toks.get(i)?;
    if t == "half" && toks.get(i + 1).is_some_and(|n| n == "an" || n == "a") {
        return Some((0.5, 2));
    }
    if t == "an" || t == "a" {
        // Only before a unit: "an hour", not "a tray".
        return toks.get(i + 1).and_then(|u| unit_secs(u)).map(|_| (1.0, 1));
    }
    let n = simple(t)?;
    // "1 1/2".
    if let Some(f) = toks
        .get(i + 1)
        .filter(|f| f.contains('/'))
        .and_then(|f| simple(f))
    {
        if f < 1.0 {
            return Some((n + f, 2));
        }
    }
    Some((n, 1))
}

fn simple(t: &str) -> Option<f64> {
    let frac = |c: char| match c {
        '½' => Some(0.5),
        '¼' => Some(0.25),
        '¾' => Some(0.75),
        '⅓' => Some(1.0 / 3.0),
        '⅔' => Some(2.0 / 3.0),
        _ => None,
    };
    if let Some(last) = t.chars().last().and_then(frac) {
        let head = &t[..t.len() - t.chars().last()?.len_utf8()];
        let whole = if head.is_empty() {
            0.0
        } else {
            head.parse().ok()?
        };
        return Some(whole + last);
    }
    if let Some((a, b)) = t.split_once('/') {
        let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
        return (b > 0.0).then(|| a / b);
    }
    t.parse().ok().filter(|n: &f64| n.is_finite())
}

fn unit_secs(t: &str) -> Option<f64> {
    match t {
        "sec" | "secs" | "second" | "seconds" => Some(1.0),
        "min" | "mins" | "minute" | "minutes" => Some(60.0),
        "hr" | "hrs" | "hour" | "hours" => Some(3600.0),
        _ => None,
    }
}

/// A countdown: "4:05", or "1:02:30" over an hour.
pub fn clock(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qty::rows;

    fn list(text: &str) -> Vec<Ingredient> {
        rows(text).iter().map(|r| r.ingredient()).collect()
    }

    fn named(list: &[Ingredient], idx: Vec<usize>) -> Vec<String> {
        idx.into_iter().map(|i| list[i].parts(1.0).1).collect()
    }

    #[test]
    fn a_step_finds_its_ingredients() {
        let l = list(
            "For the biscuits:\n1 cup rolled oats\n1 cup plain flour\n1 cup brown sugar\n¾ cup desiccated coconut\n125 g butter\n2 tbsp golden syrup\n½ tsp bicarbonate of soda\n2 tbsp boiling water\nZest of 1 lemon\n2 eggs, beaten",
        );
        assert_eq!(
            named(&l, for_step(&l, "Mix the oats, flour, sugar and coconut.")),
            [
                "rolled oats",
                "plain flour",
                "brown sugar",
                "desiccated coconut"
            ]
        );
        assert_eq!(
            named(
                &l,
                for_step(
                    &l,
                    "Dissolve the bicarb in the water and stir it into the butter."
                )
            ),
            ["butter", "bicarbonate of soda", "boiling water"]
        );
        assert_eq!(
            named(&l, for_step(&l, "Whisk in the egg and the lemon zest.")),
            ["Zest of 1 lemon", "eggs, beaten"]
        );
        assert!(for_step(&l, "Heat the oven to 160°C.").is_empty());
    }

    #[test]
    fn times_in_a_step() {
        let t = |s: &str| {
            timers(s)
                .into_iter()
                .map(|t| (t.text, t.secs))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            t("Roll into balls and bake for 12–15 minutes."),
            [("12–15 minutes".to_string(), 720)]
        );
        assert_eq!(
            t("Simmer for 1 hour 10 minutes."),
            [("1 hour 10 minutes".to_string(), 4200)]
        );
        assert_eq!(
            t("Roast for 1½ hours, then rest 10 min."),
            [("1½ hours".to_string(), 5400), ("10 min".to_string(), 600)]
        );
        assert_eq!(t("Stir for 30 seconds."), [("30 seconds".to_string(), 30)]);
        assert_eq!(
            t("Chill for half an hour."),
            [("half an hour".to_string(), 1800)]
        );
        assert_eq!(
            t("Bake 20 to 25 mins"),
            [("20 to 25 mins".to_string(), 1200)]
        );
        assert!(t("Heat the oven to 180°C and line a tray.").is_empty());
        assert!(t("Add 2 cups of stock.").is_empty());
    }

    #[test]
    fn countdowns_read_naturally() {
        assert_eq!(clock(245), "4:05");
        assert_eq!(clock(3750), "1:02:30");
        assert_eq!(clock(0), "0:00");
    }
}
