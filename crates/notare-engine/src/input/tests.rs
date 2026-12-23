//! Tests of note input that no one file of it covers.

use super::*;
use crate::templates::{self, Template};
use KeyCode::*;
use notare_model::{Key, TimeSignature};

fn press(input: &mut NoteInput, doc: &mut Document, keys: &[KeyPress]) {
    for &k in keys {
        let effect = input.key(doc, k);
        assert!(
            !matches!(effect, Effect::Status(_) | Effect::Unhandled),
            "{k:?}: {effect:?}"
        );
    }
}

fn k(code: KeyCode) -> KeyPress {
    KeyPress::plain(code)
}

fn shift(code: KeyCode) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            shift: true,
            ..Default::default()
        },
    )
}

fn cmd(code: KeyCode) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            command: true,
            ..Default::default()
        },
    )
}

fn letters(s: &str) -> Vec<KeyPress> {
    s.chars().map(|c| k(Letter(c))).collect()
}

fn start(doc: &Document, input: &mut NoteInput, staff: &str) {
    let section = doc.score().arrangement[0].section_id.clone();
    input.start(Caret {
        loc: Loc {
            section,
            staff: staff.into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
}

fn pitches(doc: &Document, staff: &str, voice: usize) -> Vec<(String, Fraction)> {
    let score = doc.score();
    let s = &score.sections[&score.arrangement[0].section_id];
    s.staves[staff].voices[voice]
        .iter()
        .map(|e| {
            let names: Vec<String> = e
                .notes
                .iter()
                .map(|n| {
                    format!(
                        "{}{}",
                        transpose::format_note_name(
                            n.pitch().unwrap().step,
                            n.pitch().unwrap().alter
                        ),
                        n.pitch().unwrap().octave
                    )
                })
                .collect();
            let name = if names.is_empty() {
                "r".into()
            } else {
                names.join("+")
            };
            (name, e.dur)
        })
        .collect()
}

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

#[test]
fn sibelius_letters_take_the_nearest_octave_and_the_key() {
    let mut doc = Document::new(bare(Template::LeadSheet));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let section = doc.score().arrangement[0].section_id.clone();
    doc.apply(Command::SetKey {
        section,
        key: Key {
            fifths: 1,
            ..Default::default()
        },
    })
    .unwrap();
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    // Quarter notes G A B C D, F (sharp from the key), then an
    // eighth-note E and a dotted quarter with a flat.
    press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(4)))]);
    press(&mut input, &mut doc, &letters("gabcdf"));
    press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(3)))]);
    press(&mut input, &mut doc, &letters("e"));
    press(
        &mut input,
        &mut doc,
        &[
            k(Pad(PadKey::Digit(4))),
            k(Pad(PadKey::Dot)),
            k(Pad(PadKey::Digit(9))),
        ],
    );
    press(&mut input, &mut doc, &letters("b"));
    let got = pitches(&doc, "s-voice", 0);
    let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["G4", "A4", "B4", "C5", "D5", "F#5", "E5", "Bb4"]);
    assert_eq!(got[6].1, f(1, 8));
    assert_eq!(got[7].1, f(3, 8));
    assert!(input.cursor.selected.is_some());
}

#[test]
fn sibelius_chords_ties_rests_and_octaves() {
    let mut doc = Document::new(bare(Template::LeadSheet));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    press(&mut input, &mut doc, &letters("c"));
    // A third above C, then a third above that: a C major triad.
    press(&mut input, &mut doc, &[k(Digit(3)), k(Digit(3))]);
    // Tie it, then the same chord again by typing C and adding E and G.
    press(&mut input, &mut doc, &[k(Pad(PadKey::Enter))]);
    press(&mut input, &mut doc, &letters("c"));
    press(
        &mut input,
        &mut doc,
        &[shift(Letter('e')), shift(Letter('g'))],
    );
    // A rest, then a C an octave up.
    press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(0)))]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[cmd(Up)]);
    let got = pitches(&doc, "s-voice", 0);
    let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
    // The rest is written once (r) and voice 1 is complete.
    assert_eq!(names, ["C5+E5+G5", "C5+E5+G5", "r", "C6"]);
    let s = &doc.score().sections[&doc.score().arrangement[0].section_id];
    assert!(s.staves["s-voice"].voices[0][0].notes.iter().all(|n| n.tie));
    // Undo takes back the octave.
    doc.undo();
    assert_eq!(pitches(&doc, "s-voice", 0)[3].0, "C5");
}

#[test]
fn sibelius_triplets_and_voices() {
    let mut doc = Document::new(bare(Template::LeadSheet));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(3)))]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[cmd(Digit(3))]);
    press(&mut input, &mut doc, &letters("de"));
    press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(5)))]);
    press(&mut input, &mut doc, &letters("f"));
    let got = pitches(&doc, "s-voice", 0);
    assert_eq!(got[0], ("C5".into(), f(1, 12)));
    assert_eq!(got[2], ("E5".into(), f(1, 12)));
    assert_eq!(got[3], ("F5".into(), f(1, 2)));
    let s = &doc.score().sections[&doc.score().arrangement[0].section_id];
    assert_eq!(s.staves["s-voice"].tuplets.len(), 1);

    // Voice 2 from the start of the bar.
    let alt2 = KeyPress::with(
        Digit(2),
        Mods {
            alt: true,
            ..Default::default()
        },
    );
    press(&mut input, &mut doc, &[alt2]);
    input.cursor.caret.as_mut().unwrap().at = Fraction::ZERO;
    input.next.last = None;
    press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(6)))]);
    press(&mut input, &mut doc, &letters("c"));
    let v2 = pitches(&doc, "s-voice", 1);
    assert_eq!(v2, vec![("C5".to_string(), f(1, 1))]);
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn transposing_instruments_are_typed_as_written() {
    let mut score = bare(Template::Blank);
    let tpt = templates::instrument("Trumpet in Bb").unwrap();
    edit::apply(&mut score, Command::AddInstrument { instrument: tpt }).unwrap();
    let mut doc = Document::new(score);
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-trumpet-in-bb");
    press(&mut input, &mut doc, &letters("d"));
    // Written D sounds C.
    assert_eq!(pitches(&doc, "s-trumpet-in-bb", 0)[0].0, "C5");
    // In concert pitch, the same key types a D.
    input.prefs.instrument_pitch = false;
    input.next.last = None;
    press(&mut input, &mut doc, &letters("d"));
    assert_eq!(pitches(&doc, "s-trumpet-in-bb", 0)[1].0, "D5");
}

