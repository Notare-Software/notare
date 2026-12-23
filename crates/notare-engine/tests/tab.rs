//! Entering tab: strings and frets in every key map, on a tab staff that
//! follows its notation and on one that stands alone.

use notare_engine::edit::{Command, Document, Loc, TabView};
use notare_engine::input::{
    Action, Caret, Effect, KeyCode, KeyPress, Mods, NoteInput, PadKey, Profile,
};
use notare_engine::templates::{self, Template, new_score};
use notare_model::{Clef, Event, Fraction, StaffType};

use KeyCode::*;

const NOTES: &str = "s-acoustic-guitar";
const TAB: &str = "s-acoustic-guitar-tab";

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

/// A score with one guitar shown this way, and note input on its tab staff.
fn guitar(profile: Profile, view: TabView) -> (Document, NoteInput) {
    let mut doc = Document::new(new_score(Template::Blank, "T"));
    let instrument = templates::instrument("Acoustic Guitar").unwrap();
    doc.apply(Command::AddInstrument { instrument }).unwrap();
    doc.apply(Command::SetTabView {
        instrument: "i-acoustic-guitar".into(),
        view,
    })
    .unwrap();
    let mut input = NoteInput::default();
    input.prefs.profile = profile;
    input.prefs.mac_keypad = false;
    let shown = if view == TabView::Tab { NOTES } else { TAB };
    let staff = input.enter_staff(doc.score(), shown, None);
    assert_eq!(staff, NOTES);
    input.start(Caret {
        loc: Loc {
            section: section(&doc),
            staff,
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    (doc, input)
}

fn section(doc: &Document) -> String {
    doc.score().arrangement[0].section_id.clone()
}

fn events(doc: &Document) -> &[Event] {
    &doc.score().sections[&section(doc)].staves[NOTES].voices[0]
}

/// The notes in order: `at dur midi/string ...`.
fn music(doc: &Document) -> Vec<String> {
    assert!(notare_model::validate(doc.score()).is_empty());
    events(doc)
        .iter()
        .filter(|e| !e.notes.is_empty())
        .map(|e| {
            let notes: Vec<String> = e
                .notes
                .iter()
                .map(|n| {
                    let string = n.string.map_or("?".into(), |s| s.to_string());
                    format!("{}/{string}", n.pitch().unwrap().midi())
                })
                .collect();
            format!("{} {} {}", e.at, e.dur, notes.join(" "))
        })
        .collect()
}

fn keys(doc: &mut Document, input: &mut NoteInput, keys: &[KeyPress]) {
    for key in keys {
        let effect = input.key(doc, *key);
        assert!(
            matches!(effect, Effect::State | Effect::Edited(_)),
            "{key:?}: {effect:?}"
        );
    }
}

fn plain(codes: &[KeyCode]) -> Vec<KeyPress> {
    codes.iter().map(|c| KeyPress::plain(*c)).collect()
}

fn with(code: KeyCode, shift: bool, command: bool, alt: bool) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            shift,
            command,
            alt,
        },
    )
}

fn pad(d: u8) -> KeyCode {
    Pad(PadKey::Digit(d))
}

#[test]
fn sibelius_types_frets_on_strings() {
    for view in [TabView::Both, TabView::Tab] {
        let (mut doc, mut input) = guitar(Profile::Sibelius, view);
        // C major: 0 1 0 2 3 from the top string down.
        keys(
            &mut doc,
            &mut input,
            &plain(&[
                Digit(0),
                Down,
                Digit(1),
                Down,
                Digit(0),
                Down,
                Digit(2),
                Down,
                Digit(3),
                Right,
                // An eighth on the fifth string, then fret 12 on it.
                Pad(PadKey::Digit(3)),
                Digit(0),
                Right,
                Digit(1),
                Digit(2),
            ]),
        );
        assert_eq!(
            music(&doc),
            [
                "0/1 1/4 48/5 52/4 55/3 60/2 64/1",
                "1/4 1/8 45/5",
                "3/8 1/8 57/5"
            ],
            "{view:?}"
        );
        // Fret 12 is one step to undo.
        doc.undo();
        assert_eq!(music(&doc).len(), 2);
    }
}

