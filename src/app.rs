//! The window: the sidebar on the left (the cookbook's name, search,
//! chapters, collections, the shopping list and settings), and the current
//! screen beside it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cookbook_core::book::{Lock, EXTENSION};
use cookbook_core::model::Id;
use cookbook_core::{Book, Error};
use eframe::egui::{
    self, pos2, vec2, Align2, CornerRadius, CursorIcon, Frame, Margin, Rect, Sense, Stroke,
    ThemePreference,
};

use crate::doc::{now_secs, Doc, SaveState};
use crate::pictures::Pictures;
use crate::settings::{who_am_i, Settings, ThemeChoice};
use crate::theme::{self, Palette};
use crate::ui;
use crate::views::{self, Lookup};

const SIDE_W: f32 = 256.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Browse,
    Recipe(Id),
    /// A recipe being changed, or a new one (`None`).
    Edit(Option<Id>),
    Shopping,
    Imports,
    Settings,
}

/// Which recipes the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Favourites,
    Chapter(Id),
    Collection(Id),
}

/// Something a screen asks the app to do after drawing.
pub enum Action {
    Go(Route),
    Filter(Filter),
    NewBook,
    OpenBook,
    OpenPath(PathBuf),
    Sample,
    SaveCopy,
    CloseBook,
    BackupNow,
    ChooseBackupDir,
    /// Open this page in the browser to print: a file name and the page.
    Print(String, String),
}

/// What to open at startup.
pub enum Open {
    Sample,
    Path(PathBuf),
}

pub struct CookbookApp {
    pub settings: Settings,
    settings_path: Option<PathBuf>,
    doc: Option<Doc>,
    route: Route,
    filter: Filter,
    search: String,
    lookup: Lookup,
    pictures: Pictures,
    browse: views::browse::Browse,
    recipe: views::recipe::RecipeView,
    editor: Option<views::edit::Editor>,
    shopping: views::shopping::Shopping,
    imports: views::imports::Imports,
    settings_view: views::settings::SettingsView,
    /// A collection being named in the sidebar: which (`None` for a new
    /// one) and the name so far.
    naming: Option<(Kind, Option<Id>, String)>,
    /// A cookbook someone else has open, waiting for a choice.
    lock_prompt: Option<(Book, Lock)>,
    /// A message for the start screen, such as why a cookbook didn't open.
    message: Option<String>,
    me: String,
    /// A page being opened in the browser to print, and its file.
    printing: Option<(std::sync::mpsc::Receiver<Result<(), String>>, PathBuf)>,
    /// Files or folders to import once a cookbook is open (`--import`).
    pub import_paths: Vec<PathBuf>,
}

impl CookbookApp {
    pub fn new(
        cc: &eframe::CreationContext,
        settings: Settings,
        settings_path: Option<PathBuf>,
        open: Option<Open>,
    ) -> Self {
        theme::install(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, settings.theme);
        let mut app = CookbookApp {
            settings,
            settings_path,
            doc: None,
            route: Route::Browse,
            filter: Filter::All,
            search: String::new(),
            lookup: Lookup::default(),
            pictures: Pictures::default(),
            browse: Default::default(),
            recipe: Default::default(),
            editor: None,
            shopping: Default::default(),
            imports: Default::default(),
            settings_view: Default::default(),
            naming: None,
            lock_prompt: None,
            message: None,
            me: who_am_i(),
            printing: None,
            import_paths: Vec::new(),
        };
        match open {
            Some(Open::Sample) => app.open_sample(),
            Some(Open::Path(p)) => app.open_path(&p),
            None => {
                // Open the cookbook used last, if it's still there.
                if let Some(p) = app.settings.recent.first().cloned() {
                    if p.exists() {
                        app.open_path(&p);
                    }
                }
            }
        }
        app
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(self.settings_path.as_deref()) {
            if let Some(doc) = &mut self.doc {
                doc.toast(format!("Couldn't save Cookbook's settings: {e}"));
            }
        }
    }

