//! Phil's Imports: recipes from Word files written in the family's recipe
//! template, a few files or whole folders at once. Everything found is
//! listed to check first: what to bring in, and which chapter each goes
//! in. Nothing is added until Import is pressed, and an import can be
//! taken back.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use cookbook_core::import::{self, Draft};
use cookbook_core::model::Id;
use eframe::egui::{self, vec2, Margin};

use crate::app::{Action, Filter};
use crate::doc::Doc;
use crate::theme;
use crate::ui::{self, Btn};
use crate::views::{today, Lookup};

pub const TITLE: &str = "Phil's Imports";

const ROW_H: f32 = 34.0;
/// The columns other than the name: tick, number, chapter, serves, what it
/// has, and a flag.
const COLS: [f32; 6] = [24.0, 54.0, 176.0, 54.0, 150.0, 80.0];
const FIXED_W: f32 = COLS[0] + COLS[1] + COLS[2] + COLS[3] + COLS[4] + COLS[5];

/// One file found, and what became of it.
pub struct Found {
    /// The path from the folder chosen, to show.
    shown: String,
    result: Result<Draft, String>,
    take: bool,
    chapter: Option<Id>,
    /// Why it looks to be in the cookbook already.
    duplicate: Option<String>,
}

enum Msg {
    Total(usize),
    One(PathBuf, Box<Result<Draft, String>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    All,
    Ticked,
    Look,
    Failed,
}

#[derive(Default)]
enum Stage {
    #[default]
    Start,
    Reading {
        rx: Receiver<Msg>,
        total: Option<usize>,
        roots: Vec<PathBuf>,
    },
    Review,
    Done {
        ids: Vec<Id>,
        confirm_undo: bool,
    },
}

#[derive(Default)]
pub struct Imports {
    stage: Stage,
    found: Vec<Found>,
    show: Option<Show>,
    /// What's in the cookbook already, to spot recipes imported before.
    names: HashSet<String>,
    numbers: HashMap<String, String>,
    /// What's in this import so far, by number and by name: the file.
    batch: HashMap<String, String>,
}

impl Imports {
    /// Read the Word files in what was chosen, in the background.
    pub fn begin(&mut self, ctx: &egui::Context, lookup: &Lookup, chosen: Vec<PathBuf>) {
        if chosen.is_empty() {
            return;
        }
        self.found.clear();
        self.show = None;
        self.names = lookup
            .recipes
            .iter()
            .map(|r| r.name.trim().to_lowercase())
            .collect();
        self.numbers = lookup
            .recipes
            .iter()
            .filter(|r| !r.index_no.is_empty())
            .map(|r| (r.index_no.to_lowercase(), r.name.clone()))
            .collect();
        self.batch.clear();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let roots = chosen.clone();
        std::thread::spawn(move || {
            let files = import::find_files(&chosen);
            let _ = tx.send(Msg::Total(files.len()));
            let today = today();
            for f in files {
                let r = Box::new(import::read_file(&f, today));
                if tx.send(Msg::One(f, r)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            ctx.request_repaint();
        });
        self.stage = Stage::Reading {
            rx,
            total: None,
            roots,
        };
    }

    /// Take in what the reading thread has found so far.
    fn poll(&mut self, lookup: &Lookup) {
        let Stage::Reading { rx, total, roots } = &mut self.stage else {
            return;
        };
        let mut finished = false;
        loop {
            match rx.try_recv() {
                Ok(Msg::Total(n)) => *total = Some(n),
                Ok(Msg::One(path, result)) => {
                    let result = *result;
                    let shown = shown_path(&path, roots);
                    let folder = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .map(|f| f.to_string_lossy().into_owned());
                    let mut f = Found {
                        shown,
                        take: result.is_ok(),
                        chapter: None,
                        duplicate: None,
                        result,
                    };
                    if let Ok(d) = &f.result {
                        let r = &d.recipe;
                        f.chapter =
                            import::guess_chapter(&r.name, folder.as_deref(), &lookup.chapters);
                        let no = r.index_no.to_lowercase();
                        let name = r.name.trim().to_lowercase();
                        let by_no = (!no.is_empty()).then(|| format!("no. {no}"));
                        f.duplicate = if let Some(n) =
                            self.numbers.get(&no).filter(|_| !no.is_empty())
                        {
                            Some(format!(
                                "No. {} is already in the cookbook: {n}",
                                r.index_no
                            ))
                        } else if self.names.contains(&name) {
                            Some("A recipe with this name is already in the cookbook".into())
                        } else if let Some(file) = by_no.as_ref().and_then(|k| self.batch.get(k)) {
                            Some(format!("{file} has the same number, and is ticked"))
                        } else {
                            self.batch
                                .get(&name)
                                .map(|file| format!("{file} has the same name, and is ticked"))
                        };
                        if f.duplicate.is_some() {
                            f.take = false;
                        } else {
                            if let Some(k) = by_no {
                                self.batch.insert(k, f.shown.clone());
                            }
                            self.batch.insert(name, f.shown.clone());
                        }
                    }
                    self.found.push(f);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            self.stage = Stage::Review;
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: &mut Doc,
        lookup: &Lookup,
        actions: &mut Vec<Action>,
    ) {
        let p = ui::pal(ui);
        self.poll(lookup);
        ui.spacing_mut().item_spacing.y = 12.0;
        ui::h1(ui, TITLE, 34.0);

        match &mut self.stage {
            Stage::Start => {
                ui::para(
                    ui,
                    "Bring in recipes written in the Word recipe template, .doc or .docx: the number and name in the page header, the table of serves, times and ingredients, and the method underneath. Choose some files, or a folder to bring in everything in it and the folders inside it.",
                    theme::body(15.0),
                    p.ink2,
                    680.0,
                );
                ui::para(
                    ui,
                    "Nothing is added until you've looked over what was found, and the Word files are only read, never changed.",
                    theme::body(15.0),
                    p.ink2,
                    680.0,
                );
                ui.add_space(4.0);
                let mut chosen = Vec::new();
                ui.horizontal(|ui| {
                    if ui::button(ui, "Choose a folder…", Btn::Primary).clicked() {
                        if let Some(dir) = rfd::FileDialog::new()
                            .set_title("Choose the folder of recipes")
                            .pick_folder()
                        {
                            chosen.push(dir);
                        }
                    }
                    if ui::button(ui, "Choose files…", Btn::Secondary).clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .set_title("Choose recipes to import")
                            .add_filter("Word documents", &["doc", "docx", "DOC", "DOCX"])
                            .pick_files()
                        {
                            chosen.extend(files);
                        }
                    }
                });
                self.begin(ui.ctx(), lookup, chosen);
            }
            Stage::Reading { total, .. } => {
                let done = self.found.len();
                let text = match total {
                    None => "Looking for Word files…".to_string(),
                    Some(t) => format!("Reading {done} of {t}…"),
                };
                let frac = total.map(|t| done as f32 / t.max(1) as f32).unwrap_or(0.0);
                ui.add(egui::ProgressBar::new(frac).desired_width(420.0).text(text));
            }
            Stage::Review => self.review(ui, doc, lookup),
            Stage::Done { ids, confirm_undo } => {
                let n = ids.len();
                ui::para(
                    ui,
                    match n {
                        1 => "1 recipe was imported.".to_string(),
                        n => format!("{n} recipes were imported."),
                    },
                    theme::body(16.0),
                    p.ink,
                    680.0,
                );
                let mut again = false;
                let mut undo = false;
                ui.horizontal(|ui| {
                    if ui::button(ui, "See the recipes", Btn::Primary).clicked() {
                        actions.push(Action::Filter(Filter::All));
                    }
                    if ui::button(ui, "Import more", Btn::Secondary).clicked() {
                        again = true;
                    }
                    if !*confirm_undo && ui::button(ui, "Undo the import", Btn::Secondary).clicked()
                    {
                        *confirm_undo = true;
                    }
                });
                if *confirm_undo {
                    ui::para(
                        ui,
                        format!("This takes out the {n} imported recipes, with anything added to them since, such as notes and pictures."),
                        theme::body(15.0),
                        p.ink2,
                        680.0,
                    );
                    ui.horizontal(|ui| {
                        if ui::button(ui, "Take them out", Btn::Danger).clicked() {
                            undo = true;
                        }
                        if ui::button(ui, "Keep them", Btn::Secondary).clicked() {
                            *confirm_undo = false;
                        }
                    });
                }
                if undo {
                    let ids = ids.clone();
                    if doc
                        .change("undo the import", |b| b.delete_recipes(&ids))
                        .is_some()
                    {
                        doc.toast(format!(
                            "Took out the {} imported recipe{}",
                            ids.len(),
                            if ids.len() == 1 { "" } else { "s" }
                        ));
                        again = true;
                    }
                }
                if again {
                    self.stage = Stage::Start;
                    self.found.clear();
                }
            }
        }
    }

    fn review(&mut self, ui: &mut egui::Ui, doc: &mut Doc, lookup: &Lookup) {
        let p = ui::pal(ui);
        let failed = self.found.iter().filter(|f| f.result.is_err()).count();
        let read = self.found.len() - failed;
        let ticked = self.found.iter().filter(|f| f.take).count();
        let dups = self.found.iter().filter(|f| f.duplicate.is_some()).count();
        let look = self.found.iter().filter(|f| needs_look(f)).count();
        let no_chapter = self
            .found
            .iter()
            .filter(|f| f.take && f.chapter.is_none())
            .count();

        if self.found.is_empty() {
            ui::para(
                ui,
                "No Word files were found there. Phil's Imports reads .doc and .docx files.",
                theme::body(15.0),
                p.ink2,
                680.0,
            );
            if ui::button(ui, "Choose again", Btn::Secondary).clicked() {
                self.stage = Stage::Start;
            }
            return;
        }

        let mut lines = vec![format!(
            "{} file{} read: {read} recipe{} found",
            self.found.len(),
            plural(self.found.len()),
            plural(read)
        )];
        if dups > 0 {
            lines.push(format!(
                "{dups} look{} to be in the cookbook already or twice, so not ticked",
                if dups == 1 { "s" } else { "" }
            ));
        }
        if failed > 0 {
            lines.push(format!("{failed} couldn't be read"));
        }
        ui::para(ui, lines.join(", ") + ".", theme::body(15.0), p.ink2, 900.0);
        if no_chapter > 0 {
            ui::small(
                ui,
                format!(
                    "{no_chapter} ticked recipe{} had no clear chapter; choose one below, or leave them for later.",
                    plural(no_chapter)
                ),
                p.ink2,
            );
        }

        // Import, start again, and a chapter for everything ticked.
        let mut import_now = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let label = match ticked {
                0 => "Nothing ticked to import".to_string(),
                1 => "Import 1 recipe".to_string(),
                n => format!("Import {n} recipes"),
            };
            if ui
                .add_enabled_ui(ticked > 0, |ui| ui::button(ui, &label, Btn::Primary))
                .inner
                .clicked()
            {
                import_now = true;
            }
            if ui::button(ui, "Start again", Btn::Secondary).clicked() {
                self.stage = Stage::Start;
            }
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("Chapter for every ticked recipe:")
                    .font(theme::body(14.0))
                    .color(p.ink2),
            );
            let mut all: Option<Option<Id>> = None;
            let mut options: Vec<(Option<Option<Id>>, String)> =
                vec![(None, "Choose…".into()), (Some(None), "No chapter".into())];
            options.extend(
                lookup
                    .chapters
                    .iter()
                    .map(|c| (Some(Some(c.id)), c.name.clone())),
            );
            if ui::select(ui, "import-all-chapter", &mut all, &options, 170.0) {
                if let Some(ch) = all {
                    for f in self.found.iter_mut().filter(|f| f.take) {
                        f.chapter = ch;
                    }
                }
            }
        });

        // Which to list.
        let show = self.show.unwrap_or(Show::All);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (s, label) in [
                (Show::All, format!("All · {}", self.found.len())),
                (Show::Ticked, format!("Ticked · {ticked}")),
                (Show::Look, format!("Worth a look · {look}")),
                (Show::Failed, format!("Couldn't read · {failed}")),
            ] {
                if ui::chip(ui, &label, show == s).clicked() {
                    self.show = Some(s);
                }
            }
            ui.add_space(12.0);
            if ui::link(ui, "Tick all").clicked() {
                for f in self.found.iter_mut().filter(|f| f.result.is_ok()) {
                    f.take = true;
                }
            }
            if ui::link(ui, "Untick all").clicked() {
                for f in &mut self.found {
                    f.take = false;
                }
            }
        });

