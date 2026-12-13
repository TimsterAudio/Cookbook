//! The tables in a cookbook file, and bringing older files up to date.

use rusqlite::Connection;

use crate::error::{Error, Result};

/// The file format. Goes up when the tables change; older files are
/// brought up to date when opened.
pub const VERSION: i64 = 3;

const TABLES: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE chapter (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    pos INTEGER NOT NULL
);
CREATE TABLE collection (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);
CREATE TABLE recipe (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    chapter_id INTEGER REFERENCES chapter(id) ON DELETE SET NULL,
    description TEXT NOT NULL DEFAULT '',
    prep_min INTEGER,
    cook_min INTEGER,
    serves INTEGER,
    rating INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL DEFAULT '',
    favourite INTEGER NOT NULL DEFAULT 0,
    added TEXT NOT NULL,
    changed TEXT NOT NULL,
    index_no TEXT NOT NULL DEFAULT '',
    kcal INTEGER,
    kj INTEGER,
    microwave TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT ''
);
CREATE TABLE ingredient (
    id INTEGER PRIMARY KEY,
    recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
    pos INTEGER NOT NULL,
    heading INTEGER NOT NULL DEFAULT 0,
    qty TEXT NOT NULL DEFAULT '',
    unit TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT ''
);
CREATE TABLE step (
    id INTEGER PRIMARY KEY,
    recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
    pos INTEGER NOT NULL,
    text TEXT NOT NULL
);
CREATE TABLE recipe_collection (
    recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
    collection_id INTEGER NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
    PRIMARY KEY (recipe_id, collection_id)
);
CREATE TABLE note (
    id INTEGER PRIMARY KEY,
    recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    text TEXT NOT NULL
);
CREATE TABLE cooked (
    id INTEGER PRIMARY KEY,
    recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
    day TEXT NOT NULL
);
CREATE TABLE picture (
    id INTEGER PRIMARY KEY,
    recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
    pos INTEGER NOT NULL,
    image BLOB NOT NULL,
    thumb BLOB NOT NULL
);
CREATE TABLE shopping (
    id INTEGER PRIMARY KEY,
    pos INTEGER NOT NULL,
    text TEXT NOT NULL,
    recipe TEXT NOT NULL DEFAULT '',
    ticked INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX ingredient_recipe ON ingredient(recipe_id, pos);
CREATE INDEX step_recipe ON step(recipe_id, pos);
CREATE INDEX note_recipe ON note(recipe_id);
CREATE INDEX cooked_recipe ON cooked(recipe_id);
CREATE INDEX picture_recipe ON picture(recipe_id, pos);
";

/// The chapters a new cookbook starts with.
pub const CHAPTERS: [&str; 8] = [
    "Breakfast",
    "Soups",
    "Mains",
    "Sides and salads",
    "Baking",
    "Desserts",
    "Drinks",
    "Preserves and sauces",
];

/// Make the tables in an empty database, with the starting chapters.
pub fn create(db: &Connection) -> Result<()> {
    db.execute_batch(TABLES)?;
    db.execute(
        "INSERT INTO meta (key, value) VALUES ('version', ?1), ('title', 'The Family Cookbook')",
        [VERSION.to_string()],
    )?;
    for (i, c) in CHAPTERS.iter().enumerate() {
        db.execute(
            "INSERT INTO chapter (name, pos) VALUES (?1, ?2)",
            rusqlite::params![c, i as i64],
        )?;
    }
    Ok(())
}

/// Bring an opened file up to date, or say it's too new to open.
pub fn upgrade(db: &Connection) -> Result<()> {
    let v: i64 = db.query_row(
        "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'version'",
        [],
        |r| r.get(0),
    )?;
    if v > VERSION {
        return Err(Error::TooNew(v));
    }
    if v < 2 {
        to_2(db)?;
    }
    if v < 3 {
        to_3(db)?;
    }
    Ok(())
}

/// Version 2: ingredients and steps in their own tables, a row each, in
/// place of lines of text in the recipe.
fn to_2(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE ingredient (
            id INTEGER PRIMARY KEY,
            recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
            pos INTEGER NOT NULL,
            heading INTEGER NOT NULL DEFAULT 0,
            qty TEXT NOT NULL DEFAULT '',
            unit TEXT NOT NULL DEFAULT '',
            name TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE step (
            id INTEGER PRIMARY KEY,
            recipe_id INTEGER NOT NULL REFERENCES recipe(id) ON DELETE CASCADE,
            pos INTEGER NOT NULL,
            text TEXT NOT NULL
        );
        CREATE INDEX ingredient_recipe ON ingredient(recipe_id, pos);
        CREATE INDEX step_recipe ON step(recipe_id, pos);",
    )?;
    let old: Vec<(i64, String, String)> = db
        .prepare("SELECT id, ingredients, method FROM recipe")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, ingredients, method) in old {
        for (pos, row) in crate::qty::rows(&ingredients).iter().enumerate() {
            db.execute(
                "INSERT INTO ingredient (recipe_id, pos, heading, qty, unit, name) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![id, pos as i64, row.heading as i64, row.qty, row.unit, row.name],
            )?;
        }
        for (pos, text) in crate::model::steps(&method).iter().enumerate() {
            db.execute(
                "INSERT INTO step (recipe_id, pos, text) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, pos as i64, text],
            )?;
        }
    }
    db.execute_batch(
        "ALTER TABLE recipe DROP COLUMN ingredients;
         ALTER TABLE recipe DROP COLUMN method;
         UPDATE meta SET value = '2' WHERE key = 'version';",
    )?;
    Ok(())
}

