//! Entering drums: letters, arrows and the keys that type the chosen drum, in
//! every key map.

use notare_engine::edit::{Command, Document, Loc};
use notare_engine::input::{
    Caret, Effect, KeyCode, KeyPress, Mods, NoteInput, PadKey, Profile, written_drums,
};
use notare_engine::templates::{self, Template, new_score};
use notare_model::{Fraction, Staff};

use KeyCode::*;

const KIT: &str = "s-drum-kit";

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

/// A score with one percussion instrument, and note input at its start.
fn percussion(profile: Profile, name: &str, staff: &str) -> (Document, NoteInput) {
    let mut doc = Document::new(new_score(Template::Blank, "T"));
    for name in [name, "Acoustic Guitar"] {
        let instrument = templates::instrument(name).unwrap();
        doc.apply(Command::AddInstrument { instrument }).unwrap();
    }
    let mut input = NoteInput::default();
    input.prefs.profile = profile;
    input.prefs.mac_keypad = false;
    input.start(Caret {
        loc: Loc {
            section: section(&doc),
            staff: staff.into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    (doc, input)
}

fn kit(profile: Profile) -> (Document, NoteInput) {
    percussion(profile, "Drum Kit", KIT)
}

fn section(doc: &Document) -> String {
    doc.score().arrangement[0].section_id.clone()
}

fn staff(doc: &Document) -> &Staff {
    &doc.score().instruments[0].staves[0]
}

/// The drums in order, voice by voice: `voice: at dur drum+drum ...`.
fn music(doc: &Document) -> Vec<String> {
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{issues:#?}");
    let id = &staff(doc).id;
    let voices = doc.score().sections[&section(doc)].staves.get(id);
    let mut out = Vec::new();
    for (v, voice) in voices.into_iter().flat_map(|c| &c.voices).enumerate() {
        for e in voice.iter().filter(|e| !e.notes.is_empty()) {
            let drums: Vec<&str> = e.notes.iter().filter_map(|n| n.drum.as_deref()).collect();
            let grace = if e.grace.is_some() { " grace" } else { "" };
            out.push(format!(
                "{}: {} {} {}{grace}",
                v + 1,
                e.at,
                e.dur,
                drums.join("+")
            ));
        }
    }
    out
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

fn caret_at(input: &mut NoteInput, at: Fraction) {
    input.cursor.caret.as_mut().unwrap().at = at;
}

#[test]
fn letters_type_the_drum_on_their_line() {
    for profile in [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
        Profile::Dorico,
    ] {
        let (mut doc, mut input) = kit(profile);
        // Hands first, then the feet below them: neither takes the other away.
        keys(
            &mut doc,
            &mut input,
            &plain(&[Letter('c'), Letter('g'), Letter('c')]),
        );
        caret_at(&mut input, Fraction::ZERO);
        keys(&mut doc, &mut input, &plain(&[Letter('d'), Letter('f')]));
        assert_eq!(
            music(&doc),
            ["1: 0/1 1/4 low-tom", "1: 1/4 1/4 ride", "1: 1/2 1/4 snare",],
            "{profile:?}"
        );
        // The ride is nearer the low tom; an octave down is the kick.
        let down = match profile {
            Profile::Sibelius => with(Down, false, true, false),
            Profile::Dorico => with(Down, false, true, true),
            _ => with(Down, true, false, true),
        };
        keys(&mut doc, &mut input, &[down]);
        assert_eq!(
            music(&doc),
            ["1: 0/1 1/4 low-tom", "1: 1/2 1/4 snare", "2: 1/4 1/4 kick",],
            "{profile:?}"
        );
        // From here F is the kick.
        keys(&mut doc, &mut input, &plain(&[Letter('f')]));
        assert_eq!(music(&doc)[3], "2: 1/2 1/4 kick", "{profile:?}");
    }
}

#[test]
fn the_same_place_in_two_voices() {
    let (mut doc, mut input) = kit(Profile::Sibelius);
    keys(
        &mut doc,
        &mut input,
        &[
            KeyPress::plain(Letter('g')),
            // Shift+letter adds a drum: hands to the chord, feet below it.
            with(Letter('c'), true, false, false),
            with(Letter('f'), true, false, false),
        ],
    );
    // F was nearer the ride.
    assert_eq!(music(&doc), ["1: 0/1 1/4 snare+ride+hihat"]);
    let effect = input.enter_drum(&mut doc, "kick");
    assert!(matches!(effect, Effect::Edited(_)));
    assert_eq!(
        music(&doc),
        ["1: 0/1 1/4 snare+ride+hihat", "2: 1/4 1/4 kick"]
    );
}

#[test]
fn sibelius_changes_the_drum_with_its_notehead() {
    let (mut doc, mut input) = kit(Profile::Sibelius);
    let cross = with(Digit(1), true, false, true);
    let usual = with(Digit(0), true, false, true);
    keys(&mut doc, &mut input, &[KeyPress::plain(Letter('c')), cross]);
    assert_eq!(music(&doc), ["1: 0/1 1/4 side-stick"]);
    keys(&mut doc, &mut input, &[usual]);
    assert_eq!(music(&doc), ["1: 0/1 1/4 snare"]);
    // No other drum is on the floor tom's line: its notehead changes.
    keys(&mut doc, &mut input, &[KeyPress::plain(Letter('a')), cross]);
    let id = section(&doc);
    let voice = &doc.score().sections[&id].staves[KIT].voices[0];
    assert_eq!(voice[1].notes[0].drum.as_deref(), Some("floor-tom"));
    assert!(voice[1].notes[0].head.is_some());
    // A third above the floor tom is the snare.
    keys(&mut doc, &mut input, &plain(&[Digit(3)]));
    assert_eq!(music(&doc)[1], "1: 1/4 1/4 floor-tom+snare");
}

#[test]
fn finale_and_dorico_go_through_the_drums() {
    for (profile, enter) in [
        (Profile::FinaleSimple, Enter),
        (Profile::FinaleLaptop, Enter),
        (Profile::Dorico, Letter('y')),
    ] {
        let (mut doc, mut input) = kit(profile);
        // The kick comes first; two on one line are two stops.
        keys(
            &mut doc,
            &mut input,
            &plain(&[enter, Up, Up, enter, Up, enter]),
        );
        assert_eq!(
            music(&doc),
            [
                "1: 1/4 1/4 snare",
                "1: 1/2 1/4 side-stick",
                "2: 0/1 1/4 kick",
            ],
            "{profile:?}"
        );
        // Every drum can be reached.
        let all = staff(&doc).drums.len();
        keys(&mut doc, &mut input, &plain(&[Down; 4]));
        let lowest = written_drums(staff(&doc))[0].0.to_owned();
        assert_eq!(input.drum(doc.score()), Some(lowest));
        keys(&mut doc, &mut input, &plain(&vec![Up; all - 1]));
        assert_eq!(input.drum(doc.score()).as_deref(), Some("crash-2"));
        // Past the last one Dorico goes to the next staff.
        keys(&mut doc, &mut input, &plain(&vec![Down; all]));
        let left = input.drum(doc.score()).is_none();
        assert_eq!(left, profile == Profile::Dorico);
    }
}

#[test]
fn dorico_chords_and_rests() {
    let (mut doc, mut input) = kit(Profile::Dorico);
    keys(
        &mut doc,
        &mut input,
        &plain(&[
            Digit(5),
            Letter('q'),
            Letter('g'),
            Letter('c'),
            Letter('q'),
            Symbol(','),
            Letter('y'),
            Symbol(','),
            Letter('c'),
        ]),
    );
    assert_eq!(music(&doc), ["1: 0/1 1/8 snare+hihat", "1: 1/4 1/8 snare"]);
}

#[test]
fn insert_mode_pushes_the_drums_along() {
    for profile in [Profile::Sibelius, Profile::Dorico] {
        let (mut doc, mut input) = kit(profile);
        keys(&mut doc, &mut input, &plain(&[Letter('c')]));
        caret_at(&mut input, Fraction::ZERO);
        input.mode = notare_engine::edit::EntryMode::Insert;
        keys(&mut doc, &mut input, &plain(&[Letter('g')]));
        assert_eq!(
            music(&doc),
            ["1: 0/1 1/4 hihat", "1: 1/4 1/4 snare"],
            "{profile:?}"
        );
        doc.undo();
        assert_eq!(music(&doc), ["1: 0/1 1/4 snare"], "{profile:?}");
    }
}

#[test]
fn triplets_and_flams() {
    let (mut doc, mut input) = kit(Profile::Sibelius);
    keys(
        &mut doc,
        &mut input,
        &[
            KeyPress::plain(Pad(PadKey::Digit(3))),
            KeyPress::plain(Letter('c')),
            with(Digit(3), false, true, false),
            KeyPress::plain(Letter('c')),
        ],
    );
    // A foot in the middle of the triplet is part of it.
    let effect = input.enter_drum(&mut doc, "kick");
    assert!(matches!(effect, Effect::Edited(_)));
    assert_eq!(
        music(&doc),
        [
            "1: 0/1 1/12 snare",
            "1: 1/12 1/12 snare",
            "1: 1/6 1/12 kick"
        ]
    );
    input.next.duration = f(1, 4);
    keys(&mut doc, &mut input, &plain(&[Symbol(';')]));
    input.enter_drum(&mut doc, "snare");
    keys(&mut doc, &mut input, &plain(&[Symbol(';')]));
    input.enter_drum(&mut doc, "snare");
    assert_eq!(
        music(&doc)[3..],
        ["1: 1/4 1/8 snare grace", "1: 1/4 1/4 snare"]
    );
}

#[test]
fn a_letter_changes_the_selected_drum() {
    let (mut doc, mut input) = kit(Profile::Sibelius);
    keys(
        &mut doc,
        &mut input,
        &plain(&[Letter('g'), Escape, Letter('c'), Letter('c')]),
    );
    assert_eq!(music(&doc), ["1: 0/1 1/4 snare", "1: 1/4 1/4 snare"]);
    // The arrows go to the next drum. Pitches mean nothing here.
    keys(&mut doc, &mut input, &plain(&[Up]));
    assert_eq!(music(&doc)[1], "1: 1/4 1/4 side-stick");
    let effect = input.key(&mut doc, KeyPress::plain(Pad(PadKey::Digit(8))));
    assert_eq!(effect, Effect::Status("A drum has no pitch".into()));
}

#[test]
fn reinput_changes_the_drums_and_keeps_the_rhythm() {
    let (mut doc, mut input) = kit(Profile::Dorico);
    keys(
        &mut doc,
        &mut input,
        &plain(&[Digit(5), Letter('g'), Digit(6), Letter('g')]),
    );
    caret_at(&mut input, Fraction::ZERO);
    keys(
        &mut doc,
        &mut input,
        &plain(&[Letter('l'), Letter('c'), Letter('c')]),
    );
    assert_eq!(music(&doc), ["1: 0/1 1/8 snare", "1: 1/8 1/4 snare"]);
    assert!(!input.reinput);
}

#[test]
fn small_percussion() {
    // One drum answers to every letter.
    let (mut doc, mut input) = percussion(Profile::Sibelius, "Shaker", "s-shaker");
    keys(&mut doc, &mut input, &plain(&[Letter('a'), Letter('e')]));
    assert_eq!(music(&doc), ["1: 0/1 1/4 shaker", "1: 1/4 1/4 shaker"]);
    // A single line is the middle line of five.
    let (mut doc, mut input) = percussion(Profile::Sibelius, "Cajon", "s-cajon");
    keys(&mut doc, &mut input, &plain(&[Letter('a'), Letter('c')]));
    assert_eq!(music(&doc), ["1: 0/1 1/4 bass", "1: 1/4 1/4 slap"]);
    let effect = input.key(&mut doc, KeyPress::plain(Letter('e')));
    assert!(matches!(effect, Effect::Status(_)));
}

#[test]
fn drums_and_pitches_keep_to_their_staves() {
    let (mut doc, mut input) = kit(Profile::Sibelius);
    keys(&mut doc, &mut input, &plain(&[Letter('c')]));
    let clip = input.copy(&doc).unwrap();
    let mut target = input.cursor.caret.clone().unwrap();
    target.loc.staff = "s-acoustic-guitar".into();
    let before = doc.score().clone();
    let effect = input.paste(&mut doc, &clip, &target);
    assert!(matches!(effect, Effect::Status(_)));
    let effect = input.key(&mut doc, with(Down, true, true, false));
    assert!(matches!(effect, Effect::Status(_)));
    assert_eq!(*doc.score(), before);
}

#[test]
fn a_drum_the_music_uses_stays_in_the_map() {
    let (mut doc, mut input) = kit(Profile::Sibelius);
    keys(&mut doc, &mut input, &plain(&[Letter('c')]));
    let without = |doc: &Document, id: &str| {
        let mut drums = staff(doc).drums.clone();
        drums.shift_remove(id);
        Command::SetDrumMap {
            staff: KIT.into(),
            drums,
        }
    };
    let command = without(&doc, "snare");
    assert!(doc.apply(command).is_err());
    let command = without(&doc, "crash-2");
    doc.apply(command).unwrap();
    assert!(!staff(&doc).drums.contains_key("crash-2"));
}
