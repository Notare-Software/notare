//! Every fixture score loads, validates and round-trips without losing data.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn fixtures() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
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
