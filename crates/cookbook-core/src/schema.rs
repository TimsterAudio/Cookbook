//! The tables in a cookbook file, and bringing older files up to date.

use rusqlite::Connection;

use crate::error::{Error, Result};

/// The file format. Goes up when the tables change; older files are
/// brought up to date when opened.
pub const VERSION: i64 = 1;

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
    ingredients TEXT NOT NULL DEFAULT '',
    method TEXT NOT NULL DEFAULT '',
    added TEXT NOT NULL,
    changed TEXT NOT NULL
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
    Ok(())
}

/// Settings for every connection, new or opened.
pub fn prepare(db: &Connection) -> Result<()> {
    db.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(())
}