        // The list: a row a file, drawn only when on screen.
        let mut chapters: Vec<(Option<Id>, String)> = vec![(None, "No chapter".into())];
        chapters.extend(lookup.chapters.iter().map(|c| (Some(c.id), c.name.clone())));
        ui::page(ui, Margin::symmetric(14, 8), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let name_w = (ui.available_width() - FIXED_W - 10.0 * 6.0).max(180.0);
            header_row(ui, name_w);
            for (i, f) in self.found.iter_mut().enumerate() {
                let shown = match show {
                    Show::All => true,
                    Show::Ticked => f.take,
                    Show::Look => needs_look(f),
                    Show::Failed => f.result.is_err(),
                };
                if !shown {
                    continue;
                }
                let rect =
                    egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ROW_H));
                if !ui.is_rect_visible(rect) {
                    ui.allocate_space(vec2(ui.available_width(), ROW_H));
                    continue;
                }
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), ROW_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_height(ROW_H);
                        ui.spacing_mut().item_spacing.x = 10.0;
                        row(ui, i, f, &chapters, name_w, &p);
                    },
                );
                ui::rule(ui, p.line);
            }
        });

        if import_now {
            let recipes: Vec<_> = self
                .found
                .iter()
                .filter(|f| f.take)
                .filter_map(|f| {
                    let mut r = f.result.as_ref().ok()?.recipe.clone();
                    r.chapter = f.chapter;
                    Some(r)
                })
                .collect();
            let today = today();
            if let Some(ids) = doc.change("import the recipes", |b| b.add_recipes(&recipes, today))
            {
                self.stage = Stage::Done {
                    ids,
                    confirm_undo: false,
                };
                self.found.clear();
            }
        }
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

