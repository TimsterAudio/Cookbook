//! Recipes, chapters, collections, notes, the days each recipe was made,
//! pictures and the shopping list, read from and written to the book.

use jiff::civil::Date;
use rusqlite::{params, OptionalExtension, Row};

use crate::book::Book;
use crate::error::{Error, Result};
pub use crate::qty::Row as IngredientRow;
use crate::qty::{self, Amount, Ingredient};

pub type Id = i64;

#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    pub id: Id,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    pub id: Id,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    /// 0 for a recipe not saved yet.
    pub id: Id,
    pub name: String,
    pub chapter: Option<Id>,
    pub description: String,
    pub prep_min: Option<u32>,
    pub cook_min: Option<u32>,
    pub serves: Option<u32>,
    /// 0 (not rated) to 5.
    pub rating: u8,
    pub source: String,
    pub favourite: bool,
    /// In order; see [`qty::Row`].
    pub ingredients: Vec<IngredientRow>,
    /// The method, a step each.
    pub method: Vec<String>,
    pub added: Date,
    pub changed: Date,
    /// The recipe's number in the family's own numbering, such as "12".
    pub index_no: String,
    /// Calories and kilojoules a serve, as written.
    pub kcal: Option<u32>,
    pub kj: Option<u32>,
    /// A line about cooking it in the microwave.
    pub microwave: String,
    /// The cook's notes: tips, swaps, where it came from.
    pub notes: String,
}

impl Recipe {
    pub fn new(today: Date) -> Recipe {
        Recipe {
            id: 0,
            name: String::new(),
            chapter: None,
            description: String::new(),
            prep_min: None,
            cook_min: None,
            serves: Some(4),
            rating: 0,
            source: String::new(),
            favourite: false,
            ingredients: Vec::new(),
            method: Vec::new(),
            added: today,
            changed: today,
            index_no: String::new(),
            kcal: None,
            kj: None,
            microwave: String::new(),
            notes: String::new(),
        }
    }

    pub fn total_min(&self) -> Option<u32> {
        total(self.prep_min, self.cook_min)
    }

    pub fn ingredient_list(&self) -> Vec<Ingredient> {
        self.ingredients
            .iter()
            .filter(|r| !r.is_empty())
            .map(IngredientRow::ingredient)
            .collect()
    }

