//! Opening and saving scores: `.notare` packages and plain `.notare.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use notare_model::Score;

/// A score read from disk.
pub struct Opened {
    /// The file.
    pub path: PathBuf,
    /// The score, migrated to the current schema.
    pub score: Score,
    /// The file is newer than this build: edits cannot be saved over it.
    pub read_only: bool,
}

/// True for a plain JSON score (`.json`), false for a `.notare` package.
pub fn is_plain(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

/// Reads a `.notare` package or a `.notare.json` file.
pub fn open(path: &Path) -> Result<Opened, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let loaded =
        notare_model::load_bytes(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Opened {
        path: path.to_owned(),
        score: loaded.score,
        read_only: loaded.read_only,
    })
}

/// Writes a score: plain JSON for `.json`, otherwise a `.notare` package with
/// its `meta.json`.
pub fn save(path: &Path, score: &Score) -> Result<(), String> {
    let mut score = score.clone();
    score.generator = Some(format!("Notare Editor {}", env!("CARGO_PKG_VERSION")));
    let bytes = if is_plain(path) {
        notare_model::save_string(&score).into_bytes()
    } else {
        let meta = notare_engine::meta(&score);
        notare_model::write_package(&score, &meta, None, &BTreeMap::new())
    };
    // Write next to the file, then rename, so a failed save never leaves a
    // half-written score.
    let tmp = path.with_extension("notare-saving");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Asks for a file to open.
pub fn pick_open() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Notare scores", &["notare", "json"])
        .pick_file()
}

/// Asks where to save.
pub fn pick_save(title: &str) -> Option<PathBuf> {
    let name = format!(
        "{}.notare",
        if title.is_empty() { "Untitled" } else { title }
    );
    rfd::FileDialog::new()
        .add_filter("Notare score", &["notare"])
        .add_filter("Plain JSON score", &["json"])
        .set_file_name(name)
        .save_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use notare_engine::templates::{Template, new_score};

    #[test]
    fn saves_and_opens_both_formats() {
        let dir = std::env::temp_dir().join(format!("notare-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let score = new_score(Template::ChoirSatb, "Anthem");
        for name in ["a.notare", "a.notare.json"] {
            let path = dir.join(name);
            save(&path, &score).unwrap();
            let opened = open(&path).unwrap();
            assert_eq!(opened.score.instruments, score.instruments);
            assert_eq!(opened.score.info.title.as_deref(), Some("Anthem"));
            assert!(opened.score.generator.is_some());
        }
        std::fs::remove_dir_all(dir).ok();
    }
}