    fn close_doc(&mut self) {
        if let Some(mut d) = self.doc.take() {
            d.close();
        }
        self.lookup = Lookup::default();
        self.pictures.clear();
        self.browse = Default::default();
        self.recipe = Default::default();
        self.editor = None;
        self.shopping = Default::default();
        self.route = Route::Browse;
        self.filter = Filter::All;
        self.search.clear();
    }

    fn set_doc(&mut self, doc: Doc) {
        self.close_doc();
        self.message = None;
        if let Some(p) = doc.path() {
            self.settings.remember(&p);
            self.save_settings();
        }
        self.doc = Some(doc);
    }

    fn open_sample(&mut self) {
        let book = cookbook_core::sample::book(views::today());
        let doc = Doc::new(book, true, self.me.clone(), false);
        self.set_doc(doc);
    }

    pub fn open_path(&mut self, path: &Path) {
        match Book::open(path) {
            Ok(book) => {
                if let Some(lock) = book.open_elsewhere(&self.me, now_secs()) {
                    self.close_doc();
                    self.lock_prompt = Some((book, lock));
                    return;
                }
                self.finish_open(book, false);
            }
            Err(e) => {
                if matches!(e, Error::Io(..)) {
                    self.settings.forget(path);
                    self.save_settings();
                }
                self.close_doc();
                self.message = Some(e.to_string());
            }
        }
    }

    /// Back up the cookbook as it was opened, then show it.
    fn finish_open(&mut self, book: Book, read_only: bool) {
        let mut doc = Doc::new(book, false, self.me.clone(), read_only);
        if !read_only {
            if let Err(e) = backup(&doc.book, &self.settings) {
                doc.toast(format!("Couldn't make a backup: {e}"));
            }
        }
        self.set_doc(doc);
    }

