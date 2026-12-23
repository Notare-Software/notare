//! Marks on notes and chords, typed with each key map's keys and popovers.

use notare_engine::bars;
use notare_engine::edit::{Command, Document, Loc, section_label};
use notare_engine::input::{
    Action, Caret, Effect, KeyCode, KeyPress, Mods, NoteInput, NoteMark, PadKey, PadLayout,
    Popover, Profile, Range,
};
use notare_engine::templates::{Template, new_score};
use notare_model::{
    ArpeggioKind, Articulation, BeamMode, Event, Fraction, KeyMode, Notehead, Placement, Section,
    StemDirection, TimeSymbol, TremoloKind, validate,
};

use KeyCode::*;

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

/// Four quarter notes C D E F, the first with a G above it, and the first one
/// selected with the caret off.
fn four_notes(profile: Profile) -> (Document, NoteInput) {
    let mut doc = Document::new(new_score(Template::LeadSheet, "T"));
    let section = doc.score().arrangement[0].section_id.clone();
    let mut input = NoteInput::default();
    input.prefs.mac_keypad = false;
    input.start(Caret {
        loc: Loc {
            section: section.clone(),
            staff: "s-voice".into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    input.choose_duration(&mut doc, f(1, 4));
    input.key(&mut doc, KeyPress::plain(Letter('c')));
    input.key(&mut doc, with(Letter('g'), "S"));
    for c in ['d', 'e', 'f'] {
        input.key(&mut doc, KeyPress::plain(Letter(c)));
    }
    input.stop();
    let first = events(&doc)[0].id.clone();
    input.cursor.selected = Some((section, first));
    input.prefs.profile = profile;
    (doc, input)
}

fn with(code: KeyCode, mods: &str) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            shift: mods.contains('S'),
            command: mods.contains('C'),
            alt: mods.contains('A'),
        },
    )
}

fn section(doc: &Document) -> &Section {
    let score = doc.score();
    &score.sections[&score.arrangement[0].section_id]
}

fn events(doc: &Document) -> &[Event] {
    &section(doc).staves["s-voice"].voices[0]
}

fn pad(doc: &mut Document, input: &mut NoteInput, key: PadKey) {
    let effect = input.key(doc, KeyPress::plain(Pad(key)));
    assert!(
        matches!(effect, Effect::Edited(_)),
        "{key:?} gives {effect:?}"
    );
    assert!(validate(doc.score()).is_empty(), "{key:?}");
}

fn tremolo(e: &Event) -> Option<(TremoloKind, Option<u8>)> {
    e.tremolo.as_ref().map(|t| (t.kind, t.strokes))
}

#[test]
fn sibelius_f9_types_tremolos_and_beams() {
    let (mut doc, mut input) = four_notes(Profile::Sibelius);
    input.key(&mut doc, KeyPress::plain(F(9)));
    assert_eq!(input.layout, PadLayout::Beams);
    pad(&mut doc, &mut input, PadKey::Digit(2));
    assert_eq!(
        tremolo(&events(&doc)[0]),
        Some((TremoloKind::Single, Some(2)))
    );
    pad(&mut doc, &mut input, PadKey::Enter);
    assert_eq!(
        tremolo(&events(&doc)[0]),
        Some((TremoloKind::WithNext, Some(2)))
    );
    // Another number changes the strokes and keeps the pair.
    pad(&mut doc, &mut input, PadKey::Digit(3));
    assert_eq!(
        tremolo(&events(&doc)[0]),
        Some((TremoloKind::WithNext, Some(3)))
    );
    pad(&mut doc, &mut input, PadKey::Digit(3));
    assert_eq!(tremolo(&events(&doc)[0]), None);
    pad(&mut doc, &mut input, PadKey::Digit(6));
    assert_eq!(tremolo(&events(&doc)[0]), Some((TremoloKind::Buzz, None)));
    pad(&mut doc, &mut input, PadKey::Digit(0));
    assert_eq!(tremolo(&events(&doc)[0]), None);
    pad(&mut doc, &mut input, PadKey::Digit(9));
    assert_eq!(events(&doc)[0].beam, Some(BeamMode::None));
    pad(&mut doc, &mut input, PadKey::Digit(9));
    assert_eq!(events(&doc)[0].beam, None);
}