#[test]
fn a_second_digit_only_counts_on_the_same_note() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    keys(
        &mut doc,
        &mut input,
        &plain(&[Digit(1), Right, Digit(2), Down, Digit(2)]),
    );
    assert_eq!(music(&doc), ["0/1 1/4 65/1", "1/4 1/4 61/2 66/1"]);
    // There is no fret 29: the 9 stands alone.
    keys(&mut doc, &mut input, &plain(&[Right, Digit(2), Digit(9)]));
    assert_eq!(music(&doc)[2], "1/2 1/4 68/2");
    // Neither is a slow second digit part of the first.
    std::thread::sleep(std::time::Duration::from_millis(600));
    keys(&mut doc, &mut input, &plain(&[Digit(1)]));
    std::thread::sleep(std::time::Duration::from_millis(600));
    keys(&mut doc, &mut input, &plain(&[Digit(2)]));
    assert_eq!(music(&doc)[2], "1/2 1/4 61/2");
}

#[test]
fn sibelius_laptop_keys_change_the_duration_with_equals_and_minus() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    input.prefs.laptop = true;
    keys(
        &mut doc,
        &mut input,
        &plain(&[
            Symbol('-'),
            Digit(5),
            Right,
            Symbol('='),
            Symbol('='),
            Digit(7),
        ]),
    );
    assert_eq!(
        music(&doc),
        [
            "0/1 1/8 69/1",
            "1/8 1/8 71/1",
            "1/4 1/4 71/1",
            "1/2 1/8 71/1"
        ]
    );
}

#[test]
fn finale_chooses_the_string_and_moves_on() {
    let (mut doc, mut input) = guitar(Profile::FinaleSimple, TabView::Both);
    keys(
        &mut doc,
        &mut input,
        &[
            KeyPress::plain(Digit(6)),
            KeyPress::plain(pad(3)),
            // An eighth: 12 on the first string.
            with(pad(4), false, true, true),
            KeyPress::plain(Digit(1)),
            with(pad(2), false, true, false),
            // A note joins it, on the second string.
            with(Digit(2), false, false, true),
            with(Digit(5), true, true, false),
            KeyPress::plain(Enter),
        ],
    );
    assert_eq!(
        music(&doc),
        ["0/1 1/4 43/6", "1/4 1/8 64/2 76/1", "3/8 1/8 59/2"]
    );
    // The last note becomes a quarter, on the third string.
    keys(
        &mut doc,
        &mut input,
        &[
            with(Digit(5), false, true, true),
            with(Down, false, false, true),
        ],
    );
    // It is written as two tied eighths, which change together.
    assert_eq!(music(&doc)[2..], ["3/8 1/8 59/3", "1/2 1/8 59/3"]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(5, 8));
}

#[test]
fn dorico_moves_between_strings_and_staves() {
    let (mut doc, mut input) = guitar(Profile::Dorico, TabView::Both);
    keys(
        &mut doc,
        &mut input,
        &plain(&[
            Digit(3),
            Down,
            // C nearest the nut on the B string.
            Letter('c'),
            Space,
            Symbol('-'),
            Digit(1),
            Digit(0),
            Space,
        ]),
    );
    assert_eq!(music(&doc), ["0/1 1/4 60/2 67/1", "1/4 1/8 69/2"]);
    // Above the first string is the notation staff, where numbers are
    // durations again.
    keys(&mut doc, &mut input, &plain(&[Up, Up]));
    assert_eq!(input.tab(doc.score()), None);
    assert_eq!(input.shown_staff(doc.score()).as_deref(), Some(NOTES));
    keys(&mut doc, &mut input, &plain(&[Digit(6)]));
    assert_eq!(input.next.duration, f(1, 4));
    keys(&mut doc, &mut input, &plain(&[Down]));
    assert_eq!(input.tab(doc.score()).unwrap().staff, TAB);
}