    fn new_book(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Make a new cookbook")
            .set_file_name(format!("Family recipes.{EXTENSION}"))
            .add_filter("Cookbook", &[EXTENSION])
            .save_file()
        else {
            return;
        };
        let path = with_extension(path);
        match Book::create(&path) {
            Ok(book) => {
                let doc = Doc::new(book, false, self.me.clone(), false);
                self.set_doc(doc);
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open a cookbook")
            .add_filter("Cookbook", &[EXTENSION])
            .pick_file()
        {
            self.open_path(&path);
        }
    }

    fn save_copy(&mut self) {
        let Some(doc) = &mut self.doc else { return };
        let Some(path) = rfd::FileDialog::new()
            .set_title(if doc.sample {
                "Save the sample as a cookbook"
            } else {
                "Save a copy"
            })
            .set_file_name(format!("Family recipes.{EXTENSION}"))
            .add_filter("Cookbook", &[EXTENSION])
            .save_file()
        else {
            return;
        };
        let path = with_extension(path);
        if doc.sample {
            let mut book = std::mem::take(&mut doc.book);
            match book.save_as(&path) {
                Ok(()) => {
                    let doc = Doc::new(book, false, self.me.clone(), false);
                    self.set_doc(doc);
                }
                Err(e) => {
                    doc.book = book;
                    doc.toast(e.to_string());
                }
            }
        } else {
            match doc.book.save_copy(&path) {
                Ok(()) => doc.toast(format!("Saved a copy as {}", path.display())),
                Err(e) => doc.toast(e.to_string()),
            }
        }
    }

    fn do_action(&mut self, a: Action) {
        match a {
            Action::Go(r) => self.go(r),
            Action::Filter(f) => {
                self.filter = f;
                self.go(Route::Browse);
            }
            Action::NewBook => self.new_book(),
            Action::OpenBook => self.open_dialog(),
            Action::OpenPath(p) => self.open_path(&p),
            Action::Sample => self.open_sample(),
            Action::SaveCopy => self.save_copy(),
            Action::CloseBook => self.close_doc(),
            Action::BackupNow => {
                if let Some(d) = &mut self.doc {
                    match backup(&d.book, &self.settings) {
                        Ok(p) => d.toast(format!("Backed up to {}", p.display())),
                        Err(e) => d.toast(format!("Couldn't make a backup: {e}")),
                    }
                }
            }
            Action::ChooseBackupDir => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Where should backups go?")
                    .pick_folder()
                {
                    self.settings.backup_dir = Some(dir);
                    self.save_settings();
                }
            }
            Action::Print(name, html) => match write_print(&name, &html) {
                Ok(path) => {
                    if let Some(d) = &mut self.doc {
                        d.toast("Opening the page in your web browser…");
                    }
                    self.printing = Some((crate::opener::open(&path), path));
                }
                Err(e) => {
                    if let Some(d) = &mut self.doc {
                        d.toast(format!("Couldn't make the page to print: {e}"));
                    }
                }
            },
        }
    }

    fn go(&mut self, r: Route) {
        if let Route::Edit(id) = r {
            if let Some(doc) = &self.doc {
                self.editor = Some(views::edit::Editor::new(doc, &self.lookup, id));
            }
        }
        if !matches!(r, Route::Edit(_)) {
            self.editor = None;
        }
        self.route = r;
    }

    // ------------------------------------------------------------ sidebar

    fn sidebar(&mut self, ui: &mut egui::Ui, height: f32) -> Vec<Action> {
        let p = Palette::of(ui.ctx());
        let mut actions = Vec::new();
        let top = ui.max_rect().top();
        let Some(doc) = &mut self.doc else {
            ui.add_space(28.0);
            ui.label(
                egui::RichText::new("Cookbook")
                    .font(theme::serif(26.0))
                    .color(p.ink),
            );
            return actions;
        };
        ui.add_space(24.0);
        let title = if doc.sample {
            "The Sample Cookbook".to_string()
        } else {
            self.lookup.title.clone()
        };
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(theme::serif(24.0))
                    .color(p.ink),
            )
            .wrap(),
        );
        ui.add_space(10.0);
        let before = self.search.clone();
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(egui::Id::new("search"))
                .hint_text(
                    egui::RichText::new("Search recipes or ingredients")
                        .color(theme::alpha(p.ink2, 0.8)),
                )
                .font(theme::body(14.0))
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(12, 8)),
        );
        if self.search != before && !matches!(self.route, Route::Browse) {
            actions.push(Action::Go(Route::Browse));
        }
        ui.add_space(12.0);

        let browsing = matches!(self.route, Route::Browse | Route::Recipe(_));
        let all = self.lookup.recipes.len();
        let favs = self.lookup.recipes.iter().filter(|r| r.favourite).count();
        egui::ScrollArea::vertical()
            .id_salt("side-scroll")
            .max_height((top + height - 160.0 - ui.cursor().top()).max(80.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let on = |f: Filter| browsing && self.filter == f;
                if side_row(ui, "All recipes", Some(all), on(Filter::All)).clicked() {
                    actions.push(Action::Filter(Filter::All));
                }
                if side_row(ui, "Favourites", Some(favs), on(Filter::Favourites)).clicked() {
                    actions.push(Action::Filter(Filter::Favourites));
                }
                ui.add_space(12.0);
                side_heading(ui, "Chapters");
                let mut done: Option<(Kind, Option<Id>, String)> = None;
                let mut delete: Option<(Kind, Id)> = None;
                for kind in [Kind::Chapter, Kind::Collection] {
                    if kind == Kind::Collection {
                        ui.add_space(12.0);
                        side_heading(ui, "Collections");
                    }
                    let items: Vec<(Id, String, usize, Filter)> = match kind {
                        Kind::Chapter => self
                            .lookup
                            .chapters
                            .iter()
                            .map(|c| {
                                let n = self
                                    .lookup
                                    .recipes
                                    .iter()
                                    .filter(|r| r.chapter == Some(c.id))
                                    .count();
                                (c.id, c.name.clone(), n, Filter::Chapter(c.id))
                            })
                            .collect(),
                        Kind::Collection => self
                            .lookup
                            .collections
                            .iter()
                            .map(|c| {
                                let n = self
                                    .lookup
                                    .recipes
                                    .iter()
                                    .filter(|r| r.collections.contains(&c.id))
                                    .count();
                                (c.id, c.name.clone(), n, Filter::Collection(c.id))
                            })
                            .collect(),
                    };
                    for (id, name, n, filter) in items {
                        if let Some((k, Some(nid), text)) = &mut self.naming {
                            if *k == kind && *nid == id {
                                if name_box(ui, text, &mut done, kind, Some(id)) {
                                    self.naming = None;
                                }
                                continue;
                            }
                        }
                        let r = side_row(ui, &name, Some(n), on(filter));
                        if r.clicked() {
                            actions.push(Action::Filter(filter));
                        }
                        r.context_menu(|ui| {
                            if ui.button("Rename").clicked() {
                                self.naming = Some((kind, Some(id), name.clone()));
                                ui.close();
                            }
                            let label = match kind {
                                Kind::Chapter => "Remove chapter",
                                Kind::Collection => "Delete collection",
                            };
                            if ui.button(label).clicked() {
                                delete = Some((kind, id));
                                ui.close();
                            }
                        });
                    }
                    match &mut self.naming {
                        Some((k, None, text)) if *k == kind => {
                            if name_box(ui, text, &mut done, kind, None) {
                                self.naming = None;
                            }
                        }
                        _ => {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.add_space(10.0);
                                let label = match kind {
                                    Kind::Chapter => "+ New chapter",
                                    Kind::Collection => "+ New collection",
                                };
                                if ui::link(ui, label).clicked() {
                                    self.naming = Some((kind, None, String::new()));
                                }
                            });
                        }
                    }
                }
                if let Some((kind, id, name)) = done {
                    let name = name.trim().to_string();
                    if !name.is_empty() {
                        match (kind, id) {
                            (Kind::Chapter, Some(id)) => {
                                doc.change("rename the chapter", |b| b.rename_chapter(id, &name));
                            }
                            (Kind::Collection, Some(id)) => {
                                doc.change("rename the collection", |b| {
                                    b.rename_collection(id, &name)
                                });
                            }
                            (Kind::Chapter, None) => {
                                if let Some(id) =
                                    doc.change("add the chapter", |b| b.add_chapter(&name))
                                {
                                    actions.push(Action::Filter(Filter::Chapter(id)));
                                }
                            }
                            (Kind::Collection, None) => {
                                if let Some(id) =
                                    doc.change("add the collection", |b| b.add_collection(&name))
                                {
                                    actions.push(Action::Filter(Filter::Collection(id)));
                                }
                            }
                        }
                    }
                    self.naming = None;
                }
                if let Some((kind, id)) = delete {
                    let (done, message, filter) = match kind {
                        Kind::Chapter => (
                            doc.change("remove the chapter", |b| b.delete_chapter(id)),
                            "Chapter removed. Its recipes are still in the cookbook, with no chapter.",
                            Filter::Chapter(id),
                        ),
                        Kind::Collection => (
                            doc.change("delete the collection", |b| b.delete_collection(id)),
                            "Collection deleted. Its recipes are still in the cookbook.",
                            Filter::Collection(id),
                        ),
                    };
                    if done.is_some() {
                        if self.filter == filter {
                            actions.push(Action::Filter(Filter::All));
                        }
                        doc.toast(message);
                    }
                }
            });

        // The shopping list and settings, at the bottom.
        let bottom = top + height;
        let mut y = bottom - 146.0;
        let rows = [
            (
                format!("Shopping list · {}", self.lookup.shopping_left),
                matches!(self.route, Route::Shopping),
                Route::Shopping,
            ),
            (
                views::imports::TITLE.to_string(),
                matches!(self.route, Route::Imports),
                Route::Imports,
            ),
            (
                "Settings".to_string(),
                matches!(self.route, Route::Settings),
                Route::Settings,
            ),
        ];
        for (label, on, route) in rows {
            let rect = Rect::from_min_size(
                pos2(ui.max_rect().left(), y),
                vec2(ui.max_rect().width(), 32.0),
            );
            let r = ui.interact(rect, ui.id().with(("side-bottom", &label)), Sense::click());
            paint_side_row(ui, rect, &label, None, on, r.hovered(), &p);
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                actions.push(Action::Go(route));
            }
            y += 34.0;
        }
        // Save status.
        let (dot, label, tip) = status_line(doc, &p);
        let at = pos2(ui.max_rect().left() + 12.0, bottom - 26.0);
        let resp = ui.interact(
            Rect::from_min_size(pos2(at.x - 4.0, at.y - 10.0), vec2(SIDE_W - 40.0, 20.0)),
            ui.id().with("status"),
            Sense::hover(),
        );
        ui.painter().circle_filled(at, 4.0, dot);
        ui.painter().text(
            at + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            theme::body(13.0),
            p.ink2,
        );
        if let Some(t) = tip {
            resp.on_hover_text(t);
        }
        actions
    }
}