    /// The steps with something in them.
    pub fn steps(&self) -> Vec<String> {
        self.method
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

fn total(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

/// Steps from text: one a line, blank lines skipped, and numbers typed
/// at the start ("3. Bake") left off, since they're numbered when shown.
pub fn steps(method: &str) -> Vec<String> {
    method
        .lines()
        .map(|l| {
            let t = l.trim();
            let digits = t.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 && digits < 3 {
                let rest = &t[digits..];
                if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
                    return r.trim().to_string();
                }
            }
            t.to_string()
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// What the list of recipes shows, and what it sorts and searches by.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub id: Id,
    pub name: String,
    pub chapter: Option<Id>,
    pub total_min: Option<u32>,
    pub rating: u8,
    pub favourite: bool,
    pub cooked: u32,
    pub last_cooked: Option<Date>,
    pub added: Date,
    /// The first picture, for the list.
    pub picture: Option<Id>,
    pub collections: Vec<Id>,
    /// The family's number for it, or empty.
    pub index_no: String,
    /// Name, description, ingredients, source and notes, lower case, to search.
    pub search: String,
}

impl Summary {
    /// Does it have every word of `query` somewhere?
    pub fn matches(&self, query: &str) -> bool {
        query
            .to_lowercase()
            .split_whitespace()
            .all(|w| self.search.contains(w))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub id: Id,
    pub day: Date,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoppingItem {
    pub id: Id,
    pub text: String,
    /// Which recipes it's for, "Traybake, Curry"; empty if added by hand.
    pub recipe: String,
    pub ticked: bool,
}

fn date(s: &str) -> Date {
    s.parse().unwrap_or(Date::constant(2000, 1, 1))
}

fn read_recipe(r: &Row) -> rusqlite::Result<Recipe> {
    let added: String = r.get(10)?;
    let changed: String = r.get(11)?;
    Ok(Recipe {
        id: r.get(0)?,
        name: r.get(1)?,
        chapter: r.get(2)?,
        description: r.get(3)?,
        prep_min: r.get(4)?,
        cook_min: r.get(5)?,
        serves: r.get(6)?,
        rating: r.get::<_, i64>(7)?.clamp(0, 5) as u8,
        source: r.get(8)?,
        favourite: r.get::<_, i64>(9)? != 0,
        ingredients: Vec::new(),
        method: Vec::new(),
        added: date(&added),
        changed: date(&changed),
        index_no: r.get(12)?,
        kcal: r.get(13)?,
        kj: r.get(14)?,
        microwave: r.get(15)?,
        notes: r.get(16)?,
    })
}

const RECIPE_COLS: &str = "id, name, chapter_id, description, prep_min, cook_min, serves, rating, source, favourite, added, changed, index_no, kcal, kj, microwave, notes";

impl Book {
    // ------------------------------------------------------------ meta

    pub fn title(&self) -> String {
        self.db()
            .query_row("SELECT value FROM meta WHERE key = 'title'", [], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| "Cookbook".into())
    }

    pub fn set_title(&self, title: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO meta (key, value) VALUES ('title', ?1)
             ON CONFLICT(key) DO UPDATE SET value = ?1",
            [title.trim()],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------ chapters

    pub fn chapters(&self) -> Result<Vec<Chapter>> {
        let mut st = self
            .db()
            .prepare("SELECT id, name FROM chapter ORDER BY pos, id")?;
        let rows = st.query_map([], |r| {
            Ok(Chapter {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_chapter(&self, name: &str) -> Result<Id> {
        let name = clean_name(name)?;
        self.db().execute(
            "INSERT INTO chapter (name, pos) VALUES (?1, (SELECT COALESCE(MAX(pos), 0) + 1 FROM chapter))",
            [name],
        )?;
        Ok(self.db().last_insert_rowid())
    }

    pub fn rename_chapter(&self, id: Id, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.db().execute(
            "UPDATE chapter SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        Ok(())
    }

    /// Remove a chapter; its recipes stay, in no chapter.
    pub fn delete_chapter(&self, id: Id) -> Result<()> {
        self.db()
            .execute("DELETE FROM chapter WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Move a chapter one place up (`-1`) or down (`1`).
    pub fn move_chapter(&mut self, id: Id, by: i64) -> Result<()> {
        let mut ids: Vec<Id> = self.chapters()?.into_iter().map(|c| c.id).collect();
        let Some(i) = ids.iter().position(|c| *c == id) else {
            return Ok(());
        };
        let j = i as i64 + by;
        if j < 0 || j >= ids.len() as i64 {
            return Ok(());
        }
        ids.swap(i, j as usize);
        let tx = self.db_mut().transaction()?;
        for (pos, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE chapter SET pos = ?1 WHERE id = ?2",
                params![pos as i64, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------ collections

    pub fn collections(&self) -> Result<Vec<Collection>> {
        let mut st = self
            .db()
            .prepare("SELECT id, name FROM collection ORDER BY name COLLATE NOCASE, id")?;
        let rows = st.query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_collection(&self, name: &str) -> Result<Id> {
        let name = clean_name(name)?;
        self.db()
            .execute("INSERT INTO collection (name) VALUES (?1)", [name])?;
        Ok(self.db().last_insert_rowid())
    }

    pub fn rename_collection(&self, id: Id, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.db().execute(
            "UPDATE collection SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        Ok(())
    }

    /// Remove a collection; the recipes in it stay.
    pub fn delete_collection(&self, id: Id) -> Result<()> {
        self.db()
            .execute("DELETE FROM collection WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn recipe_collections(&self, recipe: Id) -> Result<Vec<Id>> {
        let mut st = self.db().prepare(
            "SELECT collection_id FROM recipe_collection WHERE recipe_id = ?1 ORDER BY collection_id",
        )?;
        let rows = st.query_map([recipe], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Put a recipe in a collection, or take it out.
    pub fn set_in_collection(&self, recipe: Id, collection: Id, on: bool) -> Result<()> {
        if on {
            self.db().execute(
                "INSERT OR IGNORE INTO recipe_collection (recipe_id, collection_id) VALUES (?1, ?2)",
                [recipe, collection],
            )?;
        } else {
            self.db().execute(
                "DELETE FROM recipe_collection WHERE recipe_id = ?1 AND collection_id = ?2",
                [recipe, collection],
            )?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ recipes

    pub fn recipe(&self, id: Id) -> Result<Option<Recipe>> {
        let Some(mut r) = self
            .db()
            .query_row(
                &format!("SELECT {RECIPE_COLS} FROM recipe WHERE id = ?1"),
                [id],
                read_recipe,
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut st = self.db().prepare(
            "SELECT heading, qty, unit, name FROM ingredient WHERE recipe_id = ?1 ORDER BY pos, id",
        )?;
        r.ingredients = st
            .query_map([id], |row| {
                Ok(IngredientRow {
                    heading: row.get::<_, i64>(0)? != 0,
                    qty: row.get(1)?,
                    unit: row.get(2)?,
                    name: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut st = self
            .db()
            .prepare("SELECT text FROM step WHERE recipe_id = ?1 ORDER BY pos, id")?;
        r.method = st
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(r))
    }

    /// Keep a recipe's ingredients and steps, in place of what it had.
    fn save_rows(&self, id: Id, r: &Recipe) -> Result<()> {
        let db = self.db();
        db.execute("DELETE FROM ingredient WHERE recipe_id = ?1", [id])?;
        db.execute("DELETE FROM step WHERE recipe_id = ?1", [id])?;
        let mut st = db.prepare(
            "INSERT INTO ingredient (recipe_id, pos, heading, qty, unit, name) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (pos, row) in r.ingredients.iter().filter(|r| !r.is_empty()).enumerate() {
            let (qty, unit) = if row.heading {
                ("", "")
            } else {
                (row.qty.trim(), row.unit.trim())
            };
            st.execute(params![
                id,
                pos as i64,
                row.heading as i64,
                qty,
                unit,
                row.name.trim()
            ])?;
        }
        let mut st = db.prepare("INSERT INTO step (recipe_id, pos, text) VALUES (?1, ?2, ?3)")?;
        for (pos, text) in r.steps().iter().enumerate() {
            st.execute(params![id, pos as i64, text])?;
        }
        Ok(())
    }

    /// Save a recipe: a new one (id 0) is added and gets its id.
    pub fn save_recipe(&self, r: &Recipe, today: Date) -> Result<Id> {
        let name = r.name.trim();
        if name.is_empty() {
            return Err(Error::Other("A recipe needs a name.".into()));
        }
        if r.id == 0 {
            self.db().execute(
                "INSERT INTO recipe (name, chapter_id, description, prep_min, cook_min, serves, rating, source, favourite, changed, added, index_no, kcal, kj, microwave, notes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    name,
                    r.chapter,
                    r.description.trim(),
                    r.prep_min,
                    r.cook_min,
                    r.serves.filter(|s| *s > 0),
                    r.rating.min(5) as i64,
                    r.source.trim(),
                    r.favourite as i64,
                    today.to_string(),
                    r.added.min(today).to_string(),
                    r.index_no.trim(),
                    r.kcal,
                    r.kj,
                    r.microwave.trim(),
                    r.notes.trim(),
                ],
            )?;
            let id = self.db().last_insert_rowid();
            self.save_rows(id, r)?;
            Ok(id)
        } else {
            let n = self.db().execute(
                "UPDATE recipe SET name = ?1, chapter_id = ?2, description = ?3, prep_min = ?4, cook_min = ?5, serves = ?6, rating = ?7, source = ?8, favourite = ?9, changed = ?10,
                     index_no = ?12, kcal = ?13, kj = ?14, microwave = ?15, notes = ?16
                 WHERE id = ?11",
                params![
                    name,
                    r.chapter,
                    r.description.trim(),
                    r.prep_min,
                    r.cook_min,
                    r.serves.filter(|s| *s > 0),
                    r.rating.min(5) as i64,
                    r.source.trim(),
                    r.favourite as i64,
                    today.to_string(),
                    r.id,
                    r.index_no.trim(),
                    r.kcal,
                    r.kj,
                    r.microwave.trim(),
                    r.notes.trim(),
                ],
            )?;
            if n == 0 {
                return Err(Error::Other(
                    "That recipe isn't in the cookbook any more.".into(),
                ));
            }
            self.save_rows(r.id, r)?;
            Ok(r.id)
        }
    }

    pub fn set_favourite(&self, id: Id, on: bool) -> Result<()> {
        self.db().execute(
            "UPDATE recipe SET favourite = ?1 WHERE id = ?2",
            params![on as i64, id],
        )?;
        Ok(())
    }

    pub fn set_rating(&self, id: Id, rating: u8) -> Result<()> {
        self.db().execute(
            "UPDATE recipe SET rating = ?1 WHERE id = ?2",
            params![rating.min(5) as i64, id],
        )?;
        Ok(())
    }

    /// Remove a recipe with its pictures, notes and the days it was made.
    pub fn delete_recipe(&self, id: Id) -> Result<()> {
        self.db()
            .execute("DELETE FROM recipe WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Add new recipes, such as from an import, and give back their ids
    /// in the same order.
    pub fn add_recipes(&self, recipes: &[Recipe], today: Date) -> Result<Vec<Id>> {
        let db = self.db();
        db.execute_batch("SAVEPOINT add_recipes")?;
        let mut ids = Vec::with_capacity(recipes.len());
        for r in recipes {
            let mut r = r.clone();
            r.id = 0;
            match self.save_recipe(&r, today) {
                Ok(id) => ids.push(id),
                Err(e) => {
                    db.execute_batch("ROLLBACK TO add_recipes; RELEASE add_recipes")?;
                    return Err(e);
                }
            }
        }
        db.execute_batch("RELEASE add_recipes")?;
        Ok(ids)
    }

    /// Remove several recipes, as when an import is taken back.
    pub fn delete_recipes(&self, ids: &[Id]) -> Result<()> {
        for id in ids {
            self.delete_recipe(*id)?;
        }
        Ok(())
    }

    /// Every recipe, for the list.
    pub fn summaries(&self) -> Result<Vec<Summary>> {
        let mut st = self.db().prepare(
            "SELECT r.id, r.name, r.chapter_id, r.prep_min, r.cook_min, r.rating, r.favourite, r.added,
                    (SELECT COUNT(*) FROM cooked c WHERE c.recipe_id = r.id),
                    (SELECT MAX(day) FROM cooked c WHERE c.recipe_id = r.id),
                    (SELECT p.id FROM picture p WHERE p.recipe_id = r.id ORDER BY p.pos, p.id LIMIT 1),
                    (SELECT GROUP_CONCAT(collection_id) FROM recipe_collection rc WHERE rc.recipe_id = r.id),
                    r.description,
                    (SELECT GROUP_CONCAT(qty || ' ' || unit || ' ' || name, char(10)) FROM ingredient i WHERE i.recipe_id = r.id),
                    r.source, r.index_no, r.notes
             FROM recipe r",
        )?;
        let rows = st.query_map([], |r| {
            let name: String = r.get(1)?;
            let added: String = r.get(7)?;
            let last: Option<String> = r.get(9)?;
            let cols: Option<String> = r.get(11)?;
            let description: String = r.get(12)?;
            let ingredients: String = r.get::<_, Option<String>>(13)?.unwrap_or_default();
            let source: String = r.get(14)?;
            let index_no: String = r.get(15)?;
            let notes: String = r.get(16)?;
            Ok(Summary {
                id: r.get(0)?,
                search: format!(
                    "{name}\n{description}\n{ingredients}\n{source}\n{notes}\nno. {index_no}"
                )
                .to_lowercase(),
                index_no,
                name,
                chapter: r.get(2)?,
                total_min: total(r.get(3)?, r.get(4)?),
                rating: r.get::<_, i64>(5)?.clamp(0, 5) as u8,
                favourite: r.get::<_, i64>(6)? != 0,
                added: date(&added),
                cooked: r.get::<_, i64>(8)? as u32,
                last_cooked: last.map(|d| date(&d)),
                picture: r.get(10)?,
                collections: cols
                    .map(|c| c.split(',').filter_map(|s| s.parse().ok()).collect())
                    .unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ------------------------------------------------------------ made it

    /// How many times a recipe was made, and when last.
    pub fn cooked(&self, recipe: Id) -> Result<(u32, Option<Date>)> {
        Ok(self.db().query_row(
            "SELECT COUNT(*), MAX(day) FROM cooked WHERE recipe_id = ?1",
            [recipe],
            |r| {
                let last: Option<String> = r.get(1)?;
                Ok((r.get::<_, i64>(0)? as u32, last.map(|d| date(&d))))
            },
        )?)
    }

    pub fn mark_cooked(&self, recipe: Id, day: Date) -> Result<()> {
        self.db().execute(
            "INSERT INTO cooked (recipe_id, day) VALUES (?1, ?2)",
            params![recipe, day.to_string()],
        )?;
        Ok(())
    }

    /// Take back the last time it was marked as made on `day`.
    pub fn unmark_cooked(&self, recipe: Id, day: Date) -> Result<()> {
        self.db().execute(
            "DELETE FROM cooked WHERE id = (SELECT MAX(id) FROM cooked WHERE recipe_id = ?1 AND day = ?2)",
            params![recipe, day.to_string()],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------ notes

    /// A recipe's notes, newest first.
    pub fn notes(&self, recipe: Id) -> Result<Vec<Note>> {
        let mut st = self.db().prepare(
            "SELECT id, day, text FROM note WHERE recipe_id = ?1 ORDER BY day DESC, id DESC",
        )?;
        let rows = st.query_map([recipe], |r| {
            let day: String = r.get(1)?;
            Ok(Note {
                id: r.get(0)?,
                day: date(&day),
                text: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_note(&self, recipe: Id, day: Date, text: &str) -> Result<Id> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Other("The note is empty.".into()));
        }
        self.db().execute(
            "INSERT INTO note (recipe_id, day, text) VALUES (?1, ?2, ?3)",
            params![recipe, day.to_string(), text],
        )?;
        Ok(self.db().last_insert_rowid())
    }

    pub fn delete_note(&self, id: Id) -> Result<()> {
        self.db().execute("DELETE FROM note WHERE id = ?1", [id])?;
        Ok(())
    }

    // ------------------------------------------------------------ pictures

    /// A recipe's pictures in order; the first is the main one.
    pub fn pictures(&self, recipe: Id) -> Result<Vec<Id>> {
        let mut st = self
            .db()
            .prepare("SELECT id FROM picture WHERE recipe_id = ?1 ORDER BY pos, id")?;
        let rows = st.query_map([recipe], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A picture's JPEG, full size (`thumb` false) or small.
    pub fn picture_bytes(&self, id: Id, thumb: bool) -> Result<Option<Vec<u8>>> {
        let col = if thumb { "thumb" } else { "image" };
        Ok(self
            .db()
            .query_row(
                &format!("SELECT {col} FROM picture WHERE id = ?1"),
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Add a picture made by [`crate::picture::prepare`], last in order.
    pub fn add_picture(&self, recipe: Id, pic: &crate::picture::Prepared) -> Result<Id> {
        self.db().execute(
            "INSERT INTO picture (recipe_id, pos, image, thumb)
             VALUES (?1, (SELECT COALESCE(MAX(pos), -1) + 1 FROM picture WHERE recipe_id = ?1), ?2, ?3)",
            params![recipe, pic.image, pic.thumb],
        )?;
        Ok(self.db().last_insert_rowid())
    }

    pub fn delete_picture(&self, id: Id) -> Result<()> {
        self.db()
            .execute("DELETE FROM picture WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Put a recipe's pictures in this order.
    pub fn order_pictures(&mut self, ids: &[Id]) -> Result<()> {
        let tx = self.db_mut().transaction()?;
        for (pos, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE picture SET pos = ?1 WHERE id = ?2",
                params![pos as i64, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------ shopping

    pub fn shopping(&self) -> Result<Vec<ShoppingItem>> {
        let mut st = self
            .db()
            .prepare("SELECT id, text, recipe, ticked FROM shopping ORDER BY pos, id")?;
        let rows = st.query_map([], |r| {
            Ok(ShoppingItem {
                id: r.get(0)?,
                text: r.get(1)?,
                recipe: r.get(2)?,
                ticked: r.get::<_, i64>(3)? != 0,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Add something to the list by hand.
    pub fn add_shopping(&self, text: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        self.insert_shopping(text, "")
    }

    fn insert_shopping(&self, text: &str, recipe: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO shopping (pos, text, recipe) VALUES ((SELECT COALESCE(MAX(pos), -1) + 1 FROM shopping), ?1, ?2)",
            params![text, recipe],
        )?;
        Ok(())
    }

    /// Add a recipe's ingredients, made for `factor` times as many people.
    /// Something already on the list and not yet ticked, in the same unit,
    /// is added to rather than listed twice. Returns how many lines changed.
    pub fn add_recipe_to_shopping(&mut self, recipe: &Recipe, factor: f64) -> Result<usize> {
        let existing = self.shopping()?;
        let tx = self.db_mut().transaction()?;
        let mut n = 0;
        for ing in recipe.ingredient_list() {
            let Ingredient::Item {
                amount, unit, name, ..
            } = &ing
            else {
                continue;
            };
            let key = (qty::unit_key(unit), name_key(name));
            let same = existing.iter().find(|e| {
                !e.ticked
                    && match qty::parse_line(&e.text) {
                        Some(Ingredient::Item {
                            unit: u, name: nm, ..
                        }) => (qty::unit_key(&u), name_key(&nm)) == key,
                        _ => false,
                    }
            });
            let mut done = false;
            if let Some(e) = same {
                if let Some(Ingredient::Item {
                    amount: Some(had),
                    unit: u,
                    name: nm,
                    ..
                }) = qty::parse_line(&e.text)
                {
                    if let Some(add) = amount.map(|a| a.times(factor)) {
                        if had.hi.is_none() && add.hi.is_none() {
                            let sum = Amount {
                                lo: had.lo + add.lo,
                                hi: None,
                            };
                            let lead = [sum.text(&u), u.clone()]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" ");
                            let text = format!("{lead} {nm}");
                            let from = if e.recipe.split(", ").any(|r| r == recipe.name) {
                                e.recipe.clone()
                            } else if e.recipe.is_empty() {
                                recipe.name.clone()
                            } else {
                                format!("{}, {}", e.recipe, recipe.name)
                            };
                            tx.execute(
                                "UPDATE shopping SET text = ?1, recipe = ?2 WHERE id = ?3",
                                params![text, from, e.id],
                            )?;
                            done = true;
                        }
                    }
                }
            }
            if !done {
                tx.execute(
                    "INSERT INTO shopping (pos, text, recipe) VALUES ((SELECT COALESCE(MAX(pos), -1) + 1 FROM shopping), ?1, ?2)",
                    params![ing.line(factor), recipe.name],
                )?;
            }
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn tick_shopping(&self, id: Id, on: bool) -> Result<()> {
        self.db().execute(
            "UPDATE shopping SET ticked = ?1 WHERE id = ?2",
            params![on as i64, id],
        )?;
        Ok(())
    }

    pub fn delete_shopping(&self, id: Id) -> Result<()> {
        self.db()
            .execute("DELETE FROM shopping WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_ticked(&self) -> Result<usize> {
        Ok(self
            .db()
            .execute("DELETE FROM shopping WHERE ticked = 1", [])?)
    }

    pub fn clear_shopping(&self) -> Result<usize> {
        Ok(self.db().execute("DELETE FROM shopping", [])?)
    }
}

/// A thing to buy, for adding up: "Lemons" and "lemon" are the same.
fn name_key(name: &str) -> String {
    let n = name.trim().to_lowercase();
    if n.ends_with("oes") || n.ends_with("ches") || n.ends_with("shes") {
        n[..n.len() - 2].to_string()
    } else if n.ends_with('s') && !n.ends_with("ss") && n.len() > 3 {
        n[..n.len() - 1].to_string()
    } else {
        n
    }
}

fn clean_name(name: &str) -> Result<&str> {
    let n = name.trim();
    if n.is_empty() {
        Err(Error::Other("It needs a name.".into()))
    } else {
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: i8) -> Date {
        Date::constant(2026, 11, d)
    }

    fn traybake(book: &Book) -> Recipe {
        let mut r = Recipe::new(day(1));
        r.name = "Lemon chicken traybake".into();
        r.serves = Some(4);
        r.ingredients =
            qty::rows("8 chicken thighs\n600 g baby potatoes\n2 lemons\nSalt and pepper");
        r.method = steps("1. Heat the oven.\n\n2) Roast.\nServe.");
        r.id = book.save_recipe(&r, day(1)).unwrap();
        r
    }

    #[test]
    fn a_new_book_has_chapters_and_a_title() {
        let book = Book::new();
        assert_eq!(book.chapters().unwrap().len(), 8);
        assert_eq!(book.title(), "The Family Cookbook");
        book.set_title("  Our kitchen ").unwrap();
        assert_eq!(book.title(), "Our kitchen");
    }

    #[test]
    fn recipes_save_and_read_back() {
        let book = Book::new();
        let mut r = traybake(&book);
        assert!(r.id > 0);
        assert_eq!(book.recipe(r.id).unwrap().unwrap(), r);
        r.name = "Lemon chicken".into();
        r.rating = 9;
        book.save_recipe(&r, day(5)).unwrap();
        let back = book.recipe(r.id).unwrap().unwrap();
        assert_eq!(back.name, "Lemon chicken");
        assert_eq!(back.rating, 5);
        assert_eq!(back.added, day(1));
        assert_eq!(back.changed, day(5));
        assert_eq!(back.steps(), ["Heat the oven.", "Roast.", "Serve."]);
        let mut blank = Recipe::new(day(1));
        blank.name = "  ".into();
        assert!(book.save_recipe(&blank, day(1)).is_err());
    }

    #[test]
    fn deleting_a_recipe_takes_its_notes_pictures_and_days() {
        let book = Book::new();
        let r = traybake(&book);
        book.add_note(r.id, day(2), "Use drumsticks").unwrap();
        book.mark_cooked(r.id, day(2)).unwrap();
        let pic = crate::picture::Prepared {
            image: vec![1, 2, 3],
            thumb: vec![1],
        };
        book.add_picture(r.id, &pic).unwrap();
        let c = book.add_collection("Weeknights").unwrap();
        book.set_in_collection(r.id, c, true).unwrap();
        book.delete_recipe(r.id).unwrap();
        for t in ["note", "cooked", "picture", "recipe_collection"] {
            let n: i64 = book
                .db()
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{t}");
        }
    }

    #[test]
    fn summaries_count_days_and_collections() {
        let book = Book::new();
        let r = traybake(&book);
        book.mark_cooked(r.id, day(2)).unwrap();
        book.mark_cooked(r.id, day(9)).unwrap();
        book.mark_cooked(r.id, day(9)).unwrap();
        book.unmark_cooked(r.id, day(9)).unwrap();
        let a = book.add_collection("Weeknights").unwrap();
        let b = book.add_collection("Christmas").unwrap();
        book.set_in_collection(r.id, a, true).unwrap();
        book.set_in_collection(r.id, b, true).unwrap();
        book.set_in_collection(r.id, b, false).unwrap();
        let s = &book.summaries().unwrap()[0];
        assert_eq!(s.cooked, 2);
        assert_eq!(s.last_cooked, Some(day(9)));
        assert_eq!(s.collections, vec![a]);
        assert!(s.matches("POTATOES lemon"));
        assert!(!s.matches("potatoes leek"));
    }

    #[test]
    fn deleting_a_chapter_keeps_its_recipes() {
        let book = Book::new();
        let mut r = traybake(&book);
        let mains = book.chapters().unwrap()[2].id;
        r.chapter = Some(mains);
        book.save_recipe(&r, day(1)).unwrap();
        book.delete_chapter(mains).unwrap();
        assert_eq!(book.recipe(r.id).unwrap().unwrap().chapter, None);
    }

    #[test]
    fn chapters_move() {
        let mut book = Book::new();
        let ids: Vec<Id> = book.chapters().unwrap().iter().map(|c| c.id).collect();
        book.move_chapter(ids[1], -1).unwrap();
        let now: Vec<Id> = book.chapters().unwrap().iter().map(|c| c.id).collect();
        assert_eq!(&now[..2], &[ids[1], ids[0]]);
        book.move_chapter(ids[1], -1).unwrap();
        assert_eq!(book.chapters().unwrap()[0].id, ids[1]);
    }

    #[test]
    fn added_together_and_taken_back() {
        let book = Book::new();
        let mut a = Recipe::new(day(1));
        a.name = "Lemon slice".into();
        a.index_no = "12".into();
        a.kcal = Some(410);
        a.kj = Some(1716);
        a.microwave = "1100 watt: adjust the times".into();
        a.notes = "Keeps a week.".into();
        a.added = day(1);
        let mut b = Recipe::new(day(1));
        b.name = "Pumpkin soup".into();
        let ids = book.add_recipes(&[a, b], day(5)).unwrap();
        assert_eq!(ids.len(), 2);
        let back = book.recipe(ids[0]).unwrap().unwrap();
        assert_eq!(back.index_no, "12");
        assert_eq!((back.kcal, back.kj), (Some(410), Some(1716)));
        assert_eq!(back.microwave, "1100 watt: adjust the times");
        assert_eq!(back.notes, "Keeps a week.");
        assert_eq!(back.added, day(1));
        assert_eq!(back.changed, day(5));
        let s = book.summaries().unwrap();
        assert!(s.iter().any(|s| s.index_no == "12" && s.matches("no. 12")));
        // One without a name stops the lot.
        let bad = Recipe::new(day(1));
        let before = book.summaries().unwrap().len();
        assert!(book.add_recipes(&[back.clone(), bad], day(5)).is_err());
        assert_eq!(book.summaries().unwrap().len(), before);
        book.delete_recipes(&ids).unwrap();
        assert!(book
            .summaries()
            .unwrap()
            .iter()
            .all(|s| !ids.contains(&s.id)));
    }

    #[test]
    fn notes_newest_first() {
        let book = Book::new();
        let r = traybake(&book);
        book.add_note(r.id, day(2), "First").unwrap();
        book.add_note(r.id, day(8), "Second").unwrap();
        assert!(book.add_note(r.id, day(8), "  ").is_err());
        let n = book.notes(r.id).unwrap();
        assert_eq!(n[0].text, "Second");
        book.delete_note(n[0].id).unwrap();
        assert_eq!(book.notes(r.id).unwrap().len(), 1);
    }

    #[test]
    fn shopping_adds_up_the_same_thing() {
        let mut book = Book::new();
        let r = traybake(&book);
        let mut curry = Recipe::new(day(1));
        curry.name = "Green curry".into();
        curry.ingredients = qty::rows("1 lemon\n300 g baby potatoes\n1-2 chillies");
        curry.id = book.save_recipe(&curry, day(1)).unwrap();
        book.add_shopping("Milk").unwrap();
        book.add_recipe_to_shopping(&r, 1.5).unwrap();
        book.add_recipe_to_shopping(&curry, 1.0).unwrap();
        let list: Vec<(String, String)> = book
            .shopping()
            .unwrap()
            .into_iter()
            .map(|i| (i.text, i.recipe))
            .collect();
        assert_eq!(
            list,
            vec![
                ("Milk".to_string(), "".to_string()),
                ("12 chicken thighs".into(), "Lemon chicken traybake".into()),
                (
                    "1200 g baby potatoes".into(),
                    "Lemon chicken traybake, Green curry".into()
                ),
                (
                    "4 lemons".into(),
                    "Lemon chicken traybake, Green curry".into()
                ),
                ("Salt and pepper".into(), "Lemon chicken traybake".into()),
                ("1-2 chillies".into(), "Green curry".into()),
            ]
        );
        let id = book.shopping().unwrap()[0].id;
        book.tick_shopping(id, true).unwrap();
        assert_eq!(book.clear_ticked().unwrap(), 1);
        assert_eq!(book.clear_shopping().unwrap(), 5);
    }
}