#[test]
fn a_fret_changes_the_selected_note() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    keys(&mut doc, &mut input, &plain(&[Digit(3), Escape, Digit(5)]));
    assert_eq!(music(&doc), ["0/1 1/4 69/1"]);
    // The same note on the next string.
    input.run(&mut doc, Action::StringDown);
    assert_eq!(music(&doc), ["0/1 1/4 69/2"]);
    assert_eq!(input.tab(doc.score()).unwrap().string, 2);
    input.run(&mut doc, Action::StringUp);
    assert_eq!(music(&doc), ["0/1 1/4 69/1"]);
    let effect = input.run(&mut doc, Action::StringUp);
    assert!(matches!(effect, Effect::Status(_)));
}

#[test]
fn a_note_across_a_barline_is_one_note() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    input.cursor.caret.as_mut().unwrap().at = f(3, 4);
    input.choose_duration(&mut doc, f(1, 2));
    keys(
        &mut doc,
        &mut input,
        &plain(&[Digit(1), Digit(0), Down, Digit(1)]),
    );
    assert_eq!(music(&doc), ["3/4 1/4 60/2 74/1", "1/1 1/4 60/2 74/1"]);
    let tied = |i: usize| {
        events(&doc)
            .iter()
            .filter(|e| !e.notes.is_empty())
            .nth(i)
            .unwrap()
            .notes
            .iter()
            .all(|n| n.tie)
    };
    assert!(tied(0) && !tied(1));
}

#[test]
fn a_fret_added_to_a_tied_chord_is_not_tied() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    keys(&mut doc, &mut input, &plain(&[Digit(3), Right, Digit(3)]));
    let first = events(&doc)[0].id.clone();
    doc.apply(Command::ToggleTie {
        section: section(&doc),
        event: first,
    })
    .unwrap();
    input.cursor.caret.as_mut().unwrap().at = Fraction::ZERO;
    keys(&mut doc, &mut input, &plain(&[Down, Digit(1)]));
    let ties: Vec<bool> = events(&doc)[0].notes.iter().map(|n| n.tie).collect();
    assert_eq!(music(&doc)[0], "0/1 1/4 60/2 67/1");
    assert_eq!(ties, [false, true]);
}

#[test]
fn the_capo_raises_what_a_fret_sounds() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    let mut tuning = doc.score().instruments[0].staves[0].tuning.clone().unwrap();
    tuning.capo = 2;
    doc.apply(Command::SetTuning {
        instrument: "i-acoustic-guitar".into(),
        tuning,
    })
    .unwrap();
    keys(&mut doc, &mut input, &plain(&[Digit(0)]));
    assert_eq!(music(&doc), ["0/1 1/4 66/1"]);
    let staves = &doc.score().instruments[0].staves;
    assert!(staves.iter().all(|s| s.tuning.as_ref().unwrap().capo == 2));
}

#[test]
fn tab_staves_come_and_go_without_the_notes_changing() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    keys(&mut doc, &mut input, &plain(&[Digit(3), Down, Digit(1)]));
    let before = music(&doc);
    let start = doc.score().clone();
    for view in [
        TabView::Tab,
        TabView::Both,
        TabView::Notation,
        TabView::Tab,
        TabView::Notation,
        TabView::Both,
    ] {
        doc.apply(Command::SetTabView {
            instrument: "i-acoustic-guitar".into(),
            view,
        })
        .unwrap();
        let instrument = &doc.score().instruments[0];
        assert_eq!(TabView::of(instrument), Some(view));
        assert_eq!(music(&doc), before);
        let main = &instrument.staves[0];
        let (kind, clef) = if view == TabView::Tab {
            (StaffType::Tab, Clef::Tab)
        } else {
            (StaffType::Standard, Clef::Treble8vb)
        };
        assert_eq!((main.staff_type, main.clef), (kind, clef));
    }
    assert_eq!(*doc.score(), start);
}

#[test]
fn a_shorter_tuning_forgets_the_strings_it_lost() {
    let (mut doc, mut input) = guitar(Profile::Sibelius, TabView::Both);
    keys(
        &mut doc,
        &mut input,
        &plain(&[Down, Down, Down, Down, Digit(3)]),
    );
    let mut tuning = doc.score().instruments[0].staves[0].tuning.clone().unwrap();
    tuning.strings.truncate(4);
    doc.apply(Command::SetTuning {
        instrument: "i-acoustic-guitar".into(),
        tuning,
    })
    .unwrap();
    assert_eq!(music(&doc), ["0/1 1/4 48/?"]);
}