fn finale(profile: Profile) -> (Document, NoteInput) {
    let (doc, mut input) = lead_sheet();
    input.prefs.profile = profile;
    (doc, input)
}

fn event(doc: &Document, i: usize) -> &notare_model::Event {
    &section_of(doc).staves["s-voice"].voices[0][i]
}

#[test]
fn finale_full_keyboard() {
    let (mut doc, mut input) = finale(Profile::FinaleSimple);
    // Keypad 6 is a half; 5 a quarter, sharpened with =; 4 an eighth,
    // dotted after it is typed.
    press(&mut input, &mut doc, &[pad(6), k(Letter('e'))]);
    press(&mut input, &mut doc, &[pad(5), k(Letter('f'))]);
    press(&mut input, &mut doc, &[k(Symbol('='))]);
    press(&mut input, &mut doc, &[pad(4), k(Letter('g'))]);
    press(&mut input, &mut doc, &[k(Symbol('.'))]);
    // The number row adds a third above; T ties; keypad 0 is a rest.
    press(&mut input, &mut doc, &[k(Digit(3)), k(Letter('t'))]);
    press(&mut input, &mut doc, &[pad(3), pad(0)]);
    // Enter types at the caret's height: down a step from B4 is A4.
    press(&mut input, &mut doc, &[k(Down), k(Enter)]);
    let got = pitches(&doc, "s-voice", 0);
    let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["E5", "F#5", "G5+B5", "r", "A4"]);
    assert_eq!(got[2].1, f(3, 16));
    assert_eq!(got[3].1, f(1, 16));
    // Without a selection the number row says where durations are.
    input.cursor.selected = None;
    assert!(matches!(
        input.key(&mut doc, k(Digit(5))),
        Effect::Status(_)
    ));
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn finale_laptop_set() {
    let (mut doc, mut input) = finale(Profile::FinaleLaptop);
    // 0 to 8 pick durations; F2 to F8 and Shift+F2 to F9 add intervals.
    press(&mut input, &mut doc, &[k(Digit(0)), k(Letter('c'))]);
    press(&mut input, &mut doc, &[k(Digit(1)), k(Letter('d')), k(Tab)]);
    press(&mut input, &mut doc, &[k(Digit(5)), k(Letter('c'))]);
    press(&mut input, &mut doc, &[k(F(6)), shift(F(3))]);
    press(&mut input, &mut doc, &[mods(F(9), true, true, false)]);
    let got = pitches(&doc, "s-voice", 0);
    assert_eq!(got[0].1, f(1, 128));
    assert_eq!(got[1].1, f(1, 64));
    assert_eq!(got[3].0, "A4+C5+A5+B6");
    // = and - go by half steps; Alt+= and Alt+- set a sharp and a flat.
    press(&mut input, &mut doc, &[k(Letter('g')), k(Symbol('='))]);
    assert_eq!(names(&doc, "s-voice", 0)[4], "G#4");
    press(&mut input, &mut doc, &[k(Symbol('-')), k(Symbol('-'))]);
    assert_eq!(names(&doc, "s-voice", 0)[4], "Gb4");
    press(
        &mut input,
        &mut doc,
        &[mods(Symbol('='), false, false, true)],
    );
    assert_eq!(names(&doc, "s-voice", 0)[4], "G#4");
    // The numeric keypad is not part of this set.
    assert_eq!(input.key(&mut doc, pad(5)), Effect::Unhandled);
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn finale_changes_the_note_just_typed() {
    let (mut doc, mut input) = finale(Profile::FinaleSimple);
    let alt = |code| mods(code, false, false, true);
    press(&mut input, &mut doc, &letters("c"));
    // Alt+A then S; the staccato survives Alt+4, and the caret follows.
    assert!(matches!(
        input.key(&mut doc, alt(Letter('a'))),
        Effect::Status(_)
    ));
    press(&mut input, &mut doc, &[k(Letter('s')), alt(Digit(4))]);
    assert_eq!(event(&doc, 0).articulations, [Articulation::Staccato]);
    assert_eq!(event(&doc, 0).dur, f(1, 8));
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(1, 8));
    assert_eq!(
        input.next.duration,
        f(1, 4),
        "the next note keeps its value"
    );
    press(&mut input, &mut doc, &[pad(4), k(Letter('c'))]);
    // Shift+T ties back.
    press(&mut input, &mut doc, &[shift(Letter('t'))]);
    assert!(event(&doc, 0).notes[0].tie);
    // / breaks the automatic beam, joins it again; Shift+/ clears it.
    press(&mut input, &mut doc, &[k(Symbol('/'))]);
    assert_eq!(event(&doc, 1).beam, Some(notare_model::BeamMode::Start));
    press(&mut input, &mut doc, &[k(Symbol('/'))]);
    assert_eq!(event(&doc, 1).beam, Some(notare_model::BeamMode::Middle));
    press(&mut input, &mut doc, &[shift(Symbol('?'))]);
    assert_eq!(event(&doc, 1).beam, None);
    // L flips the stem, Shift+L clears it.
    press(&mut input, &mut doc, &[k(Letter('l'))]);
    assert!(event(&doc, 1).stem.is_some());
    press(&mut input, &mut doc, &[shift(Letter('l'))]);
    assert!(event(&doc, 1).stem.is_none());
    // Double accidentals, and \ and Alt+E respell.
    press(&mut input, &mut doc, &[shift(Symbol('+'))]);
    assert_eq!(names(&doc, "s-voice", 0)[1], "C##5");
    press(&mut input, &mut doc, &[shift(Symbol('_'))]);
    assert_eq!(names(&doc, "s-voice", 0)[1], "Cbb5");
    press(&mut input, &mut doc, &[k(Symbol('=')), k(Symbol('\\'))]);
    assert_eq!(names(&doc, "s-voice", 0)[1], "Db5");
    press(&mut input, &mut doc, &[alt(Letter('e'))]);
    assert_eq!(names(&doc, "s-voice", 0)[1], "C#5");
    // 9 makes the note just typed the first of a triplet.
    press(&mut input, &mut doc, &[k(Letter('d')), k(Digit(9))]);
    press(&mut input, &mut doc, &letters("ef"));
    assert_eq!(names(&doc, "s-voice", 0)[2..5], ["D5", "E5", "F5"]);
    assert_eq!(section_of(&doc).staves["s-voice"].tuplets.len(), 1);
    // Alt+9 asks for a ratio.
    assert_eq!(
        input.key(&mut doc, alt(Digit(9))),
        Effect::Popover(Popover::Tuplet)
    );
    press(&mut input, &mut doc, &letters("g"));
    assert!(matches!(
        input.enter(&mut doc, Popover::Tuplet, "5:4", false),
        Ok(Effect::Edited(_))
    ));
    assert_eq!(section_of(&doc).staves["s-voice"].tuplets[1].ratio, [5, 4]);
    // Keys that wait for a feature do nothing.
    for key in [k(Letter('h')), alt(Symbol('/'))] {
        assert_eq!(input.key(&mut doc, key), Effect::Unhandled, "{key:?}");
    }
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn finale_graces_layers_and_sticky_articulations() {
    let (mut doc, mut input) = finale(Profile::FinaleSimple);
    let alt = |code| mods(code, false, false, true);
    // Alt+G: the D becomes a grace note on the next note typed.
    press(&mut input, &mut doc, &[k(Letter('d')), alt(Letter('g'))]);
    press(&mut input, &mut doc, &letters("c"));
    assert_eq!(names(&doc, "s-voice", 0), ["D5", "C5"]);
    assert!(event(&doc, 0).grace.is_some());
    assert_eq!(event(&doc, 1).at, Fraction::ZERO);
    // A dot keeps the grace note.
    press(&mut input, &mut doc, &[k(Symbol('.'))]);
    assert_eq!(names(&doc, "s-voice", 0), ["D5", "C5"]);
    assert_eq!(event(&doc, 1).dur, f(3, 8));
    // Sticky accents, until the same keys turn them off.
    let sticky = mods(Letter('a'), true, true, true);
    let _ = input.key(&mut doc, sticky);
    press(&mut input, &mut doc, &letters("aef"));
    let _ = input.key(&mut doc, sticky);
    press(&mut input, &mut doc, &letters("ag"));
    let accents: Vec<bool> = section_of(&doc).staves["s-voice"].voices[0]
        .iter()
        .map(|e| !e.articulations.is_empty())
        .collect();
    // The last G crosses the barline as two tied notes.
    assert_eq!(accents, [false, true, true, true, false, false]);
    // Shift+Alt+2 is the second voice.
    press(&mut input, &mut doc, &[mods(Digit(2), true, false, true)]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().loc.voice, 1);
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn finale_duration_commits_and_staff_moves() {
    let mut doc = Document::new(bare(Template::ChoirSatb));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::new(InputPrefs {
        profile: Profile::FinaleSimple,
        duration_commits: true,
        ..Default::default()
    });
    start(&doc, &mut input, "s-soprano");
    // Up and a number enter music with no letters.
    press(&mut input, &mut doc, &[k(Up), pad(5), k(Up), pad(4)]);
    let got = pitches(&doc, "s-soprano", 0);
    assert_eq!(got, [("C5".into(), f(1, 4)), ("D5".into(), f(1, 8))]);
    // Ctrl+Down goes to the staff below, at the same place.
    press(&mut input, &mut doc, &[cmd(Down)]);
    let caret = input.cursor.caret.clone().unwrap();
    assert_eq!((caret.loc.staff.as_str(), caret.at), ("s-alto", f(3, 8)));
    // Outside input, arrows move the selected note and Shift extends.
    press(&mut input, &mut doc, &[k(Escape)]);
    let section = doc.score().arrangement[0].section_id.clone();
    let first = section_of(&doc).staves["s-soprano"].voices[0][0].id.clone();
    input.cursor.selected = Some((section, first));
    press(&mut input, &mut doc, &[k(Up)]);
    assert_eq!(names(&doc, "s-soprano", 0)[0], "D5");
    press(&mut input, &mut doc, &[shift(Right), shift(Down)]);
    let r = input.cursor.range.clone().unwrap();
    assert_eq!((r.to, r.staves.len()), (f(3, 8), 2));
}

#[test]
fn tuplet_ratios_are_parsed() {
    assert_eq!(parse_ratio("5:4"), Some([5, 4]));
    assert_eq!(parse_ratio(" 7 : 8 "), Some([7, 8]));
    assert_eq!(parse_ratio("6"), Some([6, 4]));
    for bad in ["", "1", "4:4", "3:0", "300", "x:2"] {
        assert_eq!(parse_ratio(bad), None, "{bad}");
    }
}

/// Left and Right move the caret to the next note or rest during note
/// input, in both directions and in every key map that shares them.
#[test]
fn arrows_move_the_caret_by_note_and_rest() {
    for profile in [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
    ] {
        let score = templates::new_score(Template::LeadSheet, "T");
        let mut doc = Document::new(score);
        let mut input = NoteInput::new(InputPrefs {
            profile,
            ..Default::default()
        });
        start(&doc, &mut input, "s-voice");
        press(&mut input, &mut doc, &letters("cdef"));
        let f = Fraction::new;
        let steps = |input: &mut NoteInput, doc: &mut Document, code, n: usize| {
            (0..n)
                .map(|_| {
                    press(input, doc, &[k(code)]);
                    input.cursor.caret.as_ref().unwrap().at
                })
                .collect::<Vec<_>>()
        };
        // Back from the barline, and turning round, without a skip.
        assert_eq!(
            steps(&mut input, &mut doc, Left, 3),
            [f(3, 4), f(1, 2), f(1, 4)]
        );
        assert_eq!(
            steps(&mut input, &mut doc, Right, 2),
            [f(1, 2), f(3, 4)],
            "{profile:?}"
        );
        assert_eq!(
            steps(&mut input, &mut doc, Left, 4),
            [f(1, 2), f(1, 4), f(0, 1), f(0, 1)]
        );
        // An empty bar is one whole rest.
        assert_eq!(
            steps(&mut input, &mut doc, Right, 6),
            [f(1, 4), f(1, 2), f(3, 4), f(1, 1), f(2, 1), f(3, 1)]
        );
        // The caret stops at the end of the section.
        assert_eq!(steps(&mut input, &mut doc, Right, 20)[19], f(4, 1));
        // A bar at a time.
        let ctrl = |code| mods(code, false, true, false);
        press(&mut input, &mut doc, &[ctrl(Left), ctrl(Left)]);
        assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(2, 1));
        press(&mut input, &mut doc, &[ctrl(Right)]);
        assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(3, 1));
        // Starting input on a selected note, the first press isn't lost.
        press(&mut input, &mut doc, &[k(Escape), k(Left)]);
        let caret = input.cursor.caret.clone().unwrap();
        assert_eq!(
            caret.at,
            f(2, 1),
            "{profile:?}: {:?}",
            input.cursor.selected
        );
    }
}