#[test]
fn a_tremolo_between_notes_needs_a_next_note_as_long() {
    let (mut doc, mut input) = four_notes(Profile::Sibelius);
    let last = events(&doc)[3].id.clone();
    input.cursor.selected.as_mut().unwrap().1 = last;
    let effect = input.run(&mut doc, Action::Mark(NoteMark::TremoloWithNext));
    assert!(matches!(effect, Effect::Status(_)), "{effect:?}");
    assert_eq!(tremolo(&events(&doc)[3]), None);
}

#[test]
fn a_selection_takes_tremolos_in_pairs() {
    let (mut doc, mut input) = four_notes(Profile::Dorico);
    let (section, _) = input.cursor.selected.take().unwrap();
    input.cursor.range = Some(Range {
        section,
        staves: vec!["s-voice".into()],
        from: Fraction::ZERO,
        to: f(1, 1),
    });
    input
        .enter(&mut doc, Popover::Tremolos, "///2", false)
        .unwrap();
    let pair = Some((TremoloKind::WithNext, Some(3)));
    let got: Vec<_> = events(&doc)[..4].iter().map(tremolo).collect();
    assert_eq!(got, [pair, None, pair, None]);
    input
        .enter(&mut doc, Popover::Tremolos, "0", false)
        .unwrap();
    assert!(events(&doc).iter().all(|e| e.tremolo.is_none()));
    input
        .enter(&mut doc, Popover::Tremolos, "/", false)
        .unwrap();
    assert!(events(&doc)[..4].iter().all(|e| e.tremolo.is_some()));
}

#[test]
fn sibelius_f11_types_jazz_articulations_and_arpeggios() {
    let (mut doc, mut input) = four_notes(Profile::Sibelius);
    input.key(&mut doc, KeyPress::plain(F(11)));
    pad(&mut doc, &mut input, PadKey::Digit(4));
    assert_eq!(events(&doc)[0].articulations, [Articulation::Scoop]);
    pad(&mut doc, &mut input, PadKey::Digit(8));
    let kind = |doc: &Document| events(doc)[0].arpeggio.as_ref().map(|a| a.kind);
    assert_eq!(kind(&doc), Some(ArpeggioKind::Up));
    pad(&mut doc, &mut input, PadKey::Digit(7));
    assert_eq!(kind(&doc), Some(ArpeggioKind::Plain));
    pad(&mut doc, &mut input, PadKey::Digit(7));
    assert_eq!(kind(&doc), None);
    // Keypad + goes through all five layouts and back.
    for layout in PadLayout::ALL {
        input.key(&mut doc, KeyPress::plain(Pad(PadKey::Plus)));
        assert_eq!(input.layout, layout);
    }
}

#[test]
fn an_arpeggio_over_both_staves_of_a_piano_is_one_sign() {
    let mut doc = Document::new(new_score(Template::VoiceAndPiano, "T"));
    let section = doc.score().arrangement[0].section_id.clone();
    let staves: Vec<String> = doc.score().instruments[1]
        .staves
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let mut input = NoteInput::default();
    for staff in &staves {
        input.start(Caret {
            loc: Loc {
                section: section.clone(),
                staff: staff.clone(),
                voice: 0,
            },
            at: Fraction::ZERO,
            pitch: None,
        });
        input.key(&mut doc, KeyPress::plain(Letter('c')));
        input.key(&mut doc, with(Letter('e'), "S"));
    }
    input.stop();
    input.cursor.range = Some(Range {
        section: section.clone(),
        staves: staves.clone(),
        from: Fraction::ZERO,
        to: f(1, 1),
    });
    input
        .enter(&mut doc, Popover::Ornaments, "arpdown", false)
        .unwrap();
    let sign = |doc: &Document, staff: &str| {
        doc.score().sections[&section].staves[staff].voices[0][0]
            .arpeggio
            .clone()
    };
    let top = sign(&doc, &staves[0]).unwrap();
    assert_eq!(top.kind, ArpeggioKind::Down);
    assert_eq!(top.to_staff.as_ref(), Some(&staves[1]));
    assert_eq!(sign(&doc, &staves[1]), None);
    assert!(validate(doc.score()).is_empty());
}

