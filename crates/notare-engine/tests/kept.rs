//! Edits keep what the format holds, also where no key or button makes it yet:
//! what hangs on a note goes with it, and nothing is left pointing at
//! something that is gone.

use notare_engine::bars::section_bars;
use notare_engine::edit::{Command, Document, EditError, EntryMode, Loc, Passage};
use notare_model::{Event, Fraction, Pitch, Score, Section, Step, TremoloKind};

const GROOVE: &str = "sec-groove";

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn studio_session() -> Score {
    notare_model::load_str(include_str!("../../../fixtures/studio-session.notare.json"))
        .unwrap()
        .score
}

fn open() -> Document {
    Document::new(studio_session())
}

/// Applies a command and checks that the score is still in order. Returns the
/// id of the event it wrote.
fn apply(doc: &mut Document, command: Command) -> String {
    let label = command.label();
    let out = doc
        .apply(command)
        .unwrap_or_else(|e| panic!("{label}: {e}"));
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{label}: {issues:#?}");
    out.event.map_or(String::new(), |e| e.1)
}

fn groove(doc: &Document) -> &Section {
    &doc.score().sections[GROOVE]
}

fn events<'a>(doc: &'a Document, staff: &str) -> &'a [Event] {
    &groove(doc).staves[staff].voices[0]
}

fn event<'a>(doc: &'a Document, id: &str) -> &'a Event {
    groove(doc)
        .staves
        .values()
        .flat_map(|c| c.voices.iter().flatten())
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

fn passage(staves: &[&str], from: Fraction, to: Fraction) -> Passage {
    Passage {
        section: GROOVE.into(),
        staves: staves.iter().map(|s| (*s).to_owned()).collect(),
        voice: None,
        from,
        to,
    }
}

#[test]
fn a_note_keeps_its_marks_when_its_length_changes() {
    let mut doc = open();
    let before = event(&doc, "g4").clone();
    let id = apply(
        &mut doc,
        Command::SetDuration {
            section: GROOVE.into(),
            event: "g4".into(),
            dur: f(1, 8),
        },
    );
    let after = event(&doc, &id);
    assert_eq!(after.dur, f(1, 8));
    assert_eq!(after.notes, before.notes, "fingering, string and id");
    assert_eq!(after.articulations, before.articulations);

    let before = event(&doc, "f5").clone();
    let id = apply(
        &mut doc,
        Command::SetDuration {
            section: GROOVE.into(),
            event: "f5".into(),
            dur: f(1, 4),
        },
    );
    assert_eq!(event(&doc, &id).tremolo, before.tremolo);
    let mut lines = groove(&doc).lines.iter();
    let gliss = lines.find(|l| l.id == "l1").unwrap();
    assert_eq!(gliss.from_note.as_deref(), Some("n1"));

    let drum = event(&doc, "d1").clone();
    let id = apply(
        &mut doc,
        Command::SetDuration {
            section: GROOVE.into(),
            event: "d1".into(),
            dur: f(1, 16),
        },
    );
    assert_eq!(event(&doc, &id).notes, drum.notes);
}

/// A chord that is written as tied pieces has its arpeggio and fingering on
/// the first, and rings on from the last.
#[test]
fn marks_go_to_the_right_piece_of_a_tied_note() {
    let mut doc = open();
    apply(
        &mut doc,
        Command::MoveInTime {
            section: GROOVE.into(),
            events: vec!["g7".into()],
            by: f(-1, 4),
        },
    );
    let all = events(&doc, "s-gtr");
    let first = all.iter().position(|e| e.id == "g7").unwrap();
    let pieces = &all[first..];
    assert!(pieces.len() > 1, "it crosses a barline");
    let (last, ahead) = pieces.split_last().unwrap();
    assert!(ahead.iter().all(|e| e.notes[0].tie && !e.notes[0].let_ring));
    assert!(last.notes[0].let_ring && !last.notes[0].tie);
    assert!(pieces.iter().all(|e| e.notes[0].string == Some(4)));
    // The rit. starts a half note into it, which is in the second piece.
    let rit = groove(&doc).lines.iter().find(|l| l.id == "l5").unwrap();
    let from = event(&doc, &rit.from);
    assert_eq!(from.at + rit.from_after.unwrap(), f(9, 4) + f(1, 2));
}

