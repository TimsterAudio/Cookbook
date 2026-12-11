//! The cookbook: one SQLite file in a folder the family chooses, often one
//! a second computer reaches over the network.
//!
//! The whole file is read into memory on opening and written back whole on
//! saving, to a temporary file renamed over the old one, so another computer
//! or a sync client never sees half a book and nothing is left beside it.
//!
//! Before saving, the file on disk is checked against what was read: if it
//! was saved elsewhere in between, the save stops and says so. While a book
//! is open, `Name.cookbook.lock` beside it says who has it open.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rusqlite::{Connection, MAIN_DB};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::schema;

pub const EXTENSION: &str = "cookbook";
/// A lock older than this is taken to be left over from a crash.
pub const LOCK_STALE_SECS: i64 = 12 * 60 * 60;
/// Backups kept: the newest ten, and the newest of each month for a year.
const KEEP_RECENT: usize = 10;
const KEEP_MONTHS: usize = 12;

pub struct Book {
    db: Connection,
    file: Option<BookFile>,
}

struct BookFile {
    path: PathBuf,
    seen: Seen,
}

/// What the file on disk looked like when last read or written here.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    len: u64,
    modified: Option<SystemTime>,
    hash: u64,
}

impl Book {
    /// A new book that isn't saved anywhere yet (tests and the sample).
    pub fn new() -> Book {
        let db = Connection::open_in_memory().expect("SQLite can always open in memory");
        schema::create(&db).expect("a new book's tables can be made");
        schema::prepare(&db).expect("a new book can be prepared");
        Book::from_db(db)
    }

    fn from_db(db: Connection) -> Book {
        Book { db, file: None }
    }

    /// Make a new book at `path` and save it there straight away.
    pub fn create(path: &Path) -> Result<Book> {
        if path.exists() {
            return Err(Error::Io(
                path.into(),
                std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a file is already there"),
            ));
        }
        let mut book = Book::new();
        book.file = Some(BookFile {
            path: path.into(),
            seen: Seen {
                len: 0,
                modified: None,
                hash: 0,
            },
        });
        book.write()?;
        Ok(book)
    }

    /// Open the cookbook at `path`.
    pub fn open(path: &Path) -> Result<Book> {
        let bytes = fs::read(path).map_err(|e| Error::Io(path.into(), e))?;
        let db = read_db(path, &bytes)?;
        let mut book = Book::from_db(db);
        book.file = Some(BookFile {
            path: path.into(),
            seen: seen(path, &bytes),
        });
        Ok(book)
    }

    pub fn db(&self) -> &Connection {
        &self.db
    }

    pub fn db_mut(&mut self) -> &mut Connection {
        &mut self.db
    }

    pub fn path(&self) -> Option<&Path> {
        self.file.as_ref().map(|f| f.path.as_path())
    }

    /// Has the file been saved somewhere else since it was read or written
    /// here? Cheap when nothing changed: only the size and time are checked.
    pub fn changed_on_disk(&self) -> bool {
        let Some(f) = &self.file else { return false };
        let meta = match fs::metadata(&f.path) {
            Ok(m) => m,
            Err(_) => return true,
        };
        if meta.len() == f.seen.len && meta.modified().ok() == f.seen.modified {
            return false;
        }
        match fs::read(&f.path) {
            Ok(bytes) => fingerprint(&bytes) != f.seen.hash,
            Err(_) => true,
        }
    }

    /// Save, unless the book was saved elsewhere first (`Error::Changed`).
    pub fn save(&mut self) -> Result<()> {
        if self.changed_on_disk() {
            return Err(Error::Changed);
        }
        self.write()
    }

    /// Save over whatever is on disk.
    pub fn overwrite(&mut self) -> Result<()> {
        self.write()
    }

    /// Read the book again from disk, dropping anything unsaved here.
    pub fn reload(&mut self) -> Result<()> {
        let Some(f) = &self.file else { return Ok(()) };
        let path = f.path.clone();
        let bytes = fs::read(&path).map_err(|e| Error::Io(path.clone(), e))?;
        self.db = read_db(&path, &bytes)?;
        self.file = Some(BookFile {
            seen: seen(&path, &bytes),
            path,
        });
        Ok(())
    }

    /// Write this book to another file (a copy kept
    /// when two computers' changes clash). The book stays where it is.
    pub fn save_copy(&self, path: &Path) -> Result<()> {
        write_atomic(path, &self.bytes()?)
    }

