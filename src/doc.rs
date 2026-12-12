//! The open cookbook: saving a moment after each change, the lock that
//! says it's open here, and changes saved on another computer.
//!
//! Screens change the cookbook through [`Doc::change`], which marks it to
//! be saved and shows what went wrong if the change couldn't be made.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use cookbook_core::book::Lock;
use cookbook_core::{Book, Error};

/// How long after the last change to save.
const SAVE_AFTER: Duration = Duration::from_millis(1500);
/// How long to wait before trying again after a failed save.
const RETRY_AFTER: Duration = Duration::from_secs(10);
/// How often to look for changes saved elsewhere.
const CHECK_EVERY: Duration = Duration::from_secs(3);

pub enum SaveState {
    Saved(Instant),
    Unsaved,
    Failed(String, Instant),
}

pub struct Doc {
    pub book: Book,
    /// Goes up with every change, so screens know to read the book again.
    pub generation: u64,
    pub sample: bool,
    pub state: SaveState,
    last_edit: Instant,
    last_check: Instant,
    /// Saved elsewhere while there were unsaved changes here.
    pub conflict: bool,
    /// Who else had the cookbook open when it was opened here.
    pub elsewhere: Option<Lock>,
    /// Opened without taking the lock, to look only.
    pub read_only: bool,
    pub toast: Option<(String, Instant)>,
    pub me: String,
}

pub fn now_secs() -> i64 {
    jiff::Timestamp::now().as_second()
}

impl Doc {
    pub fn new(book: Book, sample: bool, me: String, read_only: bool) -> Doc {
        let elsewhere = if sample {
            None
        } else {
            book.open_elsewhere(&me, now_secs())
        };
        if !sample && !read_only {
            book.take_lock(&me, now_secs());
        }
        Doc {
            book,
            generation: 1,
            sample,
            state: SaveState::Saved(Instant::now()),
            last_edit: Instant::now(),
            last_check: Instant::now(),
            conflict: false,
            elsewhere,
            read_only,
            toast: None,
            me,
        }
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.book.path().map(|p| p.to_path_buf())
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    /// Make a change. If it fails, the reason is shown.
    pub fn change<R>(
        &mut self,
        what: &str,
        f: impl FnOnce(&mut Book) -> cookbook_core::Result<R>,
    ) -> Option<R> {
        if self.read_only {
            self.toast("This cookbook is open to look at only, so it can't be changed here.");
            return None;
        }
        match f(&mut self.book) {
            Ok(r) => {
                self.edited();
                Some(r)
            }
            Err(e) => {
                self.toast(format!("Couldn't {what}: {e}"));
                None
            }
        }
    }

    fn edited(&mut self) {
        self.generation += 1;
        self.last_edit = Instant::now();
        if !self.sample {
            self.state = SaveState::Unsaved;
        }
    }

    /// Save if it's time, and look for changes saved elsewhere. Call every
    /// frame. Returns how soon it wants to be called again.
    pub fn tick(&mut self) -> Option<Duration> {
        if self.sample || self.read_only || self.conflict {
            return None;
        }
        let due = match &self.state {
            SaveState::Unsaved => Some(self.last_edit + SAVE_AFTER),
            SaveState::Failed(_, at) => Some(*at + RETRY_AFTER),
            SaveState::Saved(_) => None,
        };
        if let Some(due) = due {
            if Instant::now() >= due {
                self.save();
            } else {
                return Some(due - Instant::now());
            }
        }
        if self.last_check.elapsed() >= CHECK_EVERY {
            self.last_check = Instant::now();
            if self.book.changed_on_disk() {
                if matches!(self.state, SaveState::Saved(_)) {
                    match self.book.reload() {
                        Ok(()) => {
                            self.generation += 1;
                            self.toast("Updated with changes saved on another computer");
                        }
                        Err(e) => self.state = SaveState::Failed(e.to_string(), Instant::now()),
                    }
                } else {
                    self.conflict = true;
                }
            }
        }
        Some(CHECK_EVERY)
    }

    /// Save now.
    pub fn save(&mut self) {
        if self.sample || self.read_only {
            return;
        }
        match self.book.save() {
            Ok(()) => self.state = SaveState::Saved(Instant::now()),
            Err(Error::Changed) => self.conflict = true,
            Err(e) => self.state = SaveState::Failed(e.to_string(), Instant::now()),
        }
    }

    /// The clash: keep the other computer's cookbook, and save this one's
    /// beside it as a copy.
    pub fn take_theirs(&mut self) {
        let Some(path) = self.path() else { return };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Cookbook")
            .to_string();
        let mut n = 1;
        let copy = loop {
            let suffix = if n == 1 {
                String::new()
            } else {
                format!(" {n}")
            };
            let p = path.with_file_name(format!(
                "{stem} (copy from {}{suffix}).{}",
                self.me,
                cookbook_core::book::EXTENSION
            ));
            if !p.exists() {
                break p;
            }
            n += 1;
        };
        let kept = self.book.save_copy(&copy);
        match self.book.reload() {
            Ok(()) => {
                self.conflict = false;
                self.state = SaveState::Saved(Instant::now());
                self.generation += 1;
                match kept {
                    Ok(()) => self.toast(format!(
                        "Loaded the other computer's changes. Yours are in {}",
                        copy.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("a copy")
                    )),
                    Err(e) => self.toast(format!(
                        "Loaded the other computer's changes, but yours couldn't be kept: {e}"
                    )),
                }
            }
            Err(e) => self.state = SaveState::Failed(e.to_string(), Instant::now()),
        }
    }

    /// The clash: save this computer's cookbook over the other one's.
    pub fn keep_mine(&mut self) {
        match self.book.overwrite() {
            Ok(()) => {
                self.conflict = false;
                self.state = SaveState::Saved(Instant::now());
            }
            Err(e) => self.state = SaveState::Failed(e.to_string(), Instant::now()),
        }
    }

    /// Save anything unsaved and let go of the lock.
    pub fn close(&mut self) {
        if matches!(self.state, SaveState::Unsaved | SaveState::Failed(..)) && !self.conflict {
            self.save();
        }
        if !self.sample && !self.read_only {
            self.book.release_lock(&self.me);
        }
    }
}