fn needs_look(f: &Found) -> bool {
    f.duplicate.is_some()
        || f.result
            .as_ref()
            .map(|d| !d.warnings.is_empty())
            .unwrap_or(true)
        || (f.take && f.chapter.is_none())
}

/// The file's path from the folder chosen: "Cakes/12.doc".
fn shown_path(path: &Path, roots: &[PathBuf]) -> String {
    for r in roots {
        if let Ok(rest) = path.strip_prefix(r) {
            let base = r
                .file_name()
                .map(|n| PathBuf::from(n).join(rest))
                .unwrap_or_else(|| rest.to_path_buf());
            if r.is_dir() {
                return base.display().to_string();
            }
        }
    }
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn header_row(ui: &mut egui::Ui, name_w: f32) {
    let p = ui::pal(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        for (text, w) in [
            ("", COLS[0]),
            ("No.", COLS[1]),
            ("Recipe", name_w),
            ("Chapter", COLS[2]),
            ("Serves", COLS[3]),
            ("Has", COLS[4]),
        ] {
            ui::fixed_label(ui, w, text, theme::medium(13.0), p.ink2);
        }
    });
    ui::rule(ui, p.line);
}

fn row(
    ui: &mut egui::Ui,
    i: usize,
    f: &mut Found,
    chapters: &[(Option<Id>, String)],
    name_w: f32,
    p: &theme::Palette,
) {
    match &f.result {
        Err(why) => {
            ui.add_space(COLS[0]);
            ui::fixed_label(ui, COLS[1], "—", theme::body(14.0), p.ink2);
            ui::fixed_label(ui, name_w, f.shown.clone(), theme::body(14.0), p.ink);
            let rest = ui.available_width();
            ui::fixed_label(ui, rest, why.clone(), theme::body(13.0), p.warn).on_hover_text(why);
        }
        Ok(d) => {
            let r = &d.recipe;
            ui.add_sized(
                vec2(COLS[0], ROW_H),
                egui::Checkbox::without_text(&mut f.take),
            );
            ui::fixed_label(ui, COLS[1], r.index_no.clone(), theme::body(14.0), p.ink2);
            let mut tip = format!("{}\nAdded {}", f.shown, r.added.strftime("%-d/%m/%Y"));
            if let Some(dup) = &f.duplicate {
                tip.push_str(&format!("\n\n{dup}."));
            }
            for w in &d.warnings {
                tip.push_str(&format!("\n\n{w}"));
            }
            ui::fixed_label(ui, name_w, r.name.clone(), theme::body(14.0), p.ink)
                .on_hover_text(tip);
            let mut ch = f.chapter;
            if ui::select(
                ui,
                &format!("import-chapter-{i}"),
                &mut ch,
                chapters,
                COLS[2] - 14.0,
            ) {
                f.chapter = ch;
            }
            ui::fixed_label(
                ui,
                COLS[3],
                r.serves
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "—".into()),
                theme::body(14.0),
                p.ink2,
            );
            let items = r.ingredients.iter().filter(|i| !i.heading).count();
            ui::fixed_label(
                ui,
                COLS[4],
                format!("{items} ingredients, {} steps", r.method.len()),
                theme::body(13.0),
                p.ink2,
            );
            let flag = if f.duplicate.is_some() {
                Some(("Same as", "It looks to be the same as another recipe, so it isn't ticked. Hover over the name to see which; tick it to import it anyway."))
            } else if !d.warnings.is_empty() {
                Some(("Check", "Hover over the name to see what to check."))
            } else {
                None
            };
            if let Some((label, tip)) = flag {
                ui.label(
                    egui::RichText::new(label)
                        .font(theme::medium(13.0))
                        .color(p.warn),
                )
                .on_hover_text(tip);
            }
        }
    }
}