#[test]
fn a_tremolo_between_two_notes_needs_both() {
    let mut doc = open();
    assert_eq!(
        event(&doc, "p2").tremolo.as_ref().unwrap().kind,
        TremoloKind::WithNext
    );
    apply(
        &mut doc,
        Command::DeleteEvent {
            section: GROOVE.into(),
            event: "p3".into(),
        },
    );
    assert_eq!(event(&doc, "p2").tremolo, None);
    doc.undo();
    assert_eq!(doc.score(), &studio_session());
}

#[test]
fn deleting_bars_moves_what_comes_after() {
    let mut doc = open();
    apply(
        &mut doc,
        Command::DeleteBars {
            section: GROOVE.into(),
            from: f(0, 1),
            to: f(1, 1),
        },
    );
    let s = groove(&doc);
    assert_eq!(s.irregular_bars[0].at, f(1, 1));
    assert_eq!(s.instrument_changes[0].at, f(3, 2));
    assert_eq!(s.staves["s-fl"].cues[0].at, f(1, 1));
    let lengths: Vec<_> = section_bars(s).iter().map(|b| b.length).collect();
    assert_eq!(lengths, [f(1, 1), f(1, 2), f(1, 1)]);

    // The irregular bar itself: the cue loses that much of its length.
    let mut doc = open();
    apply(
        &mut doc,
        Command::DeleteBars {
            section: GROOVE.into(),
            from: f(5, 2),
            to: f(7, 2),
        },
    );
    let s = groove(&doc);
    assert_eq!(s.staves["s-fl"].cues[0].dur, f(1, 2));
    assert!(s.instrument_changes.is_empty());
    assert_eq!(section_bars(s).last().unwrap().length, f(1, 2));
    assert!(!section_bars(s).last().unwrap().is_short());
}

#[test]
fn a_copy_brings_cues_and_note_ids() {
    let mut doc = open();
    apply(
        &mut doc,
        Command::CopyPassage {
            passage: passage(&["s-fl", "s-gtr"], f(1, 1), f(3, 1)),
            to_section: "sec-vamp".into(),
            to_staves: vec!["s-fl".into(), "s-gtr".into()],
            at: f(5, 4),
        },
    );
    let vamp = &doc.score().sections["sec-vamp"];
    assert_eq!(vamp.staves["s-fl"].cues[0].at, f(9, 4));
    let gliss = vamp
        .lines
        .iter()
        .find(|l| l.line_type == "glissando")
        .unwrap();
    assert_eq!(gliss.from_note.as_deref(), Some("n1"));
    assert_eq!(gliss.to_note.as_deref(), Some("n2"));
}

#[test]
fn a_staff_that_follows_another_takes_no_notes() {
    let mut doc = open();
    let c = Pitch {
        step: Step::C,
        alter: 0,
        octave: 4,
    };
    let place = Command::PlaceEvent {
        loc: Loc {
            section: GROOVE.into(),
            staff: "s-tab".into(),
            voice: 0,
        },
        at: f(0, 1),
        dur: f(1, 4),
        pitches: vec![c],
        mode: EntryMode::Overwrite,
    };
    assert!(matches!(doc.apply(place), Err(EditError::Invalid(_))));
    // Copying the whole system leaves it out.
    let all = ["s-fl", "s-gtr", "s-tab", "s-pno-1", "s-pno-2", "s-dr"];
    apply(
        &mut doc,
        Command::CopyPassage {
            passage: passage(&all, f(0, 1), f(1, 1)),
            to_section: GROOVE.into(),
            to_staves: all.iter().map(|s| (*s).to_owned()).collect(),
            at: f(1, 1),
        },
    );
    assert!(!groove(&doc).staves.contains_key("s-tab"));
}

