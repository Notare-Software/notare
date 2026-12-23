//! Adding, resizing and removing cue notes, on the winter-roads fixture. In
//! the verse the flute rests until bar 6 and has the cello in bars 4 and 5.

use notare_engine::edit::{Command, Document, EditError};
use notare_engine::input::{Effect, Marking, NoteInput, Popover, Range};
use notare_model::Fraction;

const VERSE: &str = "sec-verse";

fn bar(n: i64) -> Fraction {
    Fraction::new(n, 1)
}

fn open() -> Document {
    let text = include_str!("../../../fixtures/winter-roads.notare.json");
    Document::new(notare_model::load_str(text).unwrap().score)
}

fn add(staff: &str, from: &str, at: i64, dur: i64) -> Command {
    Command::AddCue {
        section: VERSE.into(),
        staff: staff.into(),
        from: from.into(),
        at: bar(at),
        dur: bar(dur),
    }
}

/// The cues of a staff in the verse, as (source, bar, bars).
fn cues(doc: &Document, staff: &str) -> Vec<(String, f64, f64)> {
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{issues:?}");
    let cues = &doc.score().sections[VERSE].staves[staff].cues;
    cues.iter()
        .map(|c| (c.from.clone(), c.at.to_f64(), c.dur.to_f64()))
        .collect()
}

fn cue(from: &str, at: f64, dur: f64) -> (String, f64, f64) {
    (from.to_owned(), at, dur)
}

fn selected(staves: &[&str], from: i64, to: i64) -> NoteInput {
    let mut input = NoteInput::default();
    input.cursor.range = Some(Range {
        section: VERSE.into(),
        staves: staves.iter().map(|s| (*s).to_owned()).collect(),
        from: bar(from),
        to: bar(to),
    });
    input
}

