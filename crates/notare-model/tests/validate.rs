//! Every problem `validate` looks for is found, at the right place.

use notare_model::{Score, load_value, validate};
use serde_json::{Value, json};

fn harbor_lights() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/harbor-lights.notare.json")).unwrap()
}

fn studio_session() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/studio-session.notare.json")).unwrap()
}

/// The issues of a score with one value replaced or added.
fn broken(mut value: Value, pointer: &str, new: Value) -> Vec<String> {
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = value
        .pointer_mut(parent)
        .unwrap_or_else(|| panic!("no {pointer}"));
    match parent {
        Value::Array(items) => items[key.parse::<usize>().unwrap()] = new,
        parent => parent[key] = new,
    }
    let score: Score = load_value(value).unwrap().score;
    validate(&score)
        .into_iter()
        .map(|i| format!("{}: {}", i.path, i.message))
        .collect()
}

#[test]
fn every_broken_reference_is_found() {
    let cases = [
        ("/instruments/1/id", json!("i-voice"), "duplicate id"),
        (
            "/instruments/1/staves/0/id",
            json!("s-voice"),
            "duplicate id",
        ),
        ("/arrangement/1/id", json!("a-intro"), "duplicate id"),
        ("/arrangement/1/sectionId", json!("x"), "unknown section"),
        (
            "/views/0/instruments/0",
            json!("x"),
            "/views/0/instruments: unknown instrument",
        ),
        (
            "/brackets/0/instruments/0",
            json!("x"),
            "/brackets/0/instruments: unknown instrument",
        ),
        (
            "/sections/sec-verse/lines/0/to",
            json!("x"),
            "/sections/sec-verse/lines/0: unknown event",
        ),
        (
            "/sections/sec-verse/lyrics/0/event",
            json!("x"),
            "/sections/sec-verse/lyrics/0: unknown event",
        ),
        (
            "/sections/sec-verse/texts/0/event",
            json!("x"),
            "/sections/sec-verse/texts/0: unknown event",
        ),
        (
            "/sections/sec-verse/texts/0",
            json!({ "id": "t", "type": "plain", "text": "x" }),
            "text needs an event",
        ),
        (
            "/sections/sec-verse/texts/0",
            json!({ "id": "t", "type": "plain", "text": "x", "staff": "x", "at": [0, 1] }),
            "unknown staff",
        ),
        (
            "/sections/sec-bridge/rehearsalMarks/0/id",
            json!("rm-a"),
            "duplicate id",
        ),
        (
            "/sections/sec-bridge/timeChanges/0/at",
            json!([0, 1]),
            "a time change must come after the start",
        ),
        (
            "/sections/sec-verse/staves/s-voice/tuplets/0/ratio",
            json!([3, 0]),
            "tuplet ratio must be positive",
        ),
        (
            "/sections/sec-verse/staves/s-voice/tuplets/0/to",
            json!("x"),
            "tuplet refers to an unknown event",
        ),
        (
            "/sections/sec-verse/staves/s-voice/tuplets/0/to",
            json!("v1"),
            "tuplet must run forwards",
        ),
        (
            "/sections/sec-verse/staves/s-voice/voices/0/1/id",
            json!("v1"),
            "duplicate event id",
        ),
        (
            "/sections/sec-verse/staves/s-voice/voices/0/1/dur",
            json!([0, 1]),
            "duration must be positive",
        ),
        (
            "/sections/sec-verse/staves/s-voice/voices/0/0/at",
            json!([-1, 4]),
            "position must not be negative",
        ),
        (
            "/sections/sec-verse/staves/s-voice/voices/0/1/at",
            json!([0, 1]),
            "event overlaps the one before it",
        ),
        (
            "/sections/sec-verse/staves/s-voice/voices",
            json!([[], [], [], [], []]),
            "more than 4 voices",
        ),
    ];
    for (pointer, new, expected) in cases {
        let issues = broken(harbor_lights(), pointer, new);
        assert!(
            issues.iter().any(|i| i.contains(expected)),
            "{pointer}: expected {expected:?}, found {issues:#?}"
        );
    }
}

