//! The `.notare` file: a ZIP archive holding `score.json`, a quick-read
//! `meta.json`, an optional `thumbnail.png` and an `assets/` folder.
//!
//! `.notare.json` is the same `score.json` uncompressed. [`load_bytes`] opens
//! either form.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::{Extra, LoadError, Loaded, Score, save_string};

/// Name of the score inside the archive.
pub const SCORE_ENTRY: &str = "score.json";
/// Name of the quick-read metadata inside the archive.
pub const META_ENTRY: &str = "meta.json";
/// Name of the optional preview image inside the archive.
pub const THUMBNAIL_ENTRY: &str = "thumbnail.png";
/// Folder for images and other assets inside the archive.
pub const ASSETS_DIR: &str = "assets/";

/// The largest `score.json` this build unpacks, so a hostile archive cannot
/// exhaust memory.
pub const MAX_SCORE_BYTES: u64 = 64 << 20;
/// The largest total of all entries this build unpacks.
pub const MAX_TOTAL_BYTES: u64 = 256 << 20;

/// Quick-read metadata (`meta.json`): enough for a file browser to list a
/// score without reading the music. Written from the score on every save.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// Always `"notare-meta"`.
    pub format: String,
    /// The `schemaVersion` of the score beside it.
    pub schema_version: u32,
    /// The app that wrote the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub composer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub arranger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub ccli: Option<String>,
    /// Instrument names, top to bottom.
    #[serde(default)]
    pub instruments: Vec<String>,
    /// Bars in performance order, with every linked repeat written out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars: Option<u32>,
    /// Length at the written tempo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<f64>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Meta {
    /// The metadata that can be read straight from the score. The engine adds
    /// the bar count and duration (`notare_engine::meta`).
    pub fn from_score(score: &Score) -> Meta {
        let info = &score.info;
        Meta {
            format: "notare-meta".into(),
            schema_version: score.schema_version,
            generator: score.generator.clone(),
            title: info.title.clone(),
            subtitle: info.subtitle.clone(),
            composer: info.composer.clone(),
            arranger: info.arranger.clone(),
            ccli: info
                .ccli
                .clone()
                .or_else(|| info.custom.get("ccli").cloned()),
            instruments: score.instruments.iter().map(|i| i.name.clone()).collect(),
            bars: None,
            duration_seconds: None,
            extra: Extra::new(),
        }
    }
}

/// The contents of a `.notare` archive.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Package {
    /// The `score.json` text.
    pub score_json: String,
    /// `meta.json`, when present and readable. The score wins if they disagree.
    pub meta: Option<Meta>,
    /// `thumbnail.png`, when present.
    pub thumbnail: Option<Vec<u8>>,
    /// Files under `assets/`, by their name inside that folder.
    pub assets: BTreeMap<String, Vec<u8>>,
}

/// Errors from reading a `.notare` archive.
#[derive(Debug, thiserror::Error)]
pub enum ContainerError {
    /// Not a readable ZIP archive.
    #[error("not a readable .notare archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// Reading an entry failed.
    #[error("could not read {0} from the archive")]
    Io(String),
    /// The archive has no `score.json`.
    #[error("the archive has no score.json")]
    MissingScore,
    /// `score.json` is not UTF-8.
    #[error("score.json is not UTF-8 text")]
    NotUtf8,
    /// An entry is larger than this build unpacks.
    #[error("{0} is too large to open")]
    TooLarge(String),
}

/// True when `bytes` start like a ZIP archive.
pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

