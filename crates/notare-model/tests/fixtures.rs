//! Every fixture score loads, validates and round-trips without losing data.

use std::fs;
use std::path::PathBuf;

use notare_model::{
    AccidentalDisplay, ArpeggioKind, Articulation, BarlineType, BeamMode, BracketType, Clef, Feel,
    Grace, KeyMode, LineKind, Notehead, StaffType, TextType, TimeSymbol, TremoloKind,
    TupletBracket, TupletNumber,
};
use serde_json::{Value, json};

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
    let schema = schema();
    for path in fixtures() {
        let name = path.file_name().unwrap().to_string_lossy();
        let mut value: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let mut objects = 0;
        walk(&mut value, &schema, &schema, &mut |value, node| {
            // An object with fields of its own, not a list by id.
            if let Value::Object(map) = value
                && !node["properties"].is_null()
            {
                map.insert("future".into(), json!({ "x": [1, 2] }));
                objects += 1;
            }
        });
        assert!(objects > 50, "{name}: only {objects} objects found");
        value["extensions"] = json!({ "com.example.tool": { "x": 1 } });
        let loaded = notare_model::load_value(value.clone()).unwrap();
        let saved: Value = serde_json::from_str(&notare_model::save_string(&loaded.score)).unwrap();
        assert_eq!(value, saved, "{name}");
    }
}

/// The lists of names are open, so a file from a newer Notare still opens and
/// is saved with the names it came with.
#[test]
fn unknown_names_open_and_are_kept() {
    let text = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/studio-session.notare.json"),
    )
    .unwrap();
    let schema = schema();
    let mut changed = 0;
    let mut value: Value = serde_json::from_str(&text).unwrap();
    walk(&mut value, &schema, &schema, &mut |value, node| {
        if open_names(node).is_some() {
            *value = "ofTheFuture".into();
            changed += 1;
        }
    });
    assert!(changed > 30, "only {changed} names found");
    let loaded = notare_model::load_value(value.clone()).unwrap();
    let saved: Value = serde_json::from_str(&notare_model::save_string(&loaded.score)).unwrap();
    assert_eq!(value, saved);
}

fn schema() -> Value {
    serde_json::from_str(include_str!("../../../schema/v1/score.schema.json")).unwrap()
}

/// Follows a `$ref`, if there is one.
fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    match node["$ref"].as_str() {
        Some(target) => resolve(root, root.pointer(&target[1..]).expect("it is there")),
        None => node,
    }
}

/// The known names of a schema node, if it is an open list of names.
fn open_names(node: &Value) -> Option<Vec<&str>> {
    let names = node["anyOf"][0]["enum"].as_array()?;
    Some(names.iter().filter_map(Value::as_str).collect())
}

/// Goes through a score with the schema of each value in it.
fn walk(value: &mut Value, root: &Value, node: &Value, f: &mut impl FnMut(&mut Value, &Value)) {
    let node = resolve(root, node);
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                let field = &node["properties"][key];
                let field = if field.is_null() {
                    &node["additionalProperties"]
                } else {
                    field
                };
                walk(v, root, field, f);
            }
        }
        Value::Array(items) => {
            for v in items {
                walk(v, root, &node["items"], f);
            }
        }
        _ => {}
    }
    f(value, node);
}

/// The schema and the types list the same names.
#[test]
fn the_schema_knows_the_same_names() {
    let schema = schema();
    let at = |def: &str, path: &str| {
        let node = schema["$defs"][def].pointer(path).expect("it is there");
        let node = resolve(&schema, node);
        open_names(node)
            .unwrap_or_else(|| panic!("{def}{path} is not an open list"))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    macro_rules! same {
        ($($list:ident: $def:literal $path:literal,)+) => { $(
            let known: Vec<_> = $list::KNOWN.iter().map(|n| n.as_str().to_owned()).collect();
            assert_eq!(at($def, $path), known, stringify!($list));
        )+ };
    }
    same! {
        StaffType: "staff" "/properties/staffType",
        Clef: "clef" "",
        TimeSymbol: "time" "/properties/symbol",
        KeyMode: "key" "/properties/mode",
        BeamMode: "event" "/properties/beam",
        Articulation: "event" "/properties/articulations/items",
        Grace: "event" "/properties/grace",
        TremoloKind: "event" "/properties/tremolo/properties/kind",
        ArpeggioKind: "event" "/properties/arpeggio/properties/kind",
        AccidentalDisplay: "note" "/properties/accidental",
        Notehead: "notehead" "",
        BracketType: "bracket" "/properties/type",
        Feel: "tempo" "/properties/feel",
        BarlineType: "section" "/properties/barlines/items/properties/type",
        TextType: "text" "/properties/type",
        TupletBracket: "tuplet" "/properties/bracket",
        TupletNumber: "tuplet" "/properties/number",
    }
    let lines: Vec<_> = LineKind::ALL
        .iter()
        .map(|k| k.as_str().to_owned())
        .collect();
    let mut known = at("line", "/properties/type");
    known.sort();
    let mut lines = lines;
    lines.sort();
    assert_eq!(known, lines);
}