/// From a half note on beat 1, Right goes to beat 3.
#[test]
fn arrows_pass_over_the_beats_inside_a_note() {
    let score = templates::new_score(Template::LeadSheet, "T");
    let mut doc = Document::new(score);
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    press(&mut input, &mut doc, &[pad(5)]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[pad(4)]);
    press(&mut input, &mut doc, &letters("d"));
    press(&mut input, &mut doc, &[k(Left), k(Left)]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, Fraction::ZERO);
    for at in [f(1, 2), f(3, 4), f(1, 1)] {
        press(&mut input, &mut doc, &[k(Right)]);
        assert_eq!(input.cursor.caret.as_ref().unwrap().at, at);
    }
    // A voice that shows nothing has its beats.
    press(&mut input, &mut doc, &[k(Left)]);
    input.cursor.caret.as_mut().unwrap().loc.voice = 1;
    press(&mut input, &mut doc, &[k(Left)]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(1, 2));
    press(&mut input, &mut doc, &[k(Left)]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(1, 4));
}

/// Eighths are stops of their own, a tuplet has no stops inside its
/// notes, and a pick-up counts back from the barline.
#[test]
fn caret_stops() {
    let f = Fraction::new;
    let time = |beats, beat_type| TimeSignature::new(beats, beat_type);
    let bar = |start, length, time: TimeSignature, pickup| SectionBar {
        start,
        length,
        full: time.bar_length(),
        time,
        pickup,
    };
    assert_eq!(
        beats(&bar(f(0, 1), f(3, 8), time(4, 4), true)),
        [f(0, 1), f(1, 8)]
    );
    assert_eq!(
        beats(&bar(f(0, 1), f(3, 4), time(6, 8), false)),
        [f(0, 1), f(3, 8)]
    );
    let mut doc = Document::new(bare(Template::LeadSheet));
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    // An eighth, then a quarter off the beat.
    press(&mut input, &mut doc, &[pad(3)]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[pad(4)]);
    press(&mut input, &mut doc, &letters("d"));
    press(&mut input, &mut doc, &[k(Left), k(Left)]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, Fraction::ZERO);
    press(&mut input, &mut doc, &[k(Right), k(Right)]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(3, 8));
    // Three halves in the time of two: beats 2 to 4 are inside them.
    let mut doc = Document::new(bare(Template::LeadSheet));
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    press(&mut input, &mut doc, &[pad(5)]);
    press(&mut input, &mut doc, &letters("e"));
    press(&mut input, &mut doc, &[mods(Digit(3), false, true, false)]);
    press(&mut input, &mut doc, &letters("fg"));
    for want in [f(2, 3), f(1, 3), f(0, 1)] {
        press(&mut input, &mut doc, &[k(Left)]);
        assert_eq!(input.cursor.caret.as_ref().unwrap().at, want);
    }
}