fn side_heading(ui: &mut egui::Ui, text: &str) {
    let p = ui::pal(ui);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(text)
                .font(theme::serif_medium(16.0))
                .color(p.ink),
        );
    });
    ui.add_space(2.0);
}

fn side_row(ui: &mut egui::Ui, label: &str, count: Option<usize>, on: bool) -> egui::Response {
    let p = ui::pal(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    paint_side_row(ui, rect, label, count, on, r.hovered(), &p);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

fn paint_side_row(
    ui: &egui::Ui,
    rect: Rect,
    label: &str,
    count: Option<usize>,
    on: bool,
    hovered: bool,
    p: &Palette,
) {
    if on || hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            if on {
                p.tint
            } else {
                theme::mix(p.paper, p.tint, 0.5)
            },
        );
    }
    let font = if on {
        theme::semi(14.0)
    } else {
        theme::body(14.0)
    };
    let count_w = if count.is_some() { 40.0 } else { 0.0 };
    let galley = ui.painter().layout(
        label.to_string(),
        font,
        p.ink,
        rect.width() - 20.0 - count_w,
    );
    let galley = if galley.rows.len() > 1 {
        // Too long for one line: cut it short.
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_string(),
            if on {
                theme::semi(14.0)
            } else {
                theme::body(14.0)
            },
            p.ink,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 20.0 - count_w);
        ui.painter().layout_job(job)
    } else {
        galley
    };
    ui.painter().galley(
        pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.ink,
    );
    if let Some(n) = count {
        ui.painter().text(
            pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            n.to_string(),
            theme::body(13.0),
            p.ink2,
        );
    }
}

