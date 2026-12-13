//! The Print box: choose a printer and how many copies, then print, or
//! save the page as a PDF instead.
//!
//! Cookbook makes the PDF itself. On Linux it goes straight to the
//! printer through the system's print service (CUPS, with `lp`). On
//! Windows it opens in the PDF viewer, to print from there.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};

use eframe::egui;

use crate::settings::Settings;
use crate::theme;
use crate::ui::{self, Btn};

/// Printing on this computer goes straight to a printer.
const DIRECT: bool = cfg!(all(unix, not(target_os = "macos")));

pub struct PrintDialog {
    /// What's being printed, such as the recipe's name.
    pub title: String,
    pdf: Vec<u8>,
    pages: usize,
    /// How it was fitted onto one page, or why it couldn't be.
    note: Option<String>,
    /// The printers, once found, and the default one.
    printers: Option<(Vec<String>, Option<String>)>,
    finding: Option<Receiver<(Vec<String>, Option<String>)>>,
    copies: u32,
    /// Printing now, and what to say when it's done.
    busy: Option<(Receiver<Result<(), String>>, String)>,
    error: Option<String>,
}

/// What the box wants after a frame.
pub enum Outcome {
    Open,
    /// Close, with something to say.
    Close(Option<String>),
}

impl PrintDialog {
    pub fn new(title: String, pdf: cookbook_core::print::Pdf) -> PrintDialog {
        PrintDialog {
            title,
            pdf: pdf.bytes,
            pages: pdf.pages,
            note: pdf.note,
            printers: None,
            finding: None,
            copies: 1,
            busy: None,
            error: None,
        }
    }

    /// The box itself. `settings` keeps the printer chosen last; `true` in
    /// the second place means it changed.
    pub fn ui(&mut self, ctx: &egui::Context, settings: &mut Settings) -> (Outcome, bool) {
        let mut settings_changed = false;
        if DIRECT && self.printers.is_none() && self.finding.is_none() {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(printers());
                ctx.request_repaint();
            });
            self.finding = Some(rx);
        }
        if let Some(rx) = &self.finding {
            if let Ok(found) = rx.try_recv() {
                self.printers = Some(found);
                self.finding = None;
            }
        }
        if let Some((rx, done)) = &self.busy {
            match rx.try_recv() {
                Ok(Ok(())) => return (Outcome::Close(Some(done.clone())), false),
                Ok(Err(e)) => {
                    self.error = Some(e);
                    self.busy = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.busy = None,
            }
        }

        let mut outcome = Outcome::Open;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(24))
            .corner_radius(10);
        let modal = egui::Modal::new(egui::Id::new("print-dialog"))
            .frame(frame)
            .show(ctx, |ui| {
            let p = ui::pal(ui);
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            ui::h2(ui, "Print");
            let title = match self.pages {
                1 => format!("{} · 1 page", self.title),
                n => format!("{} · {n} pages", self.title),
            };
            ui::para(ui, &title, theme::body(15.0), p.ink, 440.0);
            if let Some(note) = &self.note {
                let color = if self.pages > 1 { p.warn } else { p.ink2 };
                ui::para(ui, note, theme::body(13.5), color, 440.0);
            }

            let mut can_print = true;
            if DIRECT {
                match &self.printers {
                    None => {
                        ui::muted(ui, "Looking for printers…");
                        can_print = false;
                    }
                    Some((list, _)) if list.is_empty() => {
                        ui::para(
                            ui,
                            "No printers are set up on this computer. Add one in the system's Printers settings, or save the page as a PDF.",
                            theme::body(14.0),
                            p.ink2,
                            440.0,
                        );
                        can_print = false;
                    }
                    Some((list, default)) => {
                        let mut options: Vec<(Option<String>, String)> = vec![(
                            None,
                            match default {
                                Some(d) => format!("Default printer ({d})"),
                                None => "Default printer".into(),
                            },
                        )];
                        options.extend(list.iter().map(|n| (Some(n.clone()), n.clone())));
                        // A printer chosen before that's gone means the default.
                        if settings
                            .printer
                            .as_ref()
                            .is_some_and(|c| !list.contains(c))
                        {
                            settings.printer = None;
                        }
                        ui::field(ui, "Printer", |ui| {
                            if ui::select(ui, "printer", &mut settings.printer, &options, 400.0) {
                                settings_changed = true;
                            }
                        });
                        ui::field(ui, "Copies", |ui| {
                            ui.horizontal(|ui| {
                                if ui::round(ui, "−", "Fewer").clicked() && self.copies > 1 {
                                    self.copies -= 1;
                                }
                                ui.label(
                                    egui::RichText::new(self.copies.to_string())
                                        .font(theme::medium(15.0))
                                        .color(p.ink),
                                );
                                if ui::round(ui, "+", "More").clicked() && self.copies < 50 {
                                    self.copies += 1;
                                }
                            });
                        });
                    }
                }
            } else {
                ui::para(
                    ui,
                    "The page opens in your PDF viewer; print it from there.",
                    theme::body(14.0),
                    p.ink2,
                    440.0,
                );
            }
            if let Some(e) = &self.error {
                ui::para(ui, e.as_str(), theme::body(14.0), p.warn, 440.0);
            }
            if self.busy.is_some() {
                ui::muted(
                    ui,
                    if DIRECT {
                        "Sending it to the printer…"
                    } else {
                        "Opening it…"
                    },
                );
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let idle = self.busy.is_none();
                let label = if DIRECT { "Print" } else { "Open to print" };
                if ui
                    .add_enabled_ui(idle && can_print, |ui| ui::button(ui, label, Btn::Primary))
                    .inner
                    .clicked()
                {
                    self.error = None;
                    match self.write_temp() {
                        Ok(path) => self.start(path, settings.printer.clone()),
                        Err(e) => self.error = Some(e),
                    }
                }
                if ui
                    .add_enabled_ui(idle, |ui| ui::button(ui, "Save as PDF…", Btn::Secondary))
                    .inner
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Save as PDF")
                        .set_file_name(format!("{}.pdf", file_name(&self.title)))
                        .add_filter("PDF", &["pdf"])
                        .save_file()
                    {
                        let path = with_pdf(path);
                        match std::fs::write(&path, &self.pdf) {
                            Ok(()) => {
                                outcome = Outcome::Close(Some(format!("Saved {}", path.display())))
                            }
                            Err(e) => self.error = Some(format!("Couldn't save it: {e}.")),
                        }
                    }
                }
                if ui::button(ui, "Cancel", Btn::Secondary).clicked() {
                    outcome = Outcome::Close(None);
                }
            });
        });
        if modal.should_close() && self.busy.is_none() && matches!(outcome, Outcome::Open) {
            outcome = Outcome::Close(None);
        }
        if self.busy.is_some() || self.finding.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        (outcome, settings_changed)
    }

    /// The PDF in a temporary file, for the printer or the viewer.
    fn write_temp(&self) -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join("Cookbook");
        std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the page: {e}."))?;
        let path = dir.join(format!("{}.pdf", file_name(&self.title)));
        std::fs::write(&path, &self.pdf).map_err(|e| format!("Couldn't make the page: {e}."))?;
        Ok(path)
    }

    fn start(&mut self, path: PathBuf, printer: Option<String>) {
        if DIRECT {
            let copies = self.copies;
            let name = printer
                .clone()
                .or_else(|| self.printers.as_ref().and_then(|p| p.1.clone()))
                .unwrap_or_else(|| "the printer".into());
            let title = self.title.clone();
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(lp(&path, printer.as_deref(), copies, &title));
            });
            let done = match copies {
                1 => format!("Sent to {name}"),
                n => format!("Sent {n} copies to {name}"),
            };
            self.busy = Some((rx, done));
        } else {
            let rx = crate::opener::open(&path);
            self.busy = Some((rx, "Opened in your PDF viewer to print".into()));
        }
    }
}