#[test]
fn fingerings_go_up_the_chord_or_on_the_chosen_note() {
    let (mut doc, mut input) = four_notes(Profile::Dorico);
    let fingers = |doc: &Document| -> Vec<Option<String>> {
        events(doc)[0]
            .notes
            .iter()
            .map(|n| n.fingering.clone())
            .collect()
    };
    let text = |t: &str| Some(t.to_owned());
    let effect = input.key(&mut doc, with(Letter('f'), "S"));
    assert_eq!(effect, Effect::Popover(Popover::Fingerings));
    input
        .enter(&mut doc, Popover::Fingerings, "1,5", false)
        .unwrap();
    assert_eq!(fingers(&doc), [text("1"), text("5")]);
    let error = input
        .enter(&mut doc, Popover::Fingerings, "1,3,5", false)
        .unwrap_err();
    assert_eq!(error, "This chord has 2 notes");
    let event = events(&doc)[0].id.clone();
    input.cursor.chord_note = Some((event, 1));
    input
        .enter(&mut doc, Popover::Fingerings, "4", false)
        .unwrap();
    assert_eq!(fingers(&doc), [text("1"), text("4")]);
    input.cursor.chord_note = None;
    input
        .enter(&mut doc, Popover::Fingerings, "clear", false)
        .unwrap();
    assert_eq!(fingers(&doc), [None, None]);
}

#[test]
fn marks_of_one_note_leave_the_rest_of_the_chord_alone() {
    let (mut doc, mut input) = four_notes(Profile::Sibelius);
    let event = events(&doc)[0].id.clone();
    input.cursor.chord_note = Some((event, 1));
    input.key(&mut doc, with(Digit(1), "SA"));
    input.run(&mut doc, Action::Mark(NoteMark::Ghost));
    input.run(&mut doc, Action::Tie);
    let notes = &events(&doc)[0].notes;
    assert_eq!(
        (notes[1].head, notes[1].ghost, notes[1].tie),
        (Some(Notehead::Cross), true, true)
    );
    assert_eq!(
        (notes[0].head, notes[0].ghost, notes[0].tie),
        (None, false, false)
    );
    // Letting it ring takes the place of the tie.
    input.run(&mut doc, Action::Mark(NoteMark::LetRing));
    let note = &events(&doc)[0].notes[1];
    assert_eq!((note.tie, note.let_ring), (false, true));
    // The usual notehead, for the whole chord.
    input.cursor.chord_note = None;
    input.key(&mut doc, with(Digit(0), "SA"));
    assert!(events(&doc)[0].notes.iter().all(|n| n.head.is_none()));
    input.run(&mut doc, Action::Mark(NoteMark::NoStem));
    assert_eq!(events(&doc)[0].stem, Some(StemDirection::None));
}

#[test]
fn finale_flips_a_tie_and_puts_it_back() {
    let (mut doc, mut input) = four_notes(Profile::FinaleSimple);
    let effect = input.key(&mut doc, with(Letter('f'), "C"));
    assert_eq!(effect, Effect::Status("Select a tied note first".into()));
    input.key(&mut doc, KeyPress::plain(Letter('t')));
    let sides = |doc: &Document| -> Vec<Option<Placement>> {
        events(doc)[0].notes.iter().map(|n| n.tie_side).collect()
    };
    // The stem goes up, so the ties curve down on their own.
    input.key(&mut doc, with(Letter('f'), "C"));
    assert_eq!(sides(&doc), [Some(Placement::Above); 2]);
    input.key(&mut doc, with(Letter('f'), "C"));
    assert_eq!(sides(&doc), [Some(Placement::Below); 2]);
    input.key(&mut doc, with(Letter('f'), "CS"));
    assert_eq!(sides(&doc), [None; 2]);
}

#[test]
fn dorico_keys_mark_stressed_and_unstressed_notes() {
    let (mut doc, mut input) = four_notes(Profile::Dorico);
    for (key, mark) in [
        (KeyPress::plain(Symbol('{')), Articulation::Stress),
        (with(Symbol('['), "S"), Articulation::Stress),
        (KeyPress::plain(Symbol('@')), Articulation::Unstress),
        (with(Symbol('\''), "S"), Articulation::Unstress),
    ] {
        input.key(&mut doc, key);
        assert_eq!(events(&doc)[0].articulations, [mark], "{key:?}");
        input.key(&mut doc, key);
        assert!(events(&doc)[0].articulations.is_empty(), "{key:?}");
    }
}