/// Chapters or collections, for naming one in the list on the left.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Chapter,
    Collection,
}

/// The box for naming a chapter or collection. Returns true when it's done
/// with (Enter keeps the name, anything else leaves it).
fn name_box(
    ui: &mut egui::Ui,
    name: &mut String,
    done: &mut Option<(Kind, Option<Id>, String)>,
    kind: Kind,
    id: Option<Id>,
) -> bool {
    let r = ui.add(
        egui::TextEdit::singleline(name)
            .id(egui::Id::new(("side-name", kind == Kind::Chapter, id)))
            .hint_text(match kind {
                Kind::Chapter => "Name, e.g. Soups",
                Kind::Collection => "Name, e.g. Christmas",
            })
            .font(theme::body(14.0))
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 6)),
    );
    if !r.has_focus() && !r.lost_focus() {
        r.request_focus();
    }
    if r.lost_focus() {
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            *done = Some((kind, id, name.clone()));
        }
        return true;
    }
    false
}

fn status_line(doc: &Doc, p: &Palette) -> (egui::Color32, String, Option<String>) {
    if doc.sample {
        return (p.ink2, "Sample: not saved".into(), None);
    }
    let where_ = doc.path().map(|p| p.display().to_string());
    if doc.read_only {
        return (p.warn, "Looking only".into(), where_);
    }
    if doc.conflict {
        return (p.heat, "Changed elsewhere".into(), where_);
    }
    match &doc.state {
        SaveState::Saved(at) => (p.ok, format!("Saved {}", ago(*at)), where_),
        SaveState::Unsaved => (p.warn, "Saving…".into(), where_),
        SaveState::Failed(e, _) => (p.heat, "Not saved".into(), Some(e.clone())),
    }
}