#[test]
fn editing_outside_note_input() {
    let mut doc = Document::new(bare(Template::LeadSheet));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-voice");
    press(&mut input, &mut doc, &letters("cde"));
    press(&mut input, &mut doc, &[k(Escape)]);
    assert!(!input.active);
    // Left selects D; Up moves it to E; Keypad 5 makes it a half note,
    // which writes over the E after it.
    press(
        &mut input,
        &mut doc,
        &[k(Left), k(Up), k(Pad(PadKey::Digit(5)))],
    );
    let names: Vec<_> = pitches(&doc, "s-voice", 0)
        .into_iter()
        .map(|(n, d)| format!("{n}/{d}"))
        .collect();
    assert_eq!(names, ["C5/1/4", "E5/1/2"]);
    // A letter retypes the selection and starts note input after it;
    // Escape stops input and Delete removes the selection.
    press(&mut input, &mut doc, &letters("a"));
    assert_eq!(pitches(&doc, "s-voice", 0)[1].0, "A5");
    assert!(input.active);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, Fraction::new(3, 4));
    press(&mut input, &mut doc, &[k(Escape), k(Delete)]);
    assert_eq!(pitches(&doc, "s-voice", 0).len(), 1);
    assert_eq!(input.cursor.selected.as_ref().unwrap().1, "e1");
    // Grace note before C: `;` in Sibelius (Ctrl+G is Find next).
    press(&mut input, &mut doc, &[k(Symbol(';'))]);
    let v = pitches(&doc, "s-voice", 0);
    assert_eq!(v[0].0, "D5");
    let issues = notare_model::validate(doc.score());
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn a_diatonic_shift_keeps_to_the_key() {
    let b4 = Pitch {
        step: Step::B,
        alter: 0,
        octave: 4,
    };
    assert_eq!(nearest(Step::C, b4).octave, 5);
    assert_eq!(nearest(Step::F, b4).octave, 4);
    assert_eq!(nearest(Step::E, b4).octave, 5);
}