#[test]
fn removing_an_instrument_takes_what_points_at_it() {
    let mut doc = open();
    for id in ["i-gtr", "i-fl"] {
        apply(&mut doc, Command::RemoveInstrument { id: id.into() });
    }
    assert!(groove(&doc).instrument_changes.is_empty());
    let mut doc = open();
    apply(&mut doc, Command::RemoveInstrument { id: "i-gtr".into() });
    assert!(groove(&doc).staves["s-fl"].cues.is_empty());
}

#[test]
fn transposing_leaves_drums_and_open_keys_alone() {
    let mut doc = open();
    let drums = events(&doc, "s-dr").to_vec();
    for section in [GROOVE, "sec-vamp"] {
        apply(
            &mut doc,
            Command::TransposeSection {
                section: section.into(),
                semitones: 2,
                flip: false,
            },
        );
    }
    assert_eq!(events(&doc, "s-dr"), drums);
    let vamp = &doc.score().sections["sec-vamp"];
    assert_eq!((vamp.key.open, vamp.key.fifths), (true, 0));
    assert_eq!(vamp.chord_symbols[0].root, "D");
    let groove = groove(&doc);
    assert_eq!(groove.key.fifths, 4);
    assert_eq!(groove.chord_symbols[2].diagram, None);
    assert!(groove.chord_symbols[3].no_chord);
    // A drum has no pitch to change either.
    let up = Command::SetPitch {
        section: GROOVE.into(),
        event: "d1".into(),
        note: 0,
        pitch: Pitch {
            step: Step::C,
            alter: 0,
            octave: 4,
        },
    };
    assert_eq!(
        doc.apply(up),
        Err(EditError::Invalid("a drum has no pitch"))
    );
}

/// A long irregular bar goes on past a full bar of its meter; notes in it are
/// split as if the beats started again.
#[test]
fn notes_can_be_typed_all_through_a_long_bar() {
    let mut score = studio_session();
    score.sections[GROOVE].irregular_bars[0].length = f(3, 2);
    let mut doc = Document::new(score);
    let long = section_bars(groove(&doc))[2];
    assert_eq!((long.start, long.length), (f(2, 1), f(3, 2)));
    for k in 0..12 {
        apply(
            &mut doc,
            Command::PlaceEvent {
                loc: Loc {
                    section: GROOVE.into(),
                    staff: "s-pno-1".into(),
                    voice: 0,
                },
                at: f(2, 1) + f(k, 8),
                dur: f(3, 8),
                pitches: vec![Pitch {
                    step: Step::A,
                    alter: 0,
                    octave: 4,
                }],
                mode: EntryMode::Overwrite,
            },
        );
    }
}

#[test]
fn a_drum_staff_takes_no_pitches() {
    let mut doc = open();
    let c4 = Pitch {
        step: Step::C,
        alter: 0,
        octave: 4,
    };
    let refused = Err(EditError::Invalid("a drum staff takes drums, not pitches"));
    let before = doc.score().clone();
    let place = Command::PlaceEvent {
        loc: Loc {
            section: GROOVE.into(),
            staff: "s-dr".into(),
            voice: 0,
        },
        at: Fraction::new(0, 1),
        dur: Fraction::new(1, 4),
        pitches: vec![c4],
        mode: EntryMode::Overwrite,
    };
    assert_eq!(doc.apply(place).map(|_| ()), refused);
    let add = Command::AddPitch {
        section: GROOVE.into(),
        event: "d1".into(),
        pitch: c4,
    };
    assert_eq!(doc.apply(add).map(|_| ()), refused);
    assert_eq!(*doc.score(), before);
}