/// Back the cookbook up as it is on disk, into the folder Settings names.
fn backup(book: &Book, settings: &Settings) -> cookbook_core::Result<PathBuf> {
    let dir = settings
        .backup_dir
        .clone()
        .or_else(|| book.default_backup_dir())
        .ok_or_else(|| Error::Other("This cookbook isn't saved yet.".into()))?;
    let stamp = jiff::Zoned::now().strftime("%Y-%m-%d %H%M%S").to_string();
    book.backup(&dir, &stamp)
}

/// Write a page to print and open it in the web browser.
/// Write a page to print, and say where it went.
fn write_print(name: &str, html: &str) -> std::io::Result<PathBuf> {
    let dir = crate::opener::print_dir();
    std::fs::create_dir_all(&dir)?;
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = dir.join(format!("{}.html", safe.trim()));
    std::fs::write(&path, html)?;
    Ok(path)
}

fn since(secs: i64) -> String {
    jiff::Timestamp::from_second(secs)
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%-d %b at %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

fn ago(at: Instant) -> String {
    let s = at.elapsed().as_secs();
    match s {
        0..=9 => "just now".into(),
        10..=59 => format!("{s} s ago"),
        60..=3599 => format!("{} min ago", s / 60),
        _ => format!("{} h ago", s / 3600),
    }
}

fn with_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|e| e == EXTENSION) {
        path
    } else {
        let mut s = path.into_os_string();
        s.push(".");
        s.push(EXTENSION);
        PathBuf::from(s)
    }
}

pub fn apply_theme(ctx: &egui::Context, t: ThemeChoice) {
    ctx.set_theme(match t {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::Dark => ThemePreference::Dark,
    });
}

