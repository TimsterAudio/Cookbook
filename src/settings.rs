//! Cookbook's own settings on this computer (not the cookbook's): the look,
//! the cookbooks opened lately, and where backups go.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "Match system",
            ThemeChoice::Light => "Light",
            ThemeChoice::Dark => "Dark",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: ThemeChoice,
    /// Cookbooks opened lately, newest first.
    pub recent: Vec<PathBuf>,
    /// Where backups go; none means a Backups folder beside the cookbook.
    pub backup_dir: Option<PathBuf>,
    /// The printer chosen last; none means the default printer.
    pub printer: Option<String>,
}

const MAX_RECENT: usize = 6;

impl Settings {
    /// `~/.config/cookbook/settings.json` on Linux,
    /// `%APPDATA%\Cookbook\settings.json` on Windows.
    pub fn path() -> Option<PathBuf> {
        let name = if cfg!(windows) {
            "Cookbook"
        } else {
            "cookbook"
        };
        dirs::config_dir().map(|d| d.join(name).join("settings.json"))
    }

    pub fn load(path: Option<&Path>) -> Settings {
        path.and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: Option<&Path>) -> Result<(), String> {
        let Some(path) = path else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.saving");
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn remember(&mut self, book: &Path) {
        self.recent.retain(|p| p != book);
        self.recent.insert(0, book.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    pub fn forget(&mut self, book: &Path) {
        self.recent.retain(|p| p != book);
    }
}

/// "sam on laptop": who has a cookbook open, for the lock beside it.
pub fn who_am_i() -> String {
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|h| h.trim().to_string())
        .unwrap_or_default();
    match (user.is_empty(), host.is_empty()) {
        (false, false) => format!("{user} on {host}"),
        (false, true) => user,
        (true, false) => host,
        (true, true) => "another computer".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_keeps_newest_first_without_repeats() {
        let mut s = Settings::default();
        for n in 0..10 {
            s.remember(Path::new(&format!("/b/{n}.cookbook")));
        }
        s.remember(Path::new("/b/5.cookbook"));
        assert_eq!(s.recent.len(), MAX_RECENT);
        assert_eq!(s.recent[0], Path::new("/b/5.cookbook"));
        assert_eq!(
            s.recent
                .iter()
                .filter(|p| p.ends_with("5.cookbook"))
                .count(),
            1
        );
    }

    #[test]
    fn old_settings_files_load() {
        let s: Settings = serde_json::from_str(r#"{"theme":"dark","unknown":1}"#).unwrap();
        assert_eq!(s.theme, ThemeChoice::Dark);
    }
}