/// The printers set up on this computer, and the default one.
fn printers() -> (Vec<String>, Option<String>) {
    let run = |args: &[&str]| -> Option<String> {
        let out = Command::new("lpstat").args(args).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let mut list: Vec<String> = run(&["-e"])
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if list.is_empty() {
        // Older CUPS: "NAME accepting requests since …".
        list = run(&["-a"])
            .map(|s| {
                s.lines()
                    .filter_map(|l| l.split_whitespace().next().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
    }
    let default = run(&["-d"]).and_then(|s| {
        s.lines()
            .find_map(|l| l.split_once(':').map(|(_, n)| n.trim().to_string()))
            .filter(|n| !n.is_empty() && list.contains(n))
    });
    (list, default)
}

/// Send a PDF to the printer with `lp`.
fn lp(
    path: &std::path::Path,
    printer: Option<&str>,
    copies: u32,
    title: &str,
) -> Result<(), String> {
    let mut cmd = Command::new("lp");
    if let Some(p) = printer {
        cmd.args(["-d", p]);
    }
    cmd.args(["-n", &copies.to_string(), "-t", title]).arg(path);
    let out = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "Printing needs the system's print service (CUPS), and its lp command wasn't found. Save the page as a PDF instead.".to_string()
        } else {
            format!("Couldn't start printing: {e}.")
        }
    })?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() {
            "The printer didn't take it.".into()
        } else {
            format!("The printer didn't take it: {why}")
        })
    }
}

/// A name that's safe as a file name.
fn file_name(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -&',()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() {
        "Recipe".into()
    } else {
        s
    }
}

fn with_pdf(path: PathBuf) -> PathBuf {
    match path.extension() {
        Some(e) if e.eq_ignore_ascii_case("pdf") => path,
        _ => {
            let mut s = path.into_os_string();
            s.push(".pdf");
            PathBuf::from(s)
        }
    }
}