impl eframe::App for CookbookApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = Palette::of(&ctx);
        let wake = self.doc.as_mut().and_then(|d| d.tick());
        // How opening a page to print went.
        if let Some((rx, path)) = &self.printing {
            match rx.try_recv() {
                Ok(r) => {
                    let msg = match r {
                        Ok(()) => "Opened in your web browser to print".to_string(),
                        Err(why) => {
                            ctx.copy_text(path.display().to_string());
                            format!(
                                "Couldn't open a web browser ({why}). The page is saved as {}; open it in your browser to print. Its location is copied.",
                                path.display()
                            )
                        }
                    };
                    if let Some(d) = &mut self.doc {
                        d.toast(msg);
                    }
                    self.printing = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.printing = None,
            }
        }
        ctx.request_repaint_after(
            wake.unwrap_or(Duration::from_secs(1))
                .min(Duration::from_secs(1)),
        );
        if let Some(doc) = &self.doc {
            if self.lookup.generation != doc.generation {
                self.lookup = Lookup::read(&doc.book, doc.generation);
            }
            if !self.import_paths.is_empty() {
                let paths = std::mem::take(&mut self.import_paths);
                self.imports.begin(&ctx, &self.lookup, paths);
                self.go(Route::Imports);
            }
        }
        // A recipe that's gone (deleted, or changed elsewhere) closes.
        if let (Route::Recipe(id) | Route::Edit(Some(id)), true) = (self.route, self.doc.is_some())
        {
            if !self.lookup.recipes.iter().any(|r| r.id == id) {
                self.go(Route::Browse);
            }
        }
        let mut actions: Vec<Action> = Vec::new();

        for file in ctx.input(|i| i.raw.dropped_files.clone()) {
            let path = file.path().to_path_buf();
            if path.as_os_str().is_empty() {
                continue;
            }
            if path.extension().is_some_and(|e| e == EXTENSION) {
                actions.push(Action::OpenPath(path));
            } else if cookbook_core::picture::is_picture(&path) {
                match (&mut self.editor, &mut self.doc, self.route) {
                    (Some(ed), Some(doc), Route::Edit(_)) => ed.add_files(&ctx, doc, &[path]),
                    (_, Some(doc), Route::Recipe(id)) => {
                        views::edit::add_pictures_now(&ctx, doc, id, &[path]);
                    }
                    (_, Some(doc), _) => {
                        doc.toast("Open a recipe first, then drop its pictures on it.")
                    }
                    _ => {}
                }
            }
        }

        let screen = ctx.content_rect();
        egui::Panel::left("side")
            .exact_size(SIDE_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.paper)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ui, |ui| {
                actions.extend(self.sidebar(ui, screen.height()));
            });
        if self.doc.is_some() {
            ui.painter().line_segment(
                [pos2(SIDE_W - 0.5, 0.0), pos2(SIDE_W - 0.5, screen.bottom())],
                Stroke::new(1.0, p.line),
            );
        }

        let mut lock_answer = None;
        let mut settings_changed = false;
        egui::CentralPanel::no_frame()
            .frame(Frame::new().fill(p.paper))
            .show(ui, |ui| {
                if let Some(doc) = &mut self.doc {
                    banners(ui, doc);
                }
                let Some(doc) = &mut self.doc else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some((_, lock)) = &self.lock_prompt {
                                lock_answer = lock_prompt(ui, lock);
                            } else {
                                views::start::ui(
                                    ui,
                                    &self.settings,
                                    self.message.as_deref(),
                                    &mut actions,
                                );
                            }
                        });
                    return;
                };
                let route = self.route;
                egui::ScrollArea::vertical()
                    .id_salt(("main", format!("{route:?}")))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin {
                                left: 28,
                                right: 28,
                                top: 22,
                                bottom: 40,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                match route {
                                    Route::Browse => self.browse.ui(
                                        ui,
                                        doc,
                                        &self.lookup,
                                        &mut self.pictures,
                                        self.filter,
                                        &mut self.search,
                                        &mut actions,
                                    ),
                                    Route::Recipe(id) => self.recipe.ui(
                                        ui,
                                        doc,
                                        &self.lookup,
                                        &mut self.pictures,
                                        id,
                                        &mut actions,
                                    ),
                                    Route::Edit(_) => {
                                        if let Some(ed) = &mut self.editor {
                                            ed.ui(
                                                ui,
                                                doc,
                                                &self.lookup,
                                                &mut self.pictures,
                                                &mut actions,
                                            );
                                        }
                                    }
                                    Route::Shopping => {
                                        self.shopping.ui(ui, doc, &self.lookup, &mut actions)
                                    }
                                    Route::Imports => {
                                        self.imports.ui(ui, doc, &self.lookup, &mut actions)
                                    }
                                    Route::Settings => {
                                        if self.settings_view.ui(
                                            ui,
                                            &mut self.settings,
                                            doc,
                                            &self.lookup,
                                            &mut actions,
                                        ) {
                                            settings_changed = true;
                                        }
                                    }
                                }
                            });
                    });
                toasts(ui, doc);
            });

        if settings_changed {
            apply_theme(&ctx, self.settings.theme);
            self.save_settings();
        }
        if let Some(choice) = lock_answer {
            if let Some((book, _)) = self.lock_prompt.take() {
                match choice {
                    LockChoice::LookOnly => self.finish_open(book, true),
                    LockChoice::Anyway => self.finish_open(book, false),
                    LockChoice::Cancel => {}
                }
            }
        }
        for a in actions {
            self.do_action(a);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.close_doc();
    }
}

enum LockChoice {
    LookOnly,
    Anyway,
    Cancel,
}

