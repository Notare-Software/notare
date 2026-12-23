//! The Notare score model: types, JSON load and save, and schema migrations.
//!
//! The file stores music, not layout. See `schema/` at the repository root for the
//! JSON Schema of each format version.
//!
//! Schema version 1 grows in place until the first public release, when it is
//! frozen. From then on a change to the format gets a new version and a
//! migration from the one before it (see `docs/file-format.md`).

pub mod container;
mod fraction;
mod fretting;
mod kept;
mod line_kind;
mod migrate;
mod names;
mod score;
mod theory;
mod validate;

pub use container::{ContainerError, Meta, Package, load_bytes, read_package, write_package};
pub use fraction::{BadDenominator, Fraction};
pub use fretting::{Fretted, LAST_FRET};
pub use kept::Kept;
pub use line_kind::LineKind;
pub use migrate::{CURRENT_SCHEMA_VERSION, MIGRATIONS, Migration};
pub use names::*;
pub use score::*;
pub use theory::{InstrumentInUse, STEPS, key_alter};
pub use validate::{Issue, validate};

use serde_json::Value;

/// Errors from loading a score.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The text is not valid JSON, or does not match the schema.
    #[error("invalid score JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The top-level `format` is not `"notare"`.
    #[error("not a Notare score (format is {0:?})")]
    WrongFormat(Option<String>),
    /// `schemaVersion` is missing or not a positive whole number.
    #[error("missing or invalid schemaVersion")]
    BadVersion,
    /// A `.notare` archive could not be unpacked.
    #[error(transparent)]
    Container(#[from] ContainerError),
    /// The file is newer than this build and does not allow older readers.
    #[error(
        "this score needs a newer version of Notare (file schema {file}, this build reads up to {supported})"
    )]
    TooNew {
        /// The file's schema version.
        file: u32,
        /// The newest version this build understands.
        supported: u32,
    },
}

/// A loaded score and how it was loaded.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The score, migrated to [`CURRENT_SCHEMA_VERSION`] when it was older.
    pub score: Score,
    /// The version the file was written in, when it was migrated.
    pub migrated_from: Option<u32>,
    /// True when the file is newer than this build but allows reading it.
    /// The editor must open it read-only.
    pub read_only: bool,
}

/// Loads a score from `score.json` text (or a `.notare.json` file).
pub fn load_str(json: &str) -> Result<Loaded, LoadError> {
    load_value(serde_json::from_str(json)?)
}

/// Loads a score from an already-parsed JSON value.
pub fn load_value(mut value: Value) -> Result<Loaded, LoadError> {
    match value.get("format").and_then(Value::as_str) {
        Some("notare") => {}
        other => return Err(LoadError::WrongFormat(other.map(str::to_owned))),
    }
    let version = value
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v >= 1)
        .ok_or(LoadError::BadVersion)?;

    let mut read_only = false;
    let mut migrated_from = None;
    if version > CURRENT_SCHEMA_VERSION {
        let min_reader = value
            .get("minReaderVersion")
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(version));
        if min_reader > u64::from(CURRENT_SCHEMA_VERSION) {
            return Err(LoadError::TooNew {
                file: version,
                supported: CURRENT_SCHEMA_VERSION,
            });
        }
        read_only = true;
    } else if version < CURRENT_SCHEMA_VERSION {
        migrate::run(&mut value, version);
        migrated_from = Some(version);
    }

    Ok(Loaded {
        score: serde_json::from_value(value)?,
        migrated_from,
        read_only,
    })
}

/// Writes a score as pretty-printed `score.json` text.
pub fn save_string(score: &Score) -> String {
    let mut out = serde_json::to_string_pretty(score).expect("a Score always serializes");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"{
        "format": "notare", "schemaVersion": 1,
        "instruments": [], "sections": {}, "arrangement": []
    }"#;

    #[test]
    fn loads_minimal() {
        let loaded = load_str(MINIMAL).unwrap();
        assert!(!loaded.read_only);
        assert_eq!(loaded.migrated_from, None);
    }

    #[test]
    fn rejects_other_formats() {
        let err = load_str(r#"{"format":"mscx","schemaVersion":1}"#).unwrap_err();
        assert!(matches!(err, LoadError::WrongFormat(Some(f)) if f == "mscx"));
    }

    #[test]
    fn newer_file_opens_read_only_when_allowed() {
        let json = format!(
            r#"{{"format":"notare","schemaVersion":{},"minReaderVersion":1,"futureField":true}}"#,
            CURRENT_SCHEMA_VERSION + 1
        );
        let loaded = load_str(&json).unwrap();
        assert!(loaded.read_only);
        assert!(save_string(&loaded.score).contains("futureField"));
    }

    #[test]
    fn newer_file_without_reader_support_is_refused() {
        let json = format!(
            r#"{{"format":"notare","schemaVersion":{}}}"#,
            CURRENT_SCHEMA_VERSION + 1
        );
        assert!(matches!(load_str(&json), Err(LoadError::TooNew { .. })));
    }
}