#[test]
fn dorico_popovers_wait_for_the_note_at_the_caret() {
    let (mut doc, mut input) = four_notes(Profile::Dorico);
    let section = input.cursor.selected.clone().unwrap().0;
    input.start(Caret {
        loc: Loc {
            section,
            staff: "s-voice".into(),
            voice: 0,
        },
        at: f(1, 1),
        pitch: None,
    });
    for (popover, text) in [
        (Popover::Tremolos, "//"),
        (Popover::Fingerings, "3"),
        (Popover::Ornaments, "arp"),
    ] {
        let effect = input.enter(&mut doc, popover, text, false).unwrap();
        assert!(matches!(effect, Effect::Status(_)), "{effect:?}");
    }
    assert!(
        input
            .enter(&mut doc, Popover::Tremolos, "what", false)
            .is_err()
    );
    input.key(&mut doc, KeyPress::plain(Letter('g')));
    let e = events(&doc).iter().find(|e| e.at == f(1, 1)).unwrap();
    assert_eq!(tremolo(e), Some((TremoloKind::Single, Some(2))));
    assert_eq!(e.notes[0].fingering.as_deref(), Some("3"));
    assert!(e.arpeggio.is_some());
}

#[test]
fn irregular_bars_go_after_the_selected_bar() {
    let (mut doc, mut input) = four_notes(Profile::Sibelius);
    let effect = input.key(&mut doc, with(Letter('b'), "A"));
    assert_eq!(effect, Effect::Popover(Popover::Bars));
    let count = bars::section_bars(section(&doc)).len();
    input.enter(&mut doc, Popover::Bars, "3e", false).unwrap();
    let lengths = |doc: &Document| -> Vec<Fraction> {
        bars::section_bars(section(doc))
            .iter()
            .map(|b| b.length)
            .collect()
    };
    let got = lengths(&doc);
    assert_eq!(got.len(), count + 1);
    assert_eq!(got[..3], [f(1, 1), f(3, 8), f(1, 1)]);
    // After the last bar it still shows, though nothing follows it.
    let last = events(&doc).last().unwrap().id.clone();
    let end = bars::section_length(section(&doc));
    let id = doc.score().arrangement[0].section_id.clone();
    input.cursor.selected = Some((id.clone(), last));
    input.cursor.range = Some(Range {
        section: id,
        staves: vec!["s-voice".into()],
        from: end - f(1, 1),
        to: end,
    });
    input.enter(&mut doc, Popover::Bars, "2q", false).unwrap();
    assert_eq!(lengths(&doc).last(), Some(&f(1, 2)));
    assert_eq!(lengths(&doc).len(), count + 2);
    assert!(validate(doc.score()).is_empty());
    doc.undo();
    assert_eq!(lengths(&doc).len(), count + 1);
}

#[test]
fn grouped_meters_signs_and_open_keys_are_typed() {
    let (mut doc, mut input) = four_notes(Profile::Dorico);
    input
        .enter(&mut doc, Popover::Time, "2+3/8", false)
        .unwrap();
    assert_eq!(section(&doc).time.groups.as_slice(), [2, 3]);
    input.enter(&mut doc, Popover::Time, "C|", false).unwrap();
    assert_eq!(section(&doc).time.symbol, Some(TimeSymbol::Cut));
    input.enter(&mut doc, Popover::Key, "f#", false).unwrap();
    let key = &section(&doc).key;
    assert_eq!((key.fifths, key.mode), (3, Some(KeyMode::Minor)));
    input.enter(&mut doc, Popover::Key, "open", false).unwrap();
    assert!(section(&doc).key.open);
    assert!(validate(doc.score()).is_empty());
}

#[test]
fn a_section_without_a_name_gets_a_stand_in() {
    let (mut doc, _) = four_notes(Profile::Sibelius);
    let out = doc
        .apply(Command::AddSection {
            name: String::new(),
            after: None,
        })
        .unwrap();
    let id = out.section.unwrap();
    assert_eq!(doc.score().sections[&id].name, "");
    assert_eq!(section_label(doc.score(), &id), "Section 2");
    doc.apply(Command::RenameSection {
        section: id.clone(),
        name: "Coda".into(),
    })
    .unwrap();
    assert_eq!(section_label(doc.score(), &id), "Coda");
}