/// Version 3: the recipe's index number, calories and kilojoules a
/// serve, a microwave line and notes, as in the Word recipe template.
fn to_3(db: &Connection) -> Result<()> {
    db.execute_batch(
        "ALTER TABLE recipe ADD COLUMN index_no TEXT NOT NULL DEFAULT '';
         ALTER TABLE recipe ADD COLUMN kcal INTEGER;
         ALTER TABLE recipe ADD COLUMN kj INTEGER;
         ALTER TABLE recipe ADD COLUMN microwave TEXT NOT NULL DEFAULT '';
         ALTER TABLE recipe ADD COLUMN notes TEXT NOT NULL DEFAULT '';
         UPDATE meta SET value = '3' WHERE key = 'version';",
    )?;
    Ok(())
}

/// Settings for every connection, new or opened.
pub fn prepare(db: &Connection) -> Result<()> {
    db.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_1_lines_become_rows() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES ('version', '1');
             CREATE TABLE recipe (id INTEGER PRIMARY KEY, name TEXT NOT NULL,
                 ingredients TEXT NOT NULL DEFAULT '', method TEXT NOT NULL DEFAULT '');
             INSERT INTO recipe VALUES (1, 'Scones', 'For the dough:\n3 cups flour\n\n1 cup cream', '1. Mix.\n2. Bake.');",
        )
        .unwrap();
        upgrade(&db).unwrap();
        let rows: Vec<(i64, String, String, String)> = db
            .prepare("SELECT heading, qty, unit, name FROM ingredient ORDER BY pos")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            rows,
            [
                (1, "".into(), "".into(), "For the dough".into()),
                (0, "3".into(), "cups".into(), "flour".into()),
                (0, "1".into(), "cup".into(), "cream".into()),
            ]
        );
        let steps: Vec<String> = db
            .prepare("SELECT text FROM step ORDER BY pos")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(steps, ["Mix.", "Bake."]);
        let v: String = db
            .query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, VERSION.to_string());
        // The old columns are gone, and the new ones there.
        assert!(db.prepare("SELECT ingredients FROM recipe").is_err());
        let (no, notes): (String, String) = db
            .query_row("SELECT index_no, notes FROM recipe", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((no.as_str(), notes.as_str()), ("", ""));
    }
}
