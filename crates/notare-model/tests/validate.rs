//! Every problem `validate` looks for is found, at the right place.

use notare_model::{Score, load_value, validate};
use serde_json::{Value, json};

fn harbor_lights() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/harbor-lights.notare.json")).unwrap()
}

/// The issues of the fixture with one value replaced.
fn broken(pointer: &str, new: Value) -> Vec<String> {
    let mut value = harbor_lights();
    *value
        .pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no {pointer}")) = new;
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
        let issues = broken(pointer, new);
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