// ---- Phase 2.6: the Sibelius keys ----

fn mods(code: KeyCode, shift: bool, command: bool, alt: bool) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            shift,
            command,
            alt,
        },
    )
}

fn pad(d: u8) -> KeyPress {
    k(Pad(PadKey::Digit(d)))
}

fn names(doc: &Document, staff: &str, voice: usize) -> Vec<String> {
    pitches(doc, staff, voice)
        .into_iter()
        .map(|p| p.0)
        .collect()
}

/// A new score without the empty bars a new section starts with, so the
/// tests see only what they type.
fn bare(template: Template) -> notare_model::Score {
    let mut score = templates::new_score(template, "T");
    for section in score.sections.values_mut() {
        section.staves.values_mut().for_each(|c| c.voices.clear());
    }
    score
}

fn section_of(doc: &Document) -> &Section {
    &doc.score().sections[&doc.score().arrangement[0].section_id]
}

fn lead_sheet() -> (Document, NoteInput) {
    let mut doc = Document::new(bare(Template::LeadSheet));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::new(InputPrefs {
        mac_keypad: false,
        ..Default::default()
    });
    start(&doc, &mut input, "s-voice");
    (doc, input)
}

#[test]
fn r_repeats_the_note_and_ctrl_numbers_make_tuplets() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[k(Letter('r')), k(Letter('r'))]);
    assert_eq!(names(&doc, "s-voice", 0), ["C5", "C5", "C5"]);
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(3, 4));
    // Ctrl+5 turns the quarter just typed into the first of a quintuplet.
    press(&mut input, &mut doc, &letters("d"));
    press(&mut input, &mut doc, &[cmd(Digit(5))]);
    let s = section_of(&doc);
    assert_eq!(s.staves["s-voice"].tuplets[0].ratio, [5, 4]);
    assert_eq!(pitches(&doc, "s-voice", 0)[3].1, f(1, 5));
    assert_eq!(tuplet_ratio(2), [2, 3]);
    assert_eq!(tuplet_ratio(7), [7, 4]);
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn sticky_tuplets_start_the_next_one() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &[pad(3)]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[cmd(Digit(3))]);
    let _ = input.key(&mut doc, mods(Letter('k'), true, false, true));
    assert!(input.next.sticky_tuplets);
    press(&mut input, &mut doc, &letters("defga"));
    let s = section_of(&doc);
    assert_eq!(s.staves["s-voice"].tuplets.len(), 2);
    assert_eq!(
        names(&doc, "s-voice", 0),
        ["C5", "D5", "E5", "F5", "G5", "A5"]
    );
}

