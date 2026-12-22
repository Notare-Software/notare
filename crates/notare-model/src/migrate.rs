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
/// Empty while version 1, frozen at the end of Phase 1, is the only one.
pub const MIGRATIONS: &[Migration] = &[];

const _: () = assert!(MIGRATIONS.len() as u32 + 1 == CURRENT_SCHEMA_VERSION);

/// Runs every migration from `from` up to the current version.
pub(crate) fn run(value: &mut Value, from: u32) {
    run_chain(value, from, MIGRATIONS);
}

/// Runs the migrations of `chain` that a file of version `from` still needs,
/// and records the version it ends at.
fn run_chain(value: &mut Value, from: u32, chain: &[Migration]) {
    for migration in &chain[(from - 1) as usize..] {
        migration(value);
    }
    if let Some(obj) = value.as_object_mut() {
        obj.insert("schemaVersion".into(), (chain.len() as u32 + 1).into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn add_b(value: &mut Value) {
        value["b"] = value["a"].take();
    }

    fn add_c(value: &mut Value) {
        value["c"] = json!([value["b"].take()]);
    }

    #[test]
    fn a_file_runs_only_the_migrations_after_its_version() {
        let chain: &[Migration] = &[add_b, add_c];
        let mut v1 = json!({ "schemaVersion": 1, "a": 5 });
        run_chain(&mut v1, 1, chain);
        assert_eq!(v1["c"], json!([5]));
        assert_eq!(v1["schemaVersion"], 3);

        let mut v2 = json!({ "schemaVersion": 2, "b": 6 });
        run_chain(&mut v2, 2, chain);
        assert_eq!(v2["c"], json!([6]));
        assert_eq!(v2["schemaVersion"], 3);

        let mut v3 = json!({ "schemaVersion": 3, "c": 7 });
        run_chain(&mut v3, 3, chain);
        assert_eq!(v3, json!({ "schemaVersion": 3, "c": 7 }));
    }
}
