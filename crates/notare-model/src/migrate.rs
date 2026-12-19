//! Schema migrations.
//!
//! Each format change bumps [`CURRENT_SCHEMA_VERSION`] and appends one migration
//! to [`MIGRATIONS`]. Opening an old file runs the chain in memory; saving always
//! writes the current version.

use serde_json::Value;

/// The schema version this build reads and writes.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// A migration from version `from` to `from + 1`, applied to the raw JSON.
pub type Migration = fn(&mut Value);

/// `MIGRATIONS[i]` upgrades a file from version `i + 1` to `i + 2`.
/// Empty until schema version 1 is frozen at the end of Phase 1.
pub const MIGRATIONS: &[Migration] = &[];

const _: () = assert!(MIGRATIONS.len() as u32 + 1 == CURRENT_SCHEMA_VERSION);

/// Runs every migration from `from` up to the current version.
pub(crate) fn run(value: &mut Value, from: u32) {
    for migration in &MIGRATIONS[(from - 1) as usize..] {
        migration(value);
    }
    if let Some(obj) = value.as_object_mut() {
        obj.insert("schemaVersion".into(), CURRENT_SCHEMA_VERSION.into());
    }
}