    /// The whole book as it would be written to disk.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        Ok(self.db.serialize(MAIN_DB)?.to_vec())
    }

    fn write(&mut self) -> Result<()> {
        let bytes = self.bytes()?;
        let Some(f) = &mut self.file else {
            return Ok(());
        };
        write_atomic(&f.path, &bytes)?;
        f.seen = seen(&f.path, &bytes);
        Ok(())
    }

    /// Give this unsaved book a file (the sample, saved as a copy).
    pub fn save_as(&mut self, path: &Path) -> Result<()> {
        self.file = Some(BookFile {
            path: path.into(),
            seen: Seen {
                len: 0,
                modified: None,
                hash: 0,
            },
        });
        self.write()
    }

    /// Copy the book as it is on disk into `dir`,
    /// named with the time, then thin out old backups. `stamp` is
    /// "2026-10-28 093012".
    pub fn backup(&self, dir: &Path, stamp: &str) -> Result<PathBuf> {
        let Some(f) = &self.file else {
            return Err(Error::Other("This cookbook isn't saved yet.".into()));
        };
        let stem = stem(&f.path);
        fs::create_dir_all(dir).map_err(|e| Error::Io(dir.into(), e))?;
        let to = dir.join(format!("{stem} {stamp}.{EXTENSION}"));
        fs::copy(&f.path, &to).map_err(|e| Error::Io(to.clone(), e))?;
        prune_backups(dir, &stem);
        Ok(to)
    }

    /// The folder backups go in when Settings doesn't say otherwise.
    pub fn default_backup_dir(&self) -> Option<PathBuf> {
        self.path()
            .and_then(Path::parent)
            .map(|d| d.join("Backups"))
    }

    fn lock_path(&self) -> Option<PathBuf> {
        let p = self.path()?;
        let mut name = p.file_name()?.to_os_string();
        name.push(".lock");
        Some(p.with_file_name(name))
    }

    /// Who else has this book open, if anyone (and the lock isn't stale).
    pub fn open_elsewhere(&self, me: &str, now_secs: i64) -> Option<Lock> {
        let bytes = fs::read(self.lock_path()?).ok()?;
        let lock: Lock = serde_json::from_slice(&bytes).ok()?;
        (lock.who != me && now_secs - lock.since < LOCK_STALE_SECS).then_some(lock)
    }

    /// Say this book is open here. Best effort: a lock that can't be
    /// written only means nobody else is warned.
    pub fn take_lock(&self, me: &str, now_secs: i64) {
        let Some(p) = self.lock_path() else { return };
        let lock = Lock {
            who: me.into(),
            since: now_secs,
        };
        let _ = write_atomic(&p, &serde_json::to_vec(&lock).unwrap_or_default());
    }

    /// Remove our lock, if it's still ours.
    pub fn release_lock(&self, me: &str) {
        let Some(p) = self.lock_path() else { return };
        if let Ok(bytes) = fs::read(&p) {
            if serde_json::from_slice::<Lock>(&bytes).is_ok_and(|l| l.who == me) {
                let _ = fs::remove_file(p);
            }
        }
    }
}

impl Default for Book {
    fn default() -> Self {
        Book::new()
    }
}

/// Who has a book open ("tim on desktop"), and since when (seconds since 1970).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lock {
    pub who: String,
    pub since: i64,
}

const SQLITE_MAGIC: &[u8] = b"SQLite format 3\0";

fn read_db(path: &Path, bytes: &[u8]) -> Result<Connection> {
    if !bytes.starts_with(SQLITE_MAGIC) {
        return Err(Error::NotABook(path.into()));
    }
    let mut db = Connection::open_in_memory()?;
    db.deserialize_read_exact(MAIN_DB, bytes, bytes.len(), false)
        .map_err(|_| Error::NotABook(path.into()))?;
    schema::upgrade(&db).map_err(|e| match e {
        Error::TooNew(v) => Error::TooNew(v),
        _ => Error::NotABook(path.into()),
    })?;
    schema::prepare(&db)?;
    Ok(db)
}

fn seen(path: &Path, bytes: &[u8]) -> Seen {
    let meta = fs::metadata(path).ok();
    Seen {
        len: bytes.len() as u64,
        modified: meta.and_then(|m| m.modified().ok()),
        hash: fingerprint(bytes),
    }
}