#[test]
fn hidden_instruments_endings_and_staves_must_exist() {
    let mut score = load_value(harbor_lights()).unwrap().score;
    let section = &mut score.sections["sec-verse"];
    section.hidden_instruments.push("x".into());
    section.ending_of = Some("y".into());
    let content = section.staves["s-voice"].clone();
    section.staves.insert("z".into(), content);
    let messages: Vec<String> = validate(&score).into_iter().map(|i| i.message).collect();
    for expected in [
        "unknown instrument \"x\"",
        "unknown section \"y\"",
        "unknown staff id",
    ] {
        assert!(messages.iter().any(|m| m == expected), "{messages:#?}");
    }
}

/// Fields that need each other, or that leave no room for each other.
#[test]
fn every_contradiction_is_found() {
    let cases = [
        (
            "/instruments/1/staves/1/follows",
            json!("s-fl"),
            "follows another staff of its instrument",
        ),
        (
            "/instruments/1/staves/1/follows",
            json!("s-tab"),
            "follows another staff of its instrument",
        ),
        (
            "/instruments/1/staves/0/tuning/strings",
            json!([]),
            "a tuning needs strings",
        ),
        ("/chordDiagrams/1/id", json!("cd-d"), "duplicate id"),
        ("/chordDiagrams/1/barres/0/to", json!(7), "a barre must run"),
        (
            "/chordDiagrams/0/fingers",
            json!(["1", "2", "3", "4", null, null, null]),
            "more fingers",
        ),
        ("GROOVE/key/open", json!(true), "an open key has 0 fifths"),
        (
            "GROOVE/time/groups",
            json!([2, 3]),
            "must add up to its beats",
        ),
        ("GROOVE/tempo/swing/ratio", json!([2, 0]), "swing needs"),
        (
            "GROOVE/irregularBars/0/length",
            json!([0, 1]),
            "a bar must have a length",
        ),
        (
            "GROOVE/irregularBars/0/at",
            json!([-1, 4]),
            "must not start in the pick-up",
        ),
        (
            "GROOVE/instrumentChanges/0/instrument",
            json!("x"),
            "unknown instrument",
        ),
        (
            "GROOVE/chordSymbols/0/noChord",
            json!(true),
            "either a root or noChord",
        ),
        (
            "GROOVE/chordSymbols/0/root",
            json!(""),
            "either a root or noChord",
        ),
        (
            "GROOVE/chordSymbols/0/diagram",
            json!("x"),
            "unknown Chord Diagram",
        ),
        (
            "GROOVE/staves/s-tab",
            json!({ "voices": [[{ "id": "x", "at": [0, 1], "dur": [1, 1] }]] }),
            "holds no music of its own",
        ),
        (
            "GROOVE/staves/s-fl/cues/0/from",
            json!("s-fl"),
            "another staff",
        ),
        (
            "GROOVE/staves/s-fl/cues/0/dur",
            json!([0, 1]),
            "a position and a length",
        ),
        (
            "GROOVE/staves/s-fl/voices/0/4/tremolo/strokes",
            json!(6),
            "1 to 5 strokes",
        ),
        (
            "GROOVE/staves/s-pno-1/voices/0/3/tremolo",
            json!({ "kind": "withNext" }),
            "a next note as long as this one",
        ),
        (
            "GROOVE/staves/s-pno-1/voices/0/0/arpeggio/toStaff",
            json!("s-fl"),
            "another staff of its instrument",
        ),
        (
            "GROOVE/staves/s-gtr/voices/0/0/notes/0/string",
            json!(7),
            "no such string",
        ),
        (
            "GROOVE/staves/s-gtr/voices/0/1/notes/0/letRing",
            json!(true),
            "either tied or left to ring",
        ),
        (
            "GROOVE/staves/s-gtr/voices/0/0/notes/0/drum",
            json!("kick"),
            "either a pitch or a drum",
        ),
        (
            "GROOVE/staves/s-dr/voices/0/0/notes/0/drum",
            json!("x"),
            "unknown drum",
        ),
        ("GROOVE/lines/0/fromNote", json!("x"), "unknown note"),
        (
            "GROOVE/lines/1/toAfter",
            json!([5, 4]),
            "must start and end inside",
        ),
    ];
    for (pointer, new, expected) in cases {
        let pointer = pointer.replace("GROOVE", "/sections/sec-groove");
        let issues = broken(studio_session(), &pointer, new);
        assert!(
            issues.iter().any(|i| i.contains(expected)),
            "{pointer}: expected {expected:?}, found {issues:#?}"
        );
    }
}