fn status(effect: Effect) -> String {
    match effect {
        Effect::Status(text) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn cues_that_meet_become_one() {
    let mut doc = open();
    assert_eq!(cues(&doc, "s-fl"), [cue("s-vc", 3.0, 2.0)]);
    doc.apply(add("s-fl", "s-vc", 1, 2)).unwrap();
    assert_eq!(cues(&doc, "s-fl"), [cue("s-vc", 1.0, 4.0)]);
    // Another instrument's stands on its own.
    doc.apply(add("s-fl", "s-cl", 0, 1)).unwrap();
    let both = [cue("s-cl", 0.0, 1.0), cue("s-vc", 1.0, 4.0)];
    assert_eq!(cues(&doc, "s-fl"), both);
    doc.undo();
    doc.undo();
    assert_eq!(cues(&doc, "s-fl"), [cue("s-vc", 3.0, 2.0)]);
}

#[test]
fn a_cue_stays_in_its_section_and_comes_from_another_staff() {
    let mut doc = open();
    doc.apply(add("s-cl", "s-vc", 7, 5)).unwrap();
    assert_eq!(cues(&doc, "s-cl"), [cue("s-vc", 7.0, 1.0)]);
    for bad in [
        add("s-fl", "s-fl", 0, 1),
        add("s-fl", "s-vc", 8, 1),
        add("s-fl", "s-vc", 1, 0),
    ] {
        assert!(matches!(doc.apply(bad), Err(EditError::Invalid(_))));
    }
    assert!(doc.apply(add("s-fl", "nobody", 0, 1)).is_err());
}

#[test]
fn a_typed_name_finds_the_instrument() {
    for (text, from) in [("Clarinet in Bb", "s-cl"), ("cl.", "s-cl"), ("cel", "s-vc")] {
        let mut doc = open();
        let mut input = selected(&["s-fl"], 0, 2);
        input.enter(&mut doc, Popover::Cue, text, false).unwrap();
        assert_eq!(cues(&doc, "s-fl")[0], cue(from, 0.0, 2.0), "{text}");
    }
    let mut doc = open();
    let mut input = selected(&["s-fl"], 0, 2);
    let mut refuse = |input: &mut NoteInput, text| input.enter(&mut doc, Popover::Cue, text, false);
    let error = refuse(&mut input, "Tuba").unwrap_err();
    assert_eq!(error, "“Tuba” is not an instrument of this score");
    let error = refuse(&mut input, "Flute").unwrap_err();
    assert_eq!(error, "Flute has no notes here");
    // The flute plays all of this bar.
    let error = refuse(&mut selected(&["s-fl"], 6, 7), "Cello").unwrap_err();
    assert_eq!(error, "Cue notes go over rests, and there are none here");
}

#[test]
fn the_choices_are_the_other_instruments() {
    let doc = open();
    let choices = selected(&["s-fl"], 0, 2).choices(doc.score(), Popover::Cue);
    let names: Vec<_> = choices.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["Clarinet in Bb", "Cello"]);
}

#[test]
fn copied_music_is_pasted_as_a_cue() {
    let mut doc = open();
    let clip = selected(&["s-cl"], 0, 3).copy(&doc).unwrap();
    // One bar selected gets all that was copied.
    let input = selected(&["s-fl"], 1, 2);
    assert!(matches!(
        input.paste_as_cue(&mut doc, &clip),
        Effect::Edited(_)
    ));
    assert_eq!(cues(&doc, "s-fl")[0], cue("s-cl", 0.0, 3.0));
    // A longer selection gets the part under it.
    doc.undo();
    let input = selected(&["s-fl"], 1, 5);
    input.paste_as_cue(&mut doc, &clip);
    assert_eq!(cues(&doc, "s-fl")[0], cue("s-cl", 1.0, 2.0));
    // Elsewhere the clarinet plays something else.
    let input = selected(&["s-fl"], 4, 5);
    let why = status(input.paste_as_cue(&mut doc, &clip));
    assert!(
        why.starts_with("A cue plays along with its source"),
        "{why}"
    );
}

#[test]
fn selected_music_goes_to_the_players_who_rest() {
    let mut doc = open();
    let input = selected(&["s-cl"], 0, 2);
    let readers = input.cue_readers(doc.score()).unwrap();
    let rests: Vec<_> = readers.iter().map(|r| (r.name.as_str(), r.rests)).collect();
    assert_eq!(rests, [("Flute", true), ("Cello", false)]);
    input.add_cues(&mut doc, &["s-fl".into()]);
    assert_eq!(cues(&doc, "s-fl")[0], cue("s-cl", 0.0, 2.0));
    // The flute has nothing to show there.
    assert_eq!(selected(&["s-fl"], 0, 2).cue_readers(doc.score()), None);
}

#[test]
fn a_cue_is_resized_written_again_and_deleted() {
    let mut doc = open();
    let mark = Marking::Cue("s-fl".into(), "cue1".into());
    let mut input = NoteInput::default();
    input.resize_cue(&mut doc, VERSE, &mark, false, Fraction::new(5, 2));
    input.resize_cue(&mut doc, VERSE, &mark, true, Fraction::new(9, 2));
    assert_eq!(cues(&doc, "s-fl"), [cue("s-vc", 2.5, 2.0)]);
    // The end does not pass the start.
    let same = input.resize_cue(&mut doc, VERSE, &mark, true, Fraction::new(5, 2));
    assert!(matches!(same, Effect::State));

    let (popover, text) = input.reopen(doc.score(), VERSE, &mark).unwrap();
    assert_eq!((popover, text.as_str()), (Popover::Cue, "Cello"));
    input
        .rewrite(&mut doc, VERSE, &mark, "Clarinet in Bb")
        .unwrap();
    assert_eq!(cues(&doc, "s-fl"), [cue("s-cl", 2.5, 2.0)]);
    let mark = Marking::Cue(
        "s-fl".into(),
        doc.score().sections[VERSE].staves["s-fl"].cues[0]
            .id
            .clone(),
    );
    input.rewrite(&mut doc, VERSE, &mark, "").unwrap();
    assert_eq!(cues(&doc, "s-fl"), []);
}