/// A cheap fingerprint of a file's bytes (FNV-1a), to notice changes.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".saving");
    let tmp = path.with_file_name(tmp_name);
    let io = |e| Error::Io(path.into(), e);
    {
        let mut f = fs::File::create(&tmp).map_err(io)?;
        f.write_all(bytes).map_err(io)?;
        f.sync_all().map_err(io)?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        Error::Io(path.into(), e)
    })
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Cookbook")
        .to_string()
}

/// Keep the newest backups and one a month; remove the rest. Only files
/// named like this book's backups are touched.
fn prune_backups(dir: &Path, stem: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let prefix = format!("{stem} ");
    let suffix = format!(".{EXTENSION}");
    let mut stamps: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stamp = name.strip_prefix(&prefix)?.strip_suffix(&suffix)?;
            // "2026-10-28 093012"
            (stamp.len() == 17 && stamp.as_bytes()[4] == b'-')
                .then(|| (stamp.to_string(), e.path()))
        })
        .collect();
    stamps.sort_by(|a, b| b.0.cmp(&a.0));
    let mut months_kept: Vec<String> = Vec::new();
    for (i, (stamp, path)) in stamps.iter().enumerate() {
        let month = stamp[..7].to_string();
        let keep =
            i < KEEP_RECENT || (!months_kept.contains(&month) && months_kept.len() < KEEP_MONTHS);
        if !months_kept.contains(&month) {
            months_kept.push(month);
        }
        if !keep {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cookbook-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn title(book: &Book) -> String {
        book.db()
            .query_row("SELECT value FROM meta WHERE key = 'title'", [], |r| {
                r.get(0)
            })
            .unwrap()
    }

    fn set_title(book: &Book, t: &str) {
        book.db()
            .execute("UPDATE meta SET value = ?1 WHERE key = 'title'", [t])
            .unwrap();
    }

    #[test]
    fn saves_and_opens_again() {
        let d = dir("save");
        let path = d.join("Family.cookbook");
        let mut book = Book::create(&path).unwrap();
        set_title(&book, "Our recipes");
        book.save().unwrap();
        let again = Book::open(&path).unwrap();
        assert_eq!(title(&again), "Our recipes");
        assert!(!d.join("Family.cookbook.saving").exists());
    }

    #[test]
    fn create_refuses_to_overwrite() {
        let d = dir("exists");
        let path = d.join("A.cookbook");
        fs::write(&path, b"something").unwrap();
        assert!(Book::create(&path).is_err());
    }

    #[test]
    fn a_change_saved_elsewhere_stops_the_save() {
        let d = dir("changed");
        let path = d.join("A.cookbook");
        let mut here = Book::create(&path).unwrap();
        let mut there = Book::open(&path).unwrap();
        set_title(&there, "There");
        there.save().unwrap();
        assert!(here.changed_on_disk());
        set_title(&here, "Here");
        assert!(matches!(here.save(), Err(Error::Changed)));
        here.reload().unwrap();
        assert_eq!(title(&here), "There");
    }

    #[test]
    fn not_a_cookbook() {
        let d = dir("not");
        let path = d.join("notes.cookbook");
        fs::write(&path, b"shopping: eggs").unwrap();
        assert!(matches!(Book::open(&path), Err(Error::NotABook(_))));
    }

    #[test]
    fn locks_say_who_has_it_open() {
        let d = dir("lock");
        let path = d.join("A.cookbook");
        let book = Book::create(&path).unwrap();
        book.take_lock("sam on laptop", 1_000);
        assert!(book.open_elsewhere("sam on laptop", 1_010).is_none());
        let other = book.open_elsewhere("alex on desktop", 1_010).unwrap();
        assert_eq!(other.who, "sam on laptop");
        assert!(book
            .open_elsewhere("alex on desktop", 1_000 + LOCK_STALE_SECS + 1)
            .is_none());
        book.release_lock("alex on desktop");
        assert!(book.open_elsewhere("alex on desktop", 1_010).is_some());
        book.release_lock("sam on laptop");
        assert!(book.open_elsewhere("alex on desktop", 1_010).is_none());
    }

    #[test]
    fn backups_are_thinned() {
        let d = dir("backup");
        let path = d.join("A.cookbook");
        let book = Book::create(&path).unwrap();
        let backups = d.join("Backups");
        for day in 1..=28 {
            book.backup(&backups, &format!("2026-01-{day:02} 120000"))
                .unwrap();
        }
        let n = fs::read_dir(&backups).unwrap().count();
        assert_eq!(n, KEEP_RECENT);
    }
}
