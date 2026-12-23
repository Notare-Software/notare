//! Which Chord Diagram an instrument shows, and choosing another.

use notare_engine::diagrams::{Shape, built_in, shape_for};
use notare_engine::edit::{Command, Document, parse_chord};
use notare_engine::templates::{self, Template, new_score};
use notare_model::{Fraction, Tuning};

const GUITAR: &str = "i-acoustic-guitar";
const UKE: &str = "i-ukulele";

fn at(beat: i64) -> Fraction {
    Fraction::new(beat, 4)
}

/// A guitar and a ukulele, with these chords on the beats.
fn chords(names: &[&str]) -> (Document, String) {
    let mut doc = Document::new(new_score(Template::Blank, "T"));
    for name in ["Acoustic Guitar", "Ukulele"] {
        let instrument = templates::instrument(name).unwrap();
        doc.apply(Command::AddInstrument { instrument }).unwrap();
    }
    let section = doc.score().arrangement[0].section_id.clone();
    for (beat, name) in (0..).zip(names) {
        doc.apply(Command::SetChordSymbol {
            section: section.clone(),
            at: at(beat),
            chord: parse_chord(name),
        })
        .unwrap();
    }
    (doc, section)
}

/// The frets on every chord, from the lowest string.
fn shown(doc: &Document, section: &str, instrument: &str) -> Vec<String> {
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{issues:#?}");
    let score = doc.score();
    let instrument = score.instruments.iter().find(|i| i.id == instrument);
    let fret = |f: &Option<u8>| f.map_or("x".into(), |f| f.to_string());
    let symbols = score.sections[section].chord_symbols.iter();
    symbols
        .map(|c| {
            let shape = shape_for(score, instrument.unwrap(), c);
            shape.map_or("-".into(), |s| s.frets.iter().rev().map(fret).collect())
        })
        .collect()
}

fn shape(frets: &str) -> Shape {
    Shape {
        frets: frets
            .chars()
            .rev()
            .map(|c| c.to_digit(10).map(|f| f as u8))
            .collect(),
        ..Default::default()
    }
}

fn choose(section: &str, beat: i64, instrument: &str, frets: &str, everywhere: bool) -> Command {
    Command::SetChordDiagram {
        section: section.into(),
        at: at(beat),
        instrument: instrument.into(),
        shape: Some(shape(frets)),
        everywhere,
    }
}

#[test]
fn each_instrument_has_its_own_shapes() {
    let (doc, section) = chords(&["C", "G7", "N.C.", "Calt"]);
    assert_eq!(
        shown(&doc, &section, GUITAR),
        ["x32010", "320001", "-", "-"]
    );
    assert_eq!(shown(&doc, &section, UKE), ["0003", "0212", "-", "-"]);
}

#[test]
fn a_shape_for_one_chord_or_for_all() {
    let (mut doc, section) = chords(&["G", "C", "G", "G"]);
    doc.apply(choose(&section, 2, GUITAR, "355433", false))
        .unwrap();
    let guitar = ["320003", "x32010", "355433", "320003"];
    assert_eq!(shown(&doc, &section, GUITAR), guitar);
    assert_eq!(shown(&doc, &section, UKE)[2], "0232", "not on a ukulele");

    // Everywhere replaces the one chosen alone, and leaves the ukulele's.
    doc.apply(choose(&section, 0, UKE, "4232", true)).unwrap();
    doc.apply(choose(&section, 0, GUITAR, "320033", true))
        .unwrap();
    let guitar = ["320033", "x32010", "320033", "320033"];
    assert_eq!(shown(&doc, &section, GUITAR), guitar);
    assert_eq!(shown(&doc, &section, UKE)[3], "4232");

    // Back to the usual shape: nothing is stored for the guitar.
    doc.apply(Command::SetChordDiagram {
        section: section.clone(),
        at: at(3),
        instrument: GUITAR.into(),
        shape: None,
        everywhere: true,
    })
    .unwrap();
    assert_eq!(shown(&doc, &section, GUITAR)[0], "320003");
    assert_eq!(doc.score().chord_diagrams.len(), 1);
    doc.undo();
    assert_eq!(shown(&doc, &section, GUITAR), guitar);
}

#[test]
fn a_chord_without_a_built_in_shape_gets_one() {
    let (mut doc, section) = chords(&["Calt", "Calt"]);
    doc.apply(choose(&section, 0, GUITAR, "x3234x", true))
        .unwrap();
    assert_eq!(shown(&doc, &section, GUITAR), ["x3234x", "x3234x"]);
}

#[test]
fn transposing_takes_the_new_chords_shape() {
    let (mut doc, section) = chords(&["G", "G"]);
    doc.apply(choose(&section, 1, GUITAR, "355433", false))
        .unwrap();
    doc.apply(Command::TransposeSection {
        section: section.clone(),
        semitones: 2,
        flip: false,
    })
    .unwrap();
    assert_eq!(shown(&doc, &section, GUITAR), ["x02220", "x02220"]);
}

/// A diagram made without a capo is for another chord once there is one.
#[test]
fn a_capo_changes_the_shapes() {
    let (mut doc, section) = chords(&["D", "D"]);
    doc.apply(choose(&section, 0, GUITAR, "x54232", true))
        .unwrap();
    let tuning = doc.score().instruments[0].staves[0].tuning.clone().unwrap();
    doc.apply(Command::SetTuning {
        instrument: GUITAR.into(),
        tuning: Tuning { capo: 2, ..tuning },
    })
    .unwrap();
    assert_eq!(shown(&doc, &section, GUITAR), ["x32010", "x32010"]);
}

#[test]
fn diagrams_need_strings() {
    let (mut doc, section) = chords(&["C"]);
    let instrument = templates::instrument("Voice").unwrap();
    doc.apply(Command::AddInstrument { instrument }).unwrap();
    let voice = doc.score().instruments[2].id.clone();
    let show = |instrument: &str| Command::SetChordDiagrams {
        instrument: instrument.into(),
        on: true,
    };
    assert!(doc.apply(show(&voice)).is_err());
    doc.apply(show(GUITAR)).unwrap();
    assert!(doc.score().instruments[0].show_chord_diagrams);
    for frets in ["xxxxxx", "0003"] {
        assert!(doc.apply(choose(&section, 0, GUITAR, frets, true)).is_err());
    }
    assert!(
        doc.apply(choose(&section, 1, GUITAR, "x32010", true))
            .is_err()
    );
}

/// The fixture's guitar has its capo on fret 2: its D is played as a C.
#[test]
fn the_studio_session_guitar() {
    let text = include_str!("../../../fixtures/studio-session.notare.json");
    let score = notare_model::load_str(text).unwrap().score;
    let guitar = score.instruments.iter().find(|i| i.id == "i-gtr").unwrap();
    let tuning = guitar.staves[0].tuning.as_ref().unwrap();
    let d = parse_chord("D").unwrap();
    assert_eq!(
        shape_for(&score, guitar, &d),
        built_in(&d, tuning).into_iter().next()
    );
}
