//! Preferences, saved as JSON in the platform's config folder
//! (`~/.config/notare` on Linux, `~/Library/Application Support/Notare` on
//! macOS, `%APPDATA%\Notare` on Windows).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The editor's preferences. Unknown fields are ignored and missing ones take
/// their defaults, so older and newer builds share one file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// Skip the GPU and render with tiny-skia and vello_cpu. Takes effect at
    /// the next start.
    pub force_cpu_rendering: bool,
    /// The note input key map: `"sibelius"`, `"finale"` (Full keyboard) or
    /// `"finale-laptop"`, `"dorico"`.
    pub keyboard: String,
    /// Chrome: `"system"` (follow the system), `"light"` or `"dark"`.
    pub theme: String,
    /// The page: `"white"`, `"dark"` or `"sepia"`.
    pub page: String,
    /// Compact density for small screens.
    pub compact: bool,
    /// The ribbon shows tab names only.
    pub ribbon_collapsed: bool,
    /// The Arrangement panel is open.
    pub arrangement_panel: bool,
    /// The Inspector is open.
    pub inspector_panel: bool,
    /// The Keypad is showing.
    pub keypad: bool,
    /// Sibelius laptop keys: the number row acts as the Keypad.
    pub laptop_keys: bool,
    /// Finale: a duration key also enters a note at the caret's height.
    pub duration_commits: bool,
    /// A section may end in a short bar; otherwise the rest of a last bar
    /// left short is filled with rests.
    pub short_last_bars: bool,
    /// Write notes exactly as typed. Off, a note is split and tied the way
    /// that shows the beats of the meter.
    pub force_duration: bool,
    /// The Arrangement panel's width.
    pub arrangement_width: f32,
    /// The Inspector's width.
    pub inspector_width: f32,
    /// Recently opened or saved files, newest first.
    pub recent: Vec<PathBuf>,
}

/// How many recent files to remember.
pub const RECENT: usize = 8;

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            force_cpu_rendering: false,
            keyboard: "sibelius".into(),
            theme: "system".into(),
            page: "white".into(),
            compact: false,
            ribbon_collapsed: false,
            arrangement_panel: true,
            inspector_panel: true,
            keypad: true,
            laptop_keys: false,
            duration_commits: false,
            short_last_bars: false,
            force_duration: false,
            arrangement_width: notare_theme::tokens::size::PANEL_ARRANGEMENT,
            inspector_width: notare_theme::tokens::size::PANEL_INSPECTOR,
            recent: Vec::new(),
        }
    }
}

/// Where the preferences file lives, if the platform has a config folder.
pub fn path() -> Option<PathBuf> {
    let dir = dirs::config_dir()?;
    let name = if cfg!(target_os = "linux") {
        "notare"
    } else {
        "Notare"
    };
    Some(dir.join(name).join("preferences.json"))
}

impl Preferences {
    /// Loads the preferences, or the defaults if there is no readable file.
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Puts a file at the top of the recent files.
    pub fn add_recent(&mut self, file: &std::path::Path) {
        self.recent.retain(|f| f != file);
        self.recent.insert(0, file.to_owned());
        self.recent.truncate(RECENT);
    }

    /// Saves the preferences. Tests never write them.
    pub fn save(&self) -> std::io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        let Some(path) = path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).expect("preferences serialize");
        std::fs::write(path, text + "\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_fields() {
        let p: Preferences =
            serde_json::from_str(r#"{"forceCpuRendering":true,"later":1}"#).unwrap();
        assert!(p.force_cpu_rendering);
        assert_eq!(p.keyboard, "sibelius");
        assert!(!p.force_duration);
    }
}