#[test]
fn lines_grow_during_entry_until_a_rest_or_the_stop_key() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[k(Letter('s')), k(Letter('h'))]);
    press(&mut input, &mut doc, &letters("de"));
    // Shift+L stops the hairpin; the slur goes on to F, then a rest
    // stops it.
    press(&mut input, &mut doc, &[shift(Letter('l'))]);
    press(&mut input, &mut doc, &letters("f"));
    press(&mut input, &mut doc, &[pad(0)]);
    let ids: Vec<String> = section_of(&doc).staves["s-voice"].voices[0]
        .iter()
        .map(|e| e.id.clone())
        .collect();
    let lines = &section_of(&doc).lines;
    let slur = lines.iter().find(|l| l.line_type == "slur").unwrap();
    let hairpin = lines
        .iter()
        .find(|l| l.line_type == "hairpin.cresc")
        .unwrap();
    assert_eq!((&slur.from, &slur.to), (&ids[0], &ids[3]));
    assert_eq!((&hairpin.from, &hairpin.to), (&ids[0], &ids[2]));
    assert!(input.open_lines.is_empty());
    // A slur started and stopped on one note is dropped.
    press(&mut input, &mut doc, &letters("g"));
    press(&mut input, &mut doc, &[k(Letter('s')), shift(Letter('s'))]);
    assert_eq!(section_of(&doc).lines.len(), 2);
    // L opens the gallery; an 8va from it grows too.
    assert_eq!(
        input.key(&mut doc, k(Letter('l'))),
        Effect::Gallery(Gallery::Lines)
    );
    assert!(matches!(
        input.pick(&mut doc, Gallery::Lines, 3),
        Effect::Edited(_)
    ));
    press(&mut input, &mut doc, &letters("a"));
    assert_eq!(section_of(&doc).lines[2].line_type, "ottava.8va");
    assert_ne!(section_of(&doc).lines[2].from, section_of(&doc).lines[2].to);
    // One undo takes back the A and the 8va's growth together.
    doc.undo();
    let l = &section_of(&doc).lines[2];
    assert_eq!(l.from, l.to);
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn return_respells_and_alt_arrows_pick_a_chord_note() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &[pad(8)]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[k(Enter)]);
    assert_eq!(names(&doc, "s-voice", 0), ["Db5"]);
    press(&mut input, &mut doc, &[k(Enter)]);
    assert_eq!(names(&doc, "s-voice", 0), ["C#5"]);
    press(&mut input, &mut doc, &[k(Escape)]);
    // A chord: C (sharp from earlier in the bar) E G. Alt+Down picks G, Down moves only it.
    input.cursor.selected = None;
    start(&doc, &mut input, "s-voice");
    input.cursor.caret.as_mut().unwrap().at = f(1, 4);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[k(Digit(3)), k(Digit(3))]);
    press(&mut input, &mut doc, &[mods(Down, false, false, true)]);
    press(&mut input, &mut doc, &[k(Down)]);
    assert_eq!(names(&doc, "s-voice", 0)[1], "C#5+E5+F5");
    // Alt+Up from the bottom picks C; Up moves it to D.
    input.cursor.chord_note = None;
    press(&mut input, &mut doc, &[mods(Up, false, false, true)]);
    press(&mut input, &mut doc, &[k(Up)]);
    assert_eq!(names(&doc, "s-voice", 0)[1], "D5+E5+F5");
}

