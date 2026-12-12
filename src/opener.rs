//! Opening a page in the web browser, and finding out whether that worked.
//!
//! Starting `xdg-open` only says the command started, not that a browser
//! opened, so each way is tried in turn, on a thread, until one succeeds.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// Where pages to print are written. On Linux that's Downloads › Cookbook,
/// since a browser installed as a Flatpak or Snap often can't read /tmp.
pub fn print_dir() -> PathBuf {
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(d) = dirs::download_dir() {
        return d.join("Cookbook");
    }
    std::env::temp_dir().join("Cookbook")
}

/// Open `path` in the browser on a thread. The answer is `Ok` once
/// something took it, or why nothing did.
pub fn open(path: &Path) -> Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let _ = tx.send(open_now(&path));
    });
    rx
}

fn open_now(path: &Path) -> Result<(), String> {
    let mut tried = Vec::new();
    for (program, args) in ways() {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match wait(cmd) {
            Outcome::Worked => return Ok(()),
            Outcome::Failed => tried.push(program.to_string()),
            Outcome::Missing => {}
        }
    }
    if tried.is_empty() {
        Err("no way to open a web browser was found".into())
    } else {
        Err(format!("{} didn't open a browser", tried.join(", ")))
    }
}

#[cfg(windows)]
fn ways() -> Vec<(&'static str, &'static [&'static str])> {
    vec![("explorer", &[])]
}

#[cfg(target_os = "macos")]
fn ways() -> Vec<(&'static str, &'static [&'static str])> {
    vec![("open", &[])]
}

#[cfg(all(unix, not(target_os = "macos")))]
fn ways() -> Vec<(&'static str, &'static [&'static str])> {
    vec![
        ("xdg-open", &[]),
        ("gio", &["open"]),
        ("sensible-browser", &[]),
        ("x-www-browser", &[]),
        ("firefox", &[]),
        ("brave-browser", &[]),
        ("brave", &[]),
        ("google-chrome", &[]),
        ("chromium", &[]),
        ("chromium-browser", &[]),
    ]
}

enum Outcome {
    Worked,
    Failed,
    Missing,
}

/// Run it and see: finishing without an error, or still running after a
/// few seconds (a browser it started itself), counts as having worked.
fn wait(mut cmd: Command) -> Outcome {
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome::Missing,
        Err(_) => return Outcome::Failed,
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // Explorer gives 1 even when it opened the file.
                return if status.success() || cfg!(windows) {
                    Outcome::Worked
                } else {
                    Outcome::Failed
                };
            }
            Ok(None) if start.elapsed() > Duration::from_secs(4) => {
                // Still running: leave it be, and reap it when it ends.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Outcome::Worked;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return Outcome::Failed,
        }
    }
}
