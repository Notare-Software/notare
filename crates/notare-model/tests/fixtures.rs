//! Every fixture score loads, validates and round-trips without losing data.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn fixtures() -> Vec<PathBuf> {
    scores_in("../../fixtures")
}

fn scores_in(folder: &str) -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("fixtures/ exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".notare.json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixtures found in {}", dir.display());
    files
}

#[test]
fn fixtures_load_validate_and_round_trip() {
    for path in fixtures() {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(&path).unwrap();
        let loaded = notare_model::load_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!loaded.read_only, "{name}: opened read-only");

        let issues = notare_model::validate(&loaded.score);
        assert!(issues.is_empty(), "{name}: {issues:#?}");

        let original: Value = serde_json::from_str(&text).unwrap();
        let saved: Value = serde_json::from_str(&notare_model::save_string(&loaded.score)).unwrap();
        assert_eq!(original, saved, "{name}: save changed the data");
    }
}

#[test]
fn unknown_fields_survive_at_every_level() {
    let path = fixtures().into_iter().next().unwrap();
    let mut value: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    value["futureTopLevel"] = 1.into();
    value["info"]["futureInfo"] = 2.into();
    value["instruments"][0]["futureInstrument"] = 3.into();
    value["extensions"] = serde_json::json!({ "com.example.tool": { "x": 1 } });
    let first_section = value["sections"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap();
    first_section["futureSection"] = 4.into();

    let loaded = notare_model::load_value(value.clone()).unwrap();
    let saved: Value = serde_json::from_str(&notare_model::save_string(&loaded.score)).unwrap();
    assert_eq!(value, saved);
}

/// Scores saved as version 1 open in every later version, upgraded in memory.
#[test]
fn version_1_scores_still_open() {
    let current = notare_model::CURRENT_SCHEMA_VERSION;
    for path in scores_in("../../fixtures/v1") {
        let name = path.file_name().unwrap().to_string_lossy();
        let text = fs::read_to_string(&path).unwrap();
        let original: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(original["schemaVersion"], 1, "{name}: not a version 1 file");

        let loaded = notare_model::load_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!loaded.read_only, "{name}: opened read-only");
        assert_eq!(loaded.migrated_from, (current > 1).then_some(1), "{name}");
        assert_eq!(loaded.score.schema_version, current, "{name}");
        let issues = notare_model::validate(&loaded.score);
        assert!(issues.is_empty(), "{name}: {issues:#?}");

        // Saving writes the current version, which opens as the same score.
        let again = notare_model::load_str(&notare_model::save_string(&loaded.score)).unwrap();
        assert_eq!(again.migrated_from, None, "{name}");
        assert_eq!(again.score, loaded.score, "{name}");
    }
}