#[test]
fn keypad_layouts() {
    let (mut doc, mut input) = lead_sheet();
    // F8: 64th, then a double-dotted quarter written as one note.
    press(&mut input, &mut doc, &[k(F(8)), pad(1)]);
    press(&mut input, &mut doc, &letters("c"));
    press(
        &mut input,
        &mut doc,
        &[k(F(7)), pad(4), k(F(8)), k(Pad(PadKey::Dot))],
    );
    press(&mut input, &mut doc, &letters("d"));
    let got = pitches(&doc, "s-voice", 0);
    assert_eq!(got[0].1, f(1, 64));
    assert_eq!(got[1].1, f(7, 16));
    // Keypad + cycles past F9 to F10: 5 is marcato.
    press(&mut input, &mut doc, &[k(Pad(PadKey::Plus)); 2]);
    assert_eq!(input.layout, PadLayout::Articulations);
    press(&mut input, &mut doc, &[pad(5)]);
    let s = section_of(&doc);
    assert_eq!(
        s.staves["s-voice"].voices[0][1].articulations,
        [Articulation::Marcato]
    );
    // F8 7 types grace notes before the next note.
    press(&mut input, &mut doc, &[k(F(8)), pad(7)]);
    press(&mut input, &mut doc, &letters("e"));
    press(&mut input, &mut doc, &[pad(7), k(F(7)), pad(4)]);
    press(&mut input, &mut doc, &letters("f"));
    let v = &section_of(&doc).staves["s-voice"].voices[0];
    let grace = v.iter().find(|e| e.grace.is_some()).unwrap();
    let after = v
        .iter()
        .find(|e| e.grace.is_none() && e.at == grace.at)
        .unwrap();
    assert_eq!(after.notes[0].pitch().unwrap().step, Step::F);
    // F8 0 mid-bar: a bar rest in the next bar, and the caret after it.
    press(&mut input, &mut doc, &[k(F(8)), pad(0)]);
    let caret = input.cursor.caret.as_ref().unwrap().at;
    assert_eq!(caret, f(2, 1));
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn mac_keypad_top_row() {
    let (mut doc, mut input) = lead_sheet();
    input.prefs.mac_keypad = true;
    press(&mut input, &mut doc, &letters("c"));
    press(
        &mut input,
        &mut doc,
        &[
            k(Pad(PadKey::Equal)),
            k(Pad(PadKey::Slash)),
            k(Pad(PadKey::Star)),
        ],
    );
    let e = &section_of(&doc).staves["s-voice"].voices[0][0];
    assert_eq!(
        e.articulations,
        [
            Articulation::Accent,
            Articulation::Staccato,
            Articulation::Tenuto
        ]
    );
}

#[test]
fn laptop_keys() {
    let (mut doc, mut input) = lead_sheet();
    input.prefs.laptop = true;
    press(&mut input, &mut doc, &[k(Digit(5))]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[shift(Digit(3))]);
    assert_eq!(pitches(&doc, "s-voice", 0)[0], ("C5+E5".into(), f(1, 2)));
    press(&mut input, &mut doc, &[mods(Digit(3), true, false, true)]);
    assert_eq!(names(&doc, "s-voice", 0)[0], "A4+C5+E5");
}

#[test]
fn popovers_add_clefs_keys_and_times_and_a_list_instruments() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &[pad(6)]);
    press(&mut input, &mut doc, &letters("c"));
    assert_eq!(
        input.key(&mut doc, k(Letter('q'))),
        Effect::Popover(Popover::Clef)
    );
    assert!(matches!(
        input.enter(&mut doc, Popover::Clef, "bass", false),
        Ok(Effect::Edited(_))
    ));
    assert!(matches!(
        input.enter(&mut doc, Popover::Key, "D", false),
        Ok(Effect::Edited(_))
    ));
    assert!(matches!(
        input.enter(&mut doc, Popover::Time, "3/4", false),
        Ok(Effect::Edited(_))
    ));
    let s = section_of(&doc);
    assert_eq!(s.staves["s-voice"].clef_changes[0].clef, Clef::Bass);
    assert_eq!(s.staves["s-voice"].clef_changes[0].at, f(1, 1));
    assert_eq!(s.key_changes[0].key.fifths, 2);
    assert_eq!(s.time_changes[0].time.beats, 3);
    assert!(input.active, "the caret stays");
    assert!(matches!(
        input.pick(&mut doc, Gallery::Instruments, 5),
        Effect::Edited(_)
    ));
    assert_eq!(doc.score().instruments.len(), 2);
    assert_eq!(Popover::Key.choices()[7].1, "C major, A minor");
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn bars_are_added_inserted_and_deleted() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &[pad(6)]);
    press(&mut input, &mut doc, &letters("cd"));
    press(&mut input, &mut doc, &[cmd(Letter('b'))]);
    assert_eq!(names(&doc, "s-voice", 0), ["C5", "D5", "r"]);
    // Ctrl+Shift+B before the D's bar pushes it on.
    press(&mut input, &mut doc, &[k(Escape)]);
    assert_eq!(input.cursor.selected.as_ref().unwrap().1, "e2");
    press(
        &mut input,
        &mut doc,
        &[mods(Letter('b'), true, true, false)],
    );
    let at: Vec<Fraction> = section_of(&doc).staves["s-voice"].voices[0]
        .iter()
        .map(|e| e.at)
        .collect();
    assert_eq!(at, [f(0, 1), f(2, 1), f(3, 1)]);
    // Ctrl+Backspace deletes the selected note's bar and closes the gap.
    press(&mut input, &mut doc, &[cmd(Backspace)]);
    assert_eq!(names(&doc, "s-voice", 0), ["C5", "r"]);
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn passages_flip_swap_move_and_repeat() {
    let mut doc = Document::new(bare(Template::ChoirSatb));
    doc.force_duration = true;
    doc.short_last_bars = true;
    let mut input = NoteInput::default();
    start(&doc, &mut input, "s-soprano");
    press(&mut input, &mut doc, &letters("cdef"));
    press(&mut input, &mut doc, &[k(Escape)]);
    // Shift+Right twice from the last note's start: select C D by
    // starting at the first note.
    let first = section_of(&doc).staves["s-soprano"].voices[0][0].id.clone();
    let section = doc.score().arrangement[0].section_id.clone();
    input.cursor.selected = Some((section.clone(), first));
    press(&mut input, &mut doc, &[shift(Right)]);
    let r = input.cursor.range.clone().unwrap();
    assert_eq!((r.from, r.to), (f(0, 1), f(1, 2)));
    // R repeats the passage after itself, over E and F.
    press(&mut input, &mut doc, &[k(Letter('r'))]);
    assert_eq!(names(&doc, "s-soprano", 0), ["C5", "D5", "C5", "D5"]);
    assert_eq!(input.cursor.range.as_ref().unwrap().from, f(1, 2));
    // X flips the copied stems.
    press(&mut input, &mut doc, &[k(Letter('x'))]);
    let v = &section_of(&doc).staves["s-soprano"].voices[0];
    assert!(v[2].stem.is_some() && v[3].stem.is_some());
    press(&mut input, &mut doc, &[k(Letter('x'))]);
    let v = &section_of(&doc).staves["s-soprano"].voices[0];
    assert!(v[2].stem.is_none(), "flipping back clears the override");
    // Ctrl+Shift+Down moves them to the alto staff.
    press(&mut input, &mut doc, &[mods(Down, true, true, false)]);
    assert_eq!(names(&doc, "s-alto", 0), ["C5", "D5"]);
    assert_eq!(input.cursor.range.as_ref().unwrap().staves, ["s-alto"]);
    // Shift+V puts them in voice 2.
    press(&mut input, &mut doc, &[shift(Letter('v'))]);
    assert_eq!(names(&doc, "s-alto", 1), ["C5", "D5"]);
    // Shift+Up adds the staff above; Ctrl+Shift+Right takes the bar.
    press(
        &mut input,
        &mut doc,
        &[shift(Up), mods(Right, true, true, false)],
    );
    let r = input.cursor.range.clone().unwrap();
    assert_eq!(r.staves, ["s-soprano", "s-alto"]);
    assert_eq!(r.to, f(2, 1));
    // Tab cycles through the objects.
    input.cursor.range = None;
    press(&mut input, &mut doc, &[k(Tab), k(Tab)]);
    assert!(input.cursor.selected.is_some());
    assert!(notare_model::validate(doc.score()).is_empty());
}

