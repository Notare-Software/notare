//! A player who changes instrument, on the winter-roads fixture: flute,
//! clarinet and cello, with a piccolo in the Last Verse.

use notare_engine::edit::{Command, Document, EditError, Loc};
use notare_engine::input::{
    Caret, Effect, Gallery, KeyCode, KeyPress, Marking, NoteInput, PadKey, Range,
};
use notare_engine::templates;
use notare_model::{Clef, ClefChange, Fraction, InstrumentChange, Pitch, Section, Step};

const VERSE: &str = "sec-verse";

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn open() -> Document {
    let text = include_str!("../../../fixtures/winter-roads.notare.json");
    Document::new(notare_model::load_str(text).unwrap().score)
}

fn change(at: Fraction, until: Option<Fraction>, to: Option<&str>) -> Command {
    Command::ChangeInstrument {
        section: VERSE.into(),
        player: "i-fl".into(),
        at,
        until,
        to: to.map(|name| templates::instrument(name).unwrap()),
    }
}

fn verse(doc: &Document) -> &Section {
    &doc.score().sections[VERSE]
}

/// The changes of the verse, as (position, name).
fn changes(doc: &Document) -> Vec<(Fraction, &str)> {
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{issues:?}");
    let changes = verse(doc).instrument_changes.iter();
    changes.map(|c| (c.at, c.name.as_str())).collect()
}

#[test]
fn a_change_lasts_until_the_section_ends_or_the_passage_does() {
    let mut doc = open();
    doc.apply(change(f(5, 1), None, Some("Piccolo"))).unwrap();
    assert_eq!(changes(&doc), [(f(5, 1), "Piccolo")]);
    let stored: &InstrumentChange = &verse(&doc).instrument_changes[0];
    assert_eq!(stored.short_name.as_deref(), Some("Picc."));
    assert_eq!(stored.transposition.as_ref().unwrap().chromatic, 12);
    doc.undo();

    doc.apply(change(f(5, 1), Some(f(6, 1)), Some("Piccolo")))
        .unwrap();
    assert_eq!(changes(&doc), [(f(5, 1), "Piccolo"), (f(6, 1), "Flute")]);
    // To the end of the section, nothing has to come back.
    doc.undo();
    doc.apply(change(f(5, 1), Some(f(8, 1)), Some("Piccolo")))
        .unwrap();
    assert_eq!(changes(&doc), [(f(5, 1), "Piccolo")]);
    // Inside it, the passage returns to what was there.
    doc.apply(change(f(6, 1), Some(f(7, 1)), Some("Alto Flute")))
        .unwrap();
    assert_eq!(
        changes(&doc),
        [
            (f(5, 1), "Piccolo"),
            (f(6, 1), "Alto Flute"),
            (f(7, 1), "Piccolo")
        ]
    );
    // One over all of them takes their place.
    doc.apply(change(f(4, 1), Some(f(8, 1)), Some("Alto Flute")))
        .unwrap();
    assert_eq!(changes(&doc), [(f(4, 1), "Alto Flute")]);
    doc.apply(change(f(4, 1), None, None)).unwrap();
    assert!(changes(&doc).is_empty());
}

#[test]
fn going_back_early_or_to_the_same_instrument_leaves_no_spare_change() {
    let mut doc = open();
    doc.apply(change(f(5, 1), None, Some("Flute"))).unwrap();
    assert!(changes(&doc).is_empty());
    doc.apply(change(f(2, 1), Some(f(6, 1)), Some("Piccolo")))
        .unwrap();
    doc.apply(change(f(4, 1), None, Some("Flute"))).unwrap();
    assert_eq!(changes(&doc), [(f(2, 1), "Piccolo"), (f(4, 1), "Flute")]);
    // Without the change, the way back has nothing to come back from.
    doc.apply(change(f(2, 1), None, None)).unwrap();
    assert!(changes(&doc).is_empty());
}

#[test]
fn the_clef_follows_the_instrument_and_returns() {
    let mut doc = open();
    let cello = |at, until, to: Option<&str>| Command::ChangeInstrument {
        section: VERSE.into(),
        player: "i-vc".into(),
        at,
        until,
        to: to.map(|name| templates::instrument(name).unwrap()),
    };
    let clefs = |doc: &Document| -> Vec<(Fraction, Clef)> {
        let clefs = &verse(doc).staves["s-vc"].clef_changes;
        clefs.iter().map(|c: &ClefChange| (c.at, c.clef)).collect()
    };
    doc.apply(cello(f(2, 1), Some(f(4, 1)), Some("Violin")))
        .unwrap();
    assert_eq!(
        clefs(&doc),
        [(f(2, 1), Clef::Treble), (f(4, 1), Clef::Bass)]
    );
    doc.apply(cello(f(2, 1), None, None)).unwrap();
    assert!(clefs(&doc).is_empty());
    assert!(changes(&doc).is_empty());
    // At the start of the section, too.
    doc.apply(cello(f(0, 1), Some(f(1, 1)), Some("Viola")))
        .unwrap();
    assert_eq!(clefs(&doc), [(f(0, 1), Clef::Alto), (f(1, 1), Clef::Bass)]);
}

