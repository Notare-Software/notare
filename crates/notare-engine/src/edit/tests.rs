//! Tests of the commands together, on the fixture scores.

use notare_model::{Event, Grace, Key, Pitch, Step};

use super::endings::endings_of;
use super::place::plain_values;
use super::sections::NEW_SECTION_BARS;
use super::*;
use crate::bars;

fn morning_song() -> Score {
    notare_model::load_str(include_str!(
        "../../../../fixtures/morning-song.notare.json"
    ))
    .unwrap()
    .score
}

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn p(step: Step, octave: i8) -> Pitch {
    Pitch {
        step,
        alter: 0,
        octave,
    }
}

fn voice<'a>(score: &'a Score, section: &str, staff: &str, v: usize) -> &'a [Event] {
    &score.sections[section].staves[staff].voices[v]
}

fn loc(section: &str, staff: &str) -> Loc {
    Loc {
        section: section.into(),
        staff: staff.into(),
        voice: 0,
    }
}

fn assert_valid(score: &Score) {
    let issues = notare_model::validate(score);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn undo_and_redo_restore_the_score() {
    let original = morning_song();
    let mut doc = Document::new(original.clone());
    doc.apply(Command::RenameSection {
        section: "sec-verse".into(),
        name: "Verse 1".into(),
    })
    .unwrap();
    assert!(doc.is_dirty());
    assert_eq!(doc.undo_label(), Some("Rename section"));
    assert_eq!(doc.undo(), Some("Rename section"));
    assert_eq!(doc.score(), &original);
    doc.redo();
    assert_eq!(doc.score().sections["sec-verse"].name, "Verse 1");
    doc.mark_saved();
    assert!(!doc.is_dirty());
}

#[test]
fn failed_commands_change_nothing() {
    let mut doc = Document::new(morning_song());
    let err = doc
        .apply(Command::SetKey {
            section: "sec-verse".into(),
            key: Key {
                fifths: 9,
                ..Default::default()
            },
        })
        .unwrap_err();
    assert!(matches!(err, EditError::Invalid(_)));
    assert_eq!(doc.undo_label(), None);
    assert_eq!(doc.revision(), 0);
}

#[test]
fn overwrite_replaces_and_splits_at_barlines() {
    let mut score = morning_song();
    // A half note on beat 4 of the first full bar (bar 1 runs 1/4..5/4).
    let out = apply(
        &mut score,
        Command::PlaceEvent {
            loc: loc("sec-verse", "s-voice"),
            at: f(1, 1),
            dur: f(1, 2),
            pitches: vec![p(Step::C, 5)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    assert_eq!(out.next_at, Some(f(3, 2)));
    let v = voice(&score, "sec-verse", "s-voice", 0);
    let new: Vec<_> = v
        .iter()
        .filter(|e| e.at >= f(1, 1) && e.at < f(3, 2))
        .collect();
    assert_eq!(new.len(), 2, "{new:?}");
    assert_eq!(new[0].dur, f(1, 4));
    assert!(new[0].notes[0].tie);
    assert_eq!(new[1].at, f(5, 4));
    assert!(!new[1].notes[0].tie);
    // The triplet at 5/4 was overwritten whole, with its slur and lyrics.
    assert!(
        score.sections["sec-verse"].staves["s-voice"]
            .tuplets
            .is_empty()
    );
    assert!(score.sections["sec-verse"].lines.is_empty());
    assert!(!v.iter().any(|e| e.id == "e5"));
    assert_valid(&score);
}

#[test]
fn overwrite_shortens_the_note_before() {
    let mut score = morning_song();
    // e2 is a half note at 1/4; write a quarter at 2/4.
    apply(
        &mut score,
        Command::PlaceEvent {
            loc: loc("sec-verse", "s-voice"),
            at: f(1, 2),
            dur: f(1, 4),
            pitches: vec![p(Step::D, 5)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    let v = voice(&score, "sec-verse", "s-voice", 0);
    let e2 = v.iter().find(|e| e.id == "e2").unwrap();
    assert_eq!(e2.dur, f(1, 4));
    assert_valid(&score);
}

#[test]
fn same_place_and_length_keeps_the_id_and_lyric() {
    let mut score = morning_song();
    let out = apply(
        &mut score,
        Command::PlaceEvent {
            loc: loc("sec-verse", "s-voice"),
            at: f(1, 4),
            dur: f(1, 2),
            pitches: vec![p(Step::E, 4)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    assert_eq!(out.event.unwrap().1, "e2");
    assert!(
        score.sections["sec-verse"]
            .lyrics
            .iter()
            .any(|l| l.event == "e2")
    );
}

#[test]
fn insert_pushes_later_music() {
    let mut score = morning_song();
    let before = voice(&score, "sec-verse", "s-voice", 0).len();
    apply(
        &mut score,
        Command::PlaceEvent {
            loc: loc("sec-verse", "s-voice"),
            at: f(1, 4),
            dur: f(1, 4),
            pitches: vec![p(Step::A, 4)],
            mode: EntryMode::Insert,
        },
    )
    .unwrap();
    let v = voice(&score, "sec-verse", "s-voice", 0);
    assert_eq!(v.len(), before + 1);
    assert_eq!(v.iter().find(|e| e.id == "e2").unwrap().at, f(1, 2));
    let chords = &score.sections["sec-verse"].chord_symbols;
    assert_eq!(chords[0].at, f(1, 2));
    assert_valid(&score);
}

#[test]
fn tuplets_fill_with_rests_then_take_notes() {
    let mut score = morning_song();
    let l = loc("sec-chorus", "s-voice");
    apply(
        &mut score,
        Command::PlaceTuplet {
            loc: l.clone(),
            at: f(0, 1),
            unit: f(1, 8),
            ratio: [3, 2],
        },
    )
    .unwrap();
    let out = apply(
        &mut score,
        Command::PlaceEvent {
            loc: l.clone(),
            at: f(1, 12),
            dur: f(1, 12),
            pitches: vec![p(Step::G, 4)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    assert_eq!(out.next_at, Some(f(1, 6)));
    let content = &score.sections["sec-chorus"].staves["s-voice"];
    assert_eq!(content.tuplets.len(), 1);
    assert_valid(&score);
}

#[test]
fn voices_and_grace_notes() {
    let mut score = morning_song();
    let out = apply(
        &mut score,
        Command::PlaceEvent {
            loc: Loc {
                voice: 1,
                ..loc("sec-chorus", "s-voice")
            },
            at: Fraction::ZERO,
            dur: f(1, 2),
            pitches: vec![p(Step::C, 4)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    let (_, id) = out.event.unwrap();
    apply(
        &mut score,
        Command::AddGrace {
            section: "sec-chorus".into(),
            event: id.clone(),
            note: notare_model::Note::new(p(Step::D, 4)),
            dur: f(1, 8),
            kind: Grace::Acciaccatura,
        },
    )
    .unwrap();
    let v = voice(&score, "sec-chorus", "s-voice", 1);
    assert_eq!(v.len(), 2);
    assert!(v[0].grace.is_some());
    assert_eq!(v[1].id, id);
    assert_valid(&score);
}

#[test]
fn delete_in_voice_one_leaves_a_gap() {
    let mut score = morning_song();
    apply(
        &mut score,
        Command::DeleteEvent {
            section: "sec-verse".into(),
            event: "e3".into(),
        },
    )
    .unwrap();
    let s = &score.sections["sec-verse"];
    assert!(find_event(s, "e3").is_none());
    assert!(!s.lyrics.iter().any(|l| l.event == "e3"));
    // A tuplet member becomes a rest so the tuplet stays whole.
    apply(
        &mut score,
        Command::DeleteEvent {
            section: "sec-verse".into(),
            event: "e6".into(),
        },
    )
    .unwrap();
    let s = &score.sections["sec-verse"];
    let (staff, v, i) = find_event(s, "e6").unwrap();
    assert!(s.staves[&staff].voices[v][i].is_rest());
    assert_valid(&score);
}

#[test]
fn sections_linked_repeats_and_endings() {
    let mut score = morning_song();
    let out = apply(
        &mut score,
        Command::AddSection {
            name: "Bridge".into(),
            after: Some(1),
        },
    )
    .unwrap();
    let id = out.section.unwrap();
    assert_eq!(score.arrangement[2].section_id, id);
    // The new section takes its key from the chorus before it.
    assert_eq!(
        score.sections[&id].key.fifths,
        score.sections["sec-chorus"].key.fifths
    );

    apply(&mut score, Command::LinkedRepeat { index: 2 }).unwrap();
    assert_eq!(score.arrangement[3].section_id, id);

    // Typing lyrics on the repeat makes its own lyric line.
    apply(
        &mut score,
        Command::PlaceEvent {
            loc: loc(&id, "s-voice"),
            at: Fraction::ZERO,
            dur: f(1, 4),
            pitches: vec![p(Step::F, 4)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    let entry_id = score.arrangement[3].id.clone();
    apply(
        &mut score,
        Command::SetLyric {
            target: LyricTarget::Entry(entry_id),
            event: "e1".into(),
            text: Some("Two".into()),
            syllabic: None,
            extend: false,
        },
    )
    .unwrap();
    assert!(score.sections[&id].lyrics.is_empty());
    assert_eq!(score.arrangement[3].lyrics.as_ref().unwrap()[0].text, "Two");

    apply(&mut score, Command::MakeIndependent { index: 3 }).unwrap();
    let independent = &score.arrangement[3];
    assert_ne!(independent.section_id, id);
    assert!(independent.lyrics.is_none());
    assert_eq!(score.sections[&independent.section_id].name, "Bridge 2");
    assert_eq!(
        score.sections[&independent.section_id].lyrics[0].text,
        "Two"
    );

    // Endings come two at a time: Verse, Ending 1, Verse (linked),
    // Ending 2.
    let mut score = morning_song();
    score.arrangement.truncate(2);
    let out = apply(
        &mut score,
        Command::AddAlternateEnding {
            section: "sec-verse".into(),
        },
    )
    .unwrap();
    assert_eq!(out.section.as_deref(), Some("sec-verse-end1"));
    let ids: Vec<_> = score
        .arrangement
        .iter()
        .map(|e| e.section_id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "sec-verse",
            "sec-verse-end1",
            "sec-verse",
            "sec-verse-end2",
            "sec-chorus"
        ]
    );
    assert_eq!(score.sections["sec-verse-end2"].ending_number, Some(2));
    assert_valid(&score);

    // Deleting the last entry of a section deletes the section.
    let n = score.arrangement.len();
    apply(&mut score, Command::RemoveEntry { index: n - 1 }).unwrap();
    assert!(!score.sections.contains_key("sec-chorus"));
    assert_valid(&score);
}

#[test]
fn duplicate_and_transpose() {
    let mut score = morning_song();
    let out = apply(&mut score, Command::Duplicate { index: 1 }).unwrap();
    let id = out.section.unwrap();
    assert_eq!(score.sections[&id].name, "Chorus 2");
    apply(
        &mut score,
        Command::TransposeSection {
            section: id.clone(),
            semitones: 1,
            flip: false,
        },
    )
    .unwrap();
    assert_ne!(
        score.sections[&id].key.fifths,
        score.sections["sec-chorus"].key.fifths
    );
    assert_valid(&score);
}

#[test]
fn views_and_instruments() {
    let mut score = morning_song();
    let trumpet = score.instruments[1].id.clone();
    let out = apply(
        &mut score,
        Command::AddView {
            name: "Horns".into(),
            instruments: vec![trumpet],
        },
    )
    .unwrap();
    let view = out.id.unwrap();
    assert!(score.views.iter().any(|v| v.id == view));
    let inst = crate::templates::instrument("Alto").unwrap();
    let out = apply(&mut score, Command::AddInstrument { instrument: inst }).unwrap();
    let alto = out.id.unwrap();
    assert_eq!(score.instruments.last().unwrap().id, alto);
    apply(&mut score, Command::RemoveInstrument { id: alto }).unwrap();
    assert_valid(&score);
}

#[test]
fn chord_symbols_round_trip() {
    for text in [
        "C", "Am7", "F/A", "Bbmaj7", "G7(b9)", "Dsus4", "Cm7b5", "Ebdim7", "A6",
    ] {
        let chord = parse_chord(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(chord_text(&chord), text);
    }
    assert_eq!(parse_chord("Am7").unwrap().quality, "min7");
    assert_eq!(parse_chord("F/A").unwrap().bass.as_deref(), Some("A"));
    assert!(parse_chord("H7").is_none());
    for (typed, means) in [
        ("f", "F"),
        ("gm", "Gm"),
        ("b", "B"),
        ("bb", "Bb"),
        ("bm", "Bm"),
        ("bbm7", "Bbm7"),
        ("c#m7", "C#m7"),
        ("ebmaj7", "Ebmaj7"),
        ("dsus4", "Dsus4"),
        ("am7b5", "Am7b5"),
        ("g7(b9)", "G7(b9)"),
        ("f/a", "F/A"),
        ("eb/bb", "Eb/Bb"),
    ] {
        let chord = parse_chord(typed).unwrap_or_else(|| panic!("{typed}"));
        assert_eq!(chord, parse_chord(means).unwrap(), "{typed}");
        assert_eq!(chord_text(&chord), means);
    }
    for wrong in ["", "h", "/a", "c/", "c/h", "c/am", "é"] {
        assert!(parse_chord(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn plain_values_split() {
    assert_eq!(plain_values(f(5, 8)), vec![f(1, 2), f(1, 8)]);
    assert_eq!(plain_values(f(3, 4)), vec![f(3, 4)]);
    assert!(is_plain(f(3, 8)));
    assert!(!is_plain(f(5, 8)));
}

#[test]
fn a_new_section_has_four_empty_bars() {
    let score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
    let id = &score.arrangement[0].section_id;
    let bars = bars::section_bars(&score.sections[id]);
    assert_eq!(bars.len(), NEW_SECTION_BARS);
    assert!(bars.iter().all(|b| !b.is_short()));
    assert_valid(&score);
}

#[test]
fn a_pickup_keeps_four_empty_bars_after_it() {
    let score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
    let id = score.arrangement[0].section_id.clone();
    let mut doc = Document::new(score);
    doc.apply(Command::SetPickup {
        section: id.clone(),
        pickup: Some(f(1, 4)),
    })
    .unwrap();
    let bars = bars::section_bars(&doc.score().sections[&id]);
    assert_eq!(bars.len(), NEW_SECTION_BARS + 1);
    assert!(bars[0].pickup && bars[0].length == f(1, 4));
    assert!(bars[1..].iter().all(|b| !b.is_short()));
}

#[test]
fn the_last_bar_stays_full_unless_short_bars_are_allowed() {
    let mut score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
    let id = score.arrangement[0].section_id.clone();
    score.sections.get_mut(&id).unwrap().staves.clear();
    let place = |id: &str| Command::PlaceEvent {
        loc: loc(id, "s-voice"),
        at: f(0, 1),
        dur: f(1, 4),
        pitches: vec![p(Step::C, 5)],
        mode: EntryMode::Overwrite,
    };
    let mut doc = Document::new(score.clone());
    doc.apply(place(&id)).unwrap();
    let s = &doc.score().sections[&id];
    let bars = bars::section_bars(s);
    assert_eq!(bars.len(), 1);
    assert!(!bars[0].is_short(), "beats 2 to 4 are rests");
    assert_eq!(voice(doc.score(), &id, "s-voice", 0)[1].dur, f(3, 4));
    doc.undo();
    assert!(doc.score().sections[&id].staves.is_empty());

    let mut doc = Document::new(score);
    doc.short_last_bars = true;
    doc.apply(place(&id)).unwrap();
    let bars = bars::section_bars(&doc.score().sections[&id]);
    assert!(bars[0].is_short());
}

#[test]
fn a_blank_score_gets_four_bars_with_its_first_instrument() {
    use crate::templates::{Template, instrument, new_score};
    let mut score = new_score(Template::Blank, "T");
    let id = score.arrangement[0].section_id.clone();
    assert_eq!(bars::section_bars(&score.sections[&id]).len(), 1);
    apply(
        &mut score,
        Command::AddInstrument {
            instrument: instrument("Piano").unwrap(),
        },
    )
    .unwrap();
    assert_eq!(
        bars::section_bars(&score.sections[&id]).len(),
        NEW_SECTION_BARS
    );
    assert_valid(&score);
}

#[test]
fn the_last_bars_become_alternate_endings() {
    let mut score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
    let id = score.arrangement[0].section_id.clone();
    // Four bars of whole notes.
    for bar in 0..4 {
        apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc(&id, "s-voice"),
                at: f(bar, 1),
                dur: f(1, 1),
                pitches: vec![p(Step::C, 5)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
    }
    let out = apply(
        &mut score,
        Command::EndingsFromBars {
            section: id.clone(),
            from: f(3, 1),
            count: 2,
        },
    )
    .unwrap();
    assert_valid(&score);
    assert_eq!(bars::section_bars(&score.sections[&id]).len(), 3);
    let endings: Vec<_> = score
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(id.as_str()))
        .collect();
    assert_eq!(endings.len(), 2);
    for (_, e) in &endings {
        let v = &e.staves["s-voice"].voices[0];
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].at, v[0].dur, v[0].notes.len()), (f(0, 1), f(1, 1), 1));
    }
    let order: Vec<_> = score
        .arrangement
        .iter()
        .map(|e| score.sections[&e.section_id].ending_number)
        .collect();
    assert_eq!(order, [None, Some(1), None, Some(2)]);
    assert!(out.section.is_some());
    // Not twice, and never the whole section.
    assert!(
        apply(
            &mut score,
            Command::EndingsFromBars {
                section: id.clone(),
                from: f(2, 1),
                count: 1,
            },
        )
        .is_err()
    );
}

#[test]
fn duplicating_endings_and_sections_with_endings() {
    let mut score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
    let id = score.arrangement[0].section_id.clone();
    for bar in 0..4 {
        apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc(&id, "s-voice"),
                at: f(bar, 1),
                dur: f(1, 1),
                pitches: vec![p(Step::C, 5)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
    }
    apply(
        &mut score,
        Command::EndingsFromBars {
            section: id.clone(),
            from: f(3, 1),
            count: 2,
        },
    )
    .unwrap();
    let numbers = |score: &Score| -> Vec<(String, Option<u32>)> {
        score
            .arrangement
            .iter()
            .map(|e| {
                let s = &score.sections[&e.section_id];
                (
                    s.ending_of.clone().unwrap_or(e.section_id.clone()),
                    s.ending_number,
                )
            })
            .collect()
    };
    // Duplicating Ending 1 adds Ending 3 to the same section.
    apply(&mut score, Command::Duplicate { index: 1 }).unwrap();
    assert_valid(&score);
    let order = numbers(&score);
    assert_eq!(order.len(), 6);
    assert!(order.iter().all(|(s, _)| *s == id));
    assert_eq!(order[5].1, Some(3));
    assert_eq!(endings_of(&score, &id).len(), 3);
    // Duplicating the section copies it with its three endings, after
    // the last one.
    let out = apply(&mut score, Command::Duplicate { index: 0 }).unwrap();
    assert_valid(&score);
    let copy = out.section.unwrap();
    assert_ne!(copy, id);
    assert_eq!(out.entry, Some(6));
    let endings = endings_of(&score, &copy);
    assert_eq!(endings.len(), 3);
    for e in &endings {
        assert_eq!(
            score.sections[e].staves["s-voice"].voices[0][0].notes.len(),
            1
        );
    }
    let order = numbers(&score);
    assert_eq!(order.len(), 12);
    assert!(order[6..].iter().all(|(s, _)| *s == copy));
}

#[test]
fn endings_come_in_twos_and_go_in_twos() {
    let mut score = morning_song();
    score.arrangement.truncate(2);
    let add = |score: &mut Score| {
        apply(
            score,
            Command::AddAlternateEnding {
                section: "sec-verse".into(),
            },
        )
        .unwrap()
    };
    add(&mut score);
    add(&mut score);
    assert_eq!(endings_of(&score, "sec-verse").len(), 3);
    let ids = |score: &Score| -> Vec<String> {
        score
            .arrangement
            .iter()
            .map(|e| e.section_id.clone())
            .collect()
    };
    // Deleting the middle ending renumbers the last one.
    apply(
        &mut score,
        Command::DeleteEnding {
            section: "sec-verse-end2".into(),
            merge_last: true,
        },
    )
    .unwrap();
    assert_eq!(
        ids(&score),
        [
            "sec-verse",
            "sec-verse-end1",
            "sec-verse",
            "sec-verse-end3",
            "sec-chorus"
        ]
    );
    assert_eq!(score.sections["sec-verse-end3"].ending_number, Some(2));
    assert_eq!(score.sections["sec-verse-end3"].name, "Ending 2");
    assert_valid(&score);
    // Put music in Ending 1, then delete Ending 2: Ending 1 merges onto
    // the end of the verse.
    let verse_end = passage::next_bar_start(&score.sections["sec-verse"]);
    apply(
        &mut score,
        Command::PlaceEvent {
            loc: loc("sec-verse-end1", "s-voice"),
            at: f(0, 1),
            dur: f(1, 1),
            pitches: vec![p(Step::G, 4)],
            mode: EntryMode::Overwrite,
        },
    )
    .unwrap();
    let mut merged = score.clone();
    apply(
        &mut merged,
        Command::DeleteEnding {
            section: "sec-verse-end3".into(),
            merge_last: true,
        },
    )
    .unwrap();
    assert_eq!(ids(&merged), ["sec-verse", "sec-chorus"]);
    assert!(endings_of(&merged, "sec-verse").is_empty());
    let last = voice(&merged, "sec-verse", "s-voice", 0).last().unwrap();
    assert_eq!((last.at, last.notes.len()), (verse_end, 1));
    assert_valid(&merged);
    // Or both go.
    apply(
        &mut score,
        Command::DeleteEnding {
            section: "sec-verse-end3".into(),
            merge_last: false,
        },
    )
    .unwrap();
    assert_eq!(ids(&score), ["sec-verse", "sec-chorus"]);
    assert!(endings_of(&score, "sec-verse").is_empty());
    assert_valid(&score);
}