/// Unpacks a `.notare` archive.
pub fn read_package(bytes: &[u8]) -> Result<Package, ContainerError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut package = Package::default();
    let mut found_score = false;
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name()?.into_owned();
        let limit = if name == SCORE_ENTRY {
            MAX_SCORE_BYTES
        } else {
            MAX_TOTAL_BYTES
        };
        // Read one byte past the limit, so a lying header cannot get through.
        let mut data = Vec::new();
        (&mut file)
            .take(limit + 1)
            .read_to_end(&mut data)
            .map_err(|_| ContainerError::Io(name.clone()))?;
        total += data.len() as u64;
        if data.len() as u64 > limit || total > MAX_TOTAL_BYTES {
            return Err(ContainerError::TooLarge(name));
        }
        match name.as_str() {
            SCORE_ENTRY => {
                package.score_json =
                    String::from_utf8(data).map_err(|_| ContainerError::NotUtf8)?;
                found_score = true;
            }
            META_ENTRY => package.meta = serde_json::from_slice(&data).ok(),
            THUMBNAIL_ENTRY => package.thumbnail = Some(data),
            _ => {
                if let Some(asset) = name.strip_prefix(ASSETS_DIR)
                    && is_safe_asset_name(asset)
                {
                    package.assets.insert(asset.to_owned(), data);
                }
            }
        }
    }
    if !found_score {
        return Err(ContainerError::MissingScore);
    }
    Ok(package)
}

fn is_safe_asset_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Packs a score into a `.notare` archive. Entry times are fixed, so the same
/// input always gives the same bytes.
pub fn write_package(
    score: &Score,
    meta: &Meta,
    thumbnail: Option<&[u8]>,
    assets: &BTreeMap<String, Vec<u8>>,
) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let stored = deflated.compression_method(CompressionMethod::Stored);
    let mut put = |name: &str, data: &[u8], options: SimpleFileOptions| {
        zip.start_file(name, options)
            .and_then(|()| zip.write_all(data).map_err(Into::into))
            .expect("writing to memory cannot fail");
    };
    put(SCORE_ENTRY, save_string(score).as_bytes(), deflated);
    let mut meta_json = serde_json::to_string_pretty(meta).expect("meta always serializes");
    meta_json.push('\n');
    put(META_ENTRY, meta_json.as_bytes(), deflated);
    if let Some(png) = thumbnail {
        put(THUMBNAIL_ENTRY, png, stored);
    }
    for (name, data) in assets {
        if is_safe_asset_name(name) {
            put(&format!("{ASSETS_DIR}{name}"), data, deflated);
        }
    }
    zip.finish()
        .expect("writing to memory cannot fail")
        .into_inner()
}

/// Loads a score from the bytes of a `.notare` archive or a `.notare.json` file.
pub fn load_bytes(bytes: &[u8]) -> Result<Loaded, LoadError> {
    if is_zip(bytes) {
        let package = read_package(bytes)?;
        crate::load_str(&package.score_json)
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| ContainerError::NotUtf8)?;
        crate::load_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCORE: &str = include_str!("../../../fixtures/morning-song.notare.json");

    #[test]
    fn round_trips_through_a_package() {
        let score = crate::load_str(SCORE).unwrap().score;
        let meta = Meta::from_score(&score);
        let mut assets = BTreeMap::new();
        assets.insert("cover.png".to_owned(), vec![1, 2, 3]);
        let bytes = write_package(&score, &meta, Some(&[9, 9]), &assets);
        assert!(is_zip(&bytes));
        assert_eq!(bytes, write_package(&score, &meta, Some(&[9, 9]), &assets));

        let package = read_package(&bytes).unwrap();
        assert_eq!(package.meta.as_ref(), Some(&meta));
        assert_eq!(package.thumbnail.as_deref(), Some(&[9u8, 9][..]));
        assert_eq!(package.assets, assets);
        assert_eq!(load_bytes(&bytes).unwrap().score, score);
        assert_eq!(meta.title.as_deref(), Some("Morning Song"));
        assert_eq!(meta.ccli.as_deref(), Some("1234567"));
    }

    #[test]
    fn opens_plain_json_too() {
        assert!(load_bytes(SCORE.as_bytes()).is_ok());
    }

    #[test]
    fn refuses_an_archive_without_a_score() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("other.txt", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"hi").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert!(matches!(
            read_package(&bytes),
            Err(ContainerError::MissingScore)
        ));
        assert!(matches!(
            load_bytes(&bytes),
            Err(LoadError::Container(ContainerError::MissingScore))
        ));
    }

    #[test]
    fn skips_unsafe_asset_names() {
        assert!(is_safe_asset_name("img/cover.png"));
        assert!(!is_safe_asset_name("../evil"));
        assert!(!is_safe_asset_name("/abs"));
        assert!(!is_safe_asset_name("a//b"));
    }
}