#[test]
fn some_instruments_cannot_change() {
    let mut doc = open();
    for name in ["Piano", "Drum Kit"] {
        let refused = doc.apply(change(f(0, 1), None, Some(name)));
        assert!(matches!(refused, Err(EditError::Invalid(_))), "{name}");
    }
    assert!(doc.apply(change(f(8, 1), None, Some("Piccolo"))).is_err());
    let names = templates::changes_for(&doc.score().instruments[0]);
    // Their own, then the other woodwinds.
    assert_eq!(names[..4], ["Flute", "Piccolo", "Alto Flute", "Oboe"]);
    assert_eq!(names.iter().filter(|n| *n == "Flute").count(), 1);
    assert!(names.iter().any(|n| n == "Violin"));
    assert!(!names.iter().any(|n| n == "Piano" || n == "Drum Kit"));
    let drums = templates::instrument("Drum Kit").unwrap();
    assert!(templates::changes_for(&drums).is_empty());
}

#[test]
fn deleting_bars_keeps_the_way_back() {
    let mut doc = open();
    doc.apply(change(f(2, 1), Some(f(4, 1)), Some("Piccolo")))
        .unwrap();
    let delete = |from, to| Command::DeleteBars {
        section: VERSE.into(),
        from,
        to,
    };
    doc.apply(delete(f(3, 1), f(5, 1))).unwrap();
    assert_eq!(changes(&doc), [(f(2, 1), "Piccolo"), (f(3, 1), "Flute")]);
    // With the whole passage gone, so are its changes.
    doc.apply(delete(f(2, 1), f(3, 1))).unwrap();
    assert!(changes(&doc).is_empty());
}

#[test]
fn an_ending_starts_on_the_instrument_in_use() {
    let mut doc = open();
    doc.apply(change(f(5, 1), None, Some("Piccolo"))).unwrap();
    doc.apply(Command::EndingsFromBars {
        section: VERSE.into(),
        from: f(6, 1),
        count: 2,
    })
    .unwrap();
    let endings = doc.score().sections.values();
    let endings: Vec<_> = endings
        .filter(|s| s.ending_of.as_deref() == Some(VERSE))
        .map(|s| (s.instrument_changes[0].at, &s.instrument_changes[0].name))
        .collect();
    let piccolo = "Piccolo".to_owned();
    assert_eq!(endings, [(f(0, 1), &piccolo), (f(0, 1), &piccolo)]);
}

#[test]
fn a_new_name_reaches_the_change_back() {
    let mut doc = open();
    doc.apply(change(f(2, 1), Some(f(4, 1)), Some("Piccolo")))
        .unwrap();
    doc.apply(Command::RenameInstrument {
        id: "i-fl".into(),
        name: "Flute 1".into(),
        short_name: Some("Fl. 1".into()),
    })
    .unwrap();
    assert_eq!(changes(&doc), [(f(2, 1), "Piccolo"), (f(4, 1), "Flute 1")]);
}

fn pick(doc: &mut Document, input: &mut NoteInput, name: &str) -> Effect {
    let items = input.items(doc.score(), Gallery::InstrumentChange);
    let index = items.iter().position(|n| n == name).expect(name);
    input.pick(doc, Gallery::InstrumentChange, index)
}

#[test]
fn the_list_changes_a_passage_and_delete_takes_it_away() {
    let mut doc = open();
    let mut input = NoteInput::default();
    assert!(matches!(
        input.instrument_changes(doc.score()),
        Effect::Status(_)
    ));
    input.cursor.range = Some(Range {
        section: VERSE.into(),
        staves: vec!["s-fl".into()],
        from: f(5, 1),
        to: f(7, 1),
    });
    assert_eq!(
        input.instrument_changes(doc.score()),
        Effect::Gallery(Gallery::InstrumentChange)
    );
    let done = pick(&mut doc, &mut input, "Piccolo");
    assert!(matches!(done, Effect::Edited(_)), "{done:?}");
    assert_eq!(changes(&doc), [(f(5, 1), "Piccolo"), (f(7, 1), "Flute")]);
    let marking = Marking::Instrument("s-fl".into(), f(5, 1));
    input.rewrite(&mut doc, VERSE, &marking, "").unwrap();
    assert!(changes(&doc).is_empty());
}

#[test]
fn typed_notes_are_read_on_the_instrument_in_use() {
    let mut doc = open();
    doc.apply(change(f(1, 1), Some(f(2, 1)), Some("Alto Flute")))
        .unwrap();
    let mut input = NoteInput::default();
    input.prefs.instrument_pitch = true;
    let loc = Loc {
        section: VERSE.into(),
        staff: "s-fl".into(),
        voice: 0,
    };
    let pitch = |step, octave| Pitch {
        step,
        alter: 0,
        octave,
    };
    let score = doc.score();
    // An alto flute sounds a fourth lower than written, and reads C major
    // where the flute reads G major.
    let written = pitch(Step::C, 5);
    assert_eq!(
        input.to_stored(score, &loc, f(1, 1), written),
        pitch(Step::G, 4)
    );
    assert_eq!(input.to_stored(score, &loc, f(2, 1), written), written);
    assert_eq!(input.shown_key(score, &loc, f(0, 1)), 1);
    assert_eq!(input.shown_key(score, &loc, f(1, 1)), 0);
    input.start(Caret {
        loc,
        at: f(1, 1),
        pitch: Some(written),
    });
    let press = |code| KeyPress::plain(code);
    input.key(&mut doc, press(KeyCode::Pad(PadKey::Digit(4))));
    input.key(&mut doc, press(KeyCode::Letter('f')));
    let typed = &verse(&doc).staves["s-fl"].voices[0];
    let typed = typed.iter().find(|e| e.at == f(1, 1)).unwrap();
    // F, without the sharp of the flute's key, sounds as C.
    assert_eq!(typed.notes[0].pitch().unwrap().step, Step::C);
    assert_eq!(typed.notes[0].pitch().unwrap().alter, 0);
}