#[test]
fn re_input_pitches_keeps_the_rhythm() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &[pad(5)]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[pad(0), pad(4)]);
    press(&mut input, &mut doc, &letters("de"));
    press(&mut input, &mut doc, &[k(Escape)]);
    start(&doc, &mut input, "s-voice");
    input.reinput = true;
    press(&mut input, &mut doc, &letters("gab"));
    let got = pitches(&doc, "s-voice", 0);
    let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["G4", "r", "A4", "B4"]);
    assert_eq!(got[0].1, f(1, 2));
}

#[test]
fn undo_history() {
    let (mut doc, mut input) = lead_sheet();
    press(&mut input, &mut doc, &letters("cde"));
    assert_eq!(doc.undo_labels(), ["Note", "Note", "Note"]);
    assert_eq!(doc.undo_many(2), 2);
    assert_eq!(names(&doc, "s-voice", 0), ["C5"]);
    assert_eq!(doc.redo_labels().len(), 2);
    assert_eq!(doc.redo_many(5), 2);
    assert_eq!(names(&doc, "s-voice", 0), ["C5", "D5", "E5"]);
}

#[test]
fn respelling_steps_through_the_letters() {
    let p = |step, alter, octave| Pitch {
        step,
        alter,
        octave,
    };
    assert_eq!(respell(p(Step::B, 0, 4)), p(Step::C, -1, 5));
    assert_eq!(respell(p(Step::C, -1, 5)), p(Step::B, 0, 4));
    assert_eq!(respell(p(Step::E, 1, 4)), p(Step::F, 0, 4));
}

#[test]
fn bars_copy_paste_and_clear() {
    let (mut doc, mut input) = lead_sheet();
    doc.short_last_bars = false;
    press(&mut input, &mut doc, &letters("cdef"));
    press(&mut input, &mut doc, &[k(Escape), k(Escape)]);
    let section = doc.score().arrangement[0].section_id.clone();
    let bar = |n: i64| Range {
        section: section.clone(),
        staves: vec!["s-voice".into()],
        from: f(n, 1),
        to: f(n + 1, 1),
    };
    // Copy bar 1 and paste it into bar 2.
    input.cursor.range = Some(bar(0));
    let clip = input.copy(&doc).expect("a bar is selected");
    input.cursor.range = None;
    input.cursor.caret = Some(Caret {
        loc: Loc {
            section: section.clone(),
            staff: "s-voice".into(),
            voice: 0,
        },
        at: f(1, 1),
        pitch: None,
    });
    let target = input.paste_target(doc.score()).unwrap();
    assert!(matches!(
        input.paste(&mut doc, &clip, &target),
        Effect::Edited(_)
    ));
    assert_eq!(
        names(&doc, "s-voice", 0),
        ["C5", "D5", "E5", "F5", "C5", "D5", "E5", "F5"]
    );
    assert_eq!(
        input.cursor.range,
        Some(bar(1)),
        "the pasted bar is selected"
    );
    // Delete clears the last bar to a bar rest; the bar stays.
    press(&mut input, &mut doc, &[k(Delete)]);
    assert_eq!(names(&doc, "s-voice", 0), ["C5", "D5", "E5", "F5", "r"]);
    assert_eq!(bars::section_bars(section_of(&doc)).len(), 2);
    // Undo brings the pasted notes back.
    doc.undo();
    assert_eq!(names(&doc, "s-voice", 0).len(), 8);
}

#[test]
fn a_triplet_after_a_slur_fills_its_three_places() {
    // As in a new score: four empty bars, the last bar kept full.
    let mut doc = Document::new(templates::new_score(Template::LeadSheet, "T"));
    doc.force_duration = true;
    let mut input = NoteInput::new(InputPrefs {
        mac_keypad: false,
        ..Default::default()
    });
    start(&doc, &mut input, "s-voice");
    press(&mut input, &mut doc, &[pad(4)]);
    press(&mut input, &mut doc, &letters("c"));
    press(&mut input, &mut doc, &[k(Letter('s')), pad(3)]);
    press(&mut input, &mut doc, &letters("d"));
    press(&mut input, &mut doc, &[cmd(Digit(3))]);
    press(&mut input, &mut doc, &letters("ef"));
    let got: Vec<_> = section_of(&doc).staves["s-voice"].voices[0]
        .iter()
        .map(|e| (e.at, e.dur, e.notes.len()))
        .collect();
    assert_eq!(
        got[..4],
        [
            (f(0, 1), f(1, 4), 1),
            (f(1, 4), f(1, 12), 1),
            (f(1, 3), f(1, 12), 1),
            (f(5, 12), f(1, 12), 1),
        ],
        "{got:?}"
    );
    assert_eq!(input.cursor.caret.as_ref().unwrap().at, f(1, 2));
    // The slur survives Ctrl+3 and runs from the C to the last note.
    let s = section_of(&doc);
    let v = &s.staves["s-voice"].voices[0];
    assert_eq!(s.lines.len(), 1, "{:?}", s.lines);
    assert_eq!((&s.lines[0].from, &s.lines[0].to), (&v[0].id, &v[3].id));
    assert_eq!(input.open_lines.len(), 1);
}