fn lock_prompt(ui: &mut egui::Ui, lock: &Lock) -> Option<LockChoice> {
    let p = ui::pal(ui);
    let mut answer = None;
    ui.add_space(80.0);
    ui.vertical_centered(|ui| {
        ui.set_max_width(560.0);
        ui::page(ui, Margin::same(28), |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui::h1(ui, "This cookbook is open on another computer", 24.0);
            ui::para(
                ui,
                format!(
                    "{} has had it open since {}. Changing it in two places at once means choosing whose changes to keep later.",
                    lock.who,
                    since(lock.since)
                ),
                theme::body(15.0),
                p.ink2,
                520.0,
            );
            ui.horizontal(|ui| {
                if ui::button(ui, "Open to look only", ui::Btn::Primary).clicked() {
                    answer = Some(LockChoice::LookOnly);
                }
                if ui::button(ui, "Open anyway", ui::Btn::Secondary)
                    .on_hover_text("Take it over, if Cookbook there was closed without saying so")
                    .clicked()
                {
                    answer = Some(LockChoice::Anyway);
                }
                if ui::button(ui, "Cancel", ui::Btn::Secondary).clicked() {
                    answer = Some(LockChoice::Cancel);
                }
            });
        });
    });
    answer
}

/// Notices across the top: the sample, looking only, open elsewhere, a clash.
fn banners(ui: &mut egui::Ui, doc: &mut Doc) {
    let p = Palette::of(ui.ctx());
    let bar = |ui: &mut egui::Ui,
               color: egui::Color32,
               text: String,
               buttons: &[&str]|
     -> Option<usize> {
        let mut clicked = None;
        Frame::new()
            .fill(theme::mix(p.paper, color, 0.14))
            .inner_margin(Margin::symmetric(28, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(text)
                            .font(theme::body(14.0))
                            .color(p.ink),
                    );
                    for (i, b) in buttons.iter().enumerate() {
                        let kind = if i == 0 {
                            ui::Btn::Primary
                        } else {
                            ui::Btn::Secondary
                        };
                        if ui::button(ui, b, kind).clicked() {
                            clicked = Some(i);
                        }
                    }
                });
            });
        clicked
    };
    if doc.sample {
        bar(
            ui,
            p.accent,
            "This is a made-up cookbook to look around. Changes to it aren't saved.".into(),
            &[],
        );
    }
    if doc.read_only {
        bar(
            ui,
            p.warn,
            "Open to look only, because it's open on another computer. Nothing here can be changed.".into(),
            &[],
        );
    }
    if doc.conflict {
        let r = bar(
            ui,
            p.heat,
            "The cookbook was saved on another computer while you had changes here that weren't saved yet.".into(),
            &["Load theirs, keep mine as a copy", "Save mine over theirs"],
        );
        match r {
            Some(0) => doc.take_theirs(),
            Some(1) => doc.keep_mine(),
            _ => {}
        }
    } else if let Some(lock) = doc.elsewhere.clone() {
        if !doc.read_only {
            let r = bar(
                ui,
                p.warn,
                format!(
                    "{} has had this cookbook open since {}. If you both change it, Cookbook will ask whose changes to keep.",
                    lock.who,
                    since(lock.since)
                ),
                &["OK"],
            );
            if r == Some(0) {
                doc.elsewhere = None;
            }
        }
    }
}

/// The message at the bottom: "Added to the shopping list", and so on.
fn toasts(ui: &mut egui::Ui, doc: &mut Doc) {
    let p = Palette::of(ui.ctx());
    let rect = ui.max_rect();
    let Some((text, at)) = &doc.toast else { return };
    // Longer messages stay longer: 6 seconds, and more for reading.
    let stay = Duration::from_secs((6 + text.len() as u64 / 20).min(20));
    if at.elapsed() > stay {
        doc.toast = None;
        return;
    }
    let text = text.clone();
    egui::Area::new(egui::Id::new("toast"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0))
        .constrain_to(rect)
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(p.ink)
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_max_width(640.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(theme::body(14.0))
                                .color(p.paper),
                        )
                        .wrap(),
                    );
                });
        });
}
