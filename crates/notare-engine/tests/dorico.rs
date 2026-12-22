//! What Dorico users expect of their key map, and what every key map gained
//! with it: Force Duration and popovers.

use notare_engine::bars;
use notare_engine::edit::{Command, Document, Loc};
use notare_engine::input::{
    Caret, Effect, KeyCode, KeyPress, Marking, Mods, NoteInput, Popover, Profile, Range,
};
use notare_engine::templates::{Template, new_score};
use notare_engine::transpose::format_note_name;
use notare_model::{Articulation, BarlineType, Fraction, Grace, Section};

use KeyCode::*;

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn start(profile: Profile, template: Template, staff: usize) -> (Document, NoteInput) {
    let mut doc = Document::new(new_score(template, "T"));
    // Most of these tests are about what a key does, not how a note splits.
    doc.force_duration = true;
    let mut input = NoteInput::default();
    input.profile = profile;
    let section = doc.score().arrangement[0].section_id.clone();
    let staff = doc
        .score()
        .instruments
        .iter()
        .flat_map(|i| &i.staves)
        .nth(staff)
        .expect("a staff")
        .id
        .clone();
    input.start(Caret {
        loc: Loc {
            section,
            staff,
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    (doc, input)
}

fn dorico() -> (Document, NoteInput) {
    start(Profile::Dorico, Template::LeadSheet, 0)
}

/// Types keys written as `6 c S+A+d`: S shift, C Ctrl or Cmd, A Alt.
fn keys(doc: &mut Document, input: &mut NoteInput, text: &str) {
    for word in text.split_whitespace() {
        let mut mods = Mods::default();
        let mut key = word;
        while let Some((m, rest)) = key.split_once('+').filter(|(_, r)| !r.is_empty()) {
            match m {
                "S" => mods.shift = true,
                "C" => mods.command = true,
                "A" => mods.alt = true,
                _ => panic!("{word}"),
            }
            key = rest;
        }
        let code = match key {
            "space" => Space,
            "left" => Left,
            "right" => Right,
            "up" => Up,
            "down" => Down,
            "back" => Backspace,
            "enter" => Enter,
            "esc" => Escape,
            _ => {
                let c = key.chars().next().expect("a key");
                assert_eq!(key.chars().count(), 1, "{word}");
                match c {
                    'a'..='z' => Letter(c),
                    '0'..='9' => Digit(c as u8 - b'0'),
                    _ => Symbol(c),
                }
            }
        };
        let effect = input.key(doc, KeyPress::with(code, mods));
        assert!(!matches!(effect, Effect::Unhandled), "{word}");
    }
}

fn section(doc: &Document) -> &Section {
    let score = doc.score();
    &score.sections[&score.arrangement[0].section_id]
}

/// A voice as `C5 1/4, D5 1/2~, r 1/4`; `~` is a tie and `/` a slash.
fn voice(doc: &Document, staff: usize, v: usize) -> String {
    let id = &doc
        .score()
        .instruments
        .iter()
        .flat_map(|i| &i.staves)
        .nth(staff)
        .expect("a staff")
        .id;
    let Some(events) = section(doc).staves.get(id).and_then(|c| c.voices.get(v)) else {
        return String::new();
    };
    let last = events.iter().rposition(|e| !e.notes.is_empty());
    events[..last.map_or(0, |i| i + 1)]
        .iter()
        .map(|e| {
            let names: Vec<String> = e
                .notes
                .iter()
                .map(|n| {
                    format!(
                        "{}{}",
                        format_note_name(n.pitch.step, n.pitch.alter),
                        n.pitch.octave
                    )
                })
                .collect();
            let name = if names.is_empty() {
                "r".to_owned()
            } else {
                names.join("+")
            };
            let dur = if e.grace.is_some() {
                "grace".to_owned()
            } else {
                format!("{}/{}", e.dur.num(), e.dur.den())
            };
            let tie = if e.notes.iter().any(|n| n.tie) {
                "~"
            } else {
                ""
            };
            let slash = if e.slash { " slash" } else { "" };
            format!("{name} {dur}{tie}{slash}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn valid(doc: &Document) {
    assert_eq!(notare_model::validate(doc.score()), vec![]);
}

fn enter(doc: &mut Document, input: &mut NoteInput, popover: Popover, text: &str) -> Effect {
    input
        .enter(doc, popover, text, false)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[test]
fn durations_accidentals_and_octaves_come_before_the_letter() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c = c - e 0 b S+A+c C+A+c 7 . d");
    assert_eq!(
        voice(&doc, 0, 0),
        "C5 1/4, C#5 1/4, Eb5 1/4, B4 1/4, C5 1/4, C4 1/4, D4 1/2~, D4 1/4"
    );
    valid(&doc);
}

#[test]
fn a_duration_pressed_twice_is_dotted() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 6 c 5 c");
    assert_eq!(voice(&doc, 0, 0), "C5 3/8, C5 1/8");
    // Alt+. goes through two, three and four dots.
    keys(&mut doc, &mut input, "6 A+. A+. c");
    assert_eq!(voice(&doc, 0, 0), "C5 3/8, C5 1/8, C5 7/16");
}

#[test]
fn space_moves_on_and_the_comma_types_rests() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c space d , e y , f");
    // Space writes nothing, so voice 1 shows a rest there; typed rests are
    // written.
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D5 1/4, r 1/4, r 1/4, F5 1/4");
    let at: Vec<Fraction> = section(&doc).staves["s-voice"].voices[0]
        .iter()
        .take(5)
        .map(|e| e.at)
        .collect();
    assert_eq!(at, [f(0, 1), f(1, 2), f(3, 4), f(1, 1), f(5, 4)]);
}

#[test]
fn chord_mode_stacks_at_the_caret_until_space() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 q c e g C+A+g space f a");
    assert_eq!(voice(&doc, 0, 0), "G4+C5+E5+G5 1/4, F4+A4 1/4");
    // Leaving chord mode moves on, so the next note doesn't replace it.
    keys(&mut doc, &mut input, "q c");
    assert_eq!(voice(&doc, 0, 0), "G4+C5+E5+G5 1/4, F4+A4 1/4, C5 1/4");
}

#[test]
fn pitch_before_duration() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "k c 6 d 5 5 q e g 7");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D5 1/8, E5+G5 1/2");
}

#[test]
fn articulations_stay_on_until_pressed_again() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 ] c d ] ~ e ~ f");
    let marks: Vec<Vec<Articulation>> = section(&doc).staves["s-voice"].voices[0][..4]
        .iter()
        .map(|e| e.articulations.clone())
        .collect();
    use Articulation::{Staccato, Tenuto};
    assert_eq!(
        marks,
        [
            vec![Staccato],
            vec![Staccato],
            vec![Tenuto, Staccato],
            vec![]
        ]
    );
    // Outside input they go on every selected note.
    keys(&mut doc, &mut input, "esc C+S+a [");
    assert!(
        section(&doc).staves["s-voice"].voices[0][..4]
            .iter()
            .all(|e| e.articulations.contains(&Articulation::Accent))
    );
}

#[test]
fn tuplets_run_until_they_are_ended() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "5");
    enter(&mut doc, &mut input, Popover::Tuplet, "3:2");
    keys(&mut doc, &mut input, "c d e f g a : 6 b");
    assert_eq!(
        voice(&doc, 0, 0),
        "C5 1/12, D5 1/12, E5 1/12, F5 1/12, G5 1/12, A5 1/12, B5 1/4"
    );
    assert_eq!(section(&doc).staves["s-voice"].tuplets.len(), 2);
    // A letter after the ratio is the value it counts.
    enter(&mut doc, &mut input, Popover::Tuplet, "5:4x");
    keys(&mut doc, &mut input, "c");
    assert!(voice(&doc, 0, 0).ends_with("C6 1/20"));
    valid(&doc);
}

#[test]
fn grace_notes_lead_into_the_next_note() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 A+/ / c d / e A+/ / f / g");
    assert_eq!(
        voice(&doc, 0, 0),
        "C5 grace, D5 grace, E5 1/4, F5 grace, G5 1/4"
    );
    let v = &section(&doc).staves["s-voice"].voices[0];
    assert_eq!(v[0].grace, Some(Grace::Appoggiatura));
    assert_eq!(v[3].grace, Some(Grace::Acciaccatura));
}

#[test]
fn voices_and_slashes() {
    let (mut doc, mut input) = dorico();
    keys(
        &mut doc,
        &mut input,
        "7 c d C+left S+v 7 a S+A+v C+left 6 b b",
    );
    assert_eq!(voice(&doc, 0, 0), "C5 1/2, D5 1/2");
    assert_eq!(voice(&doc, 0, 1), "A4 1/2");
    assert_eq!(voice(&doc, 0, 2), "B4 1/4 slash, B4 1/4 slash");
    // V goes round the staff's voices.
    keys(&mut doc, &mut input, "v");
    assert_eq!(input.caret.as_ref().unwrap().loc.voice, 0);
    keys(&mut doc, &mut input, "v v c");
    assert!(voice(&doc, 0, 2).ends_with("C5 1/4 slash"));
}

#[test]
fn the_caret_moves_by_grid_bar_and_staff() {
    let (mut doc, mut input) = start(Profile::Dorico, Template::VoiceAndPiano, 0);
    let at = |i: &NoteInput| i.caret.as_ref().unwrap().at;
    let staff = |i: &NoteInput| i.caret.as_ref().unwrap().loc.staff.clone();
    keys(&mut doc, &mut input, "right");
    assert_eq!(at(&input), f(1, 8));
    keys(&mut doc, &mut input, "A+[ right");
    assert_eq!(at(&input), f(3, 16));
    keys(&mut doc, &mut input, "C+right");
    assert_eq!(at(&input), f(1, 1));
    keys(&mut doc, &mut input, "C+right C+left C+left");
    assert_eq!(at(&input), f(0, 1));
    let top = staff(&input);
    keys(&mut doc, &mut input, "C+down");
    let bottom = staff(&input);
    keys(&mut doc, &mut input, "up up");
    assert_eq!(staff(&input), top);
    assert_ne!(bottom, top);
}

#[test]
fn insert_mode_pushes_its_scope_up_to_the_stop() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c d e f C+left i g");
    assert_eq!(voice(&doc, 0, 0), "G4 1/4, C5 1/4, D5 1/4, E5 1/4, F5 1/4");
    valid(&doc);
    // With a stop, nothing after it moves.
    let (mut doc, mut input) = dorico();
    keys(
        &mut doc,
        &mut input,
        "6 c d e f C+left right right right right",
    );
    assert_eq!(input.caret.as_ref().unwrap().at, f(1, 2));
    keys(&mut doc, &mut input, "S+A+i C+left i g");
    assert_eq!(voice(&doc, 0, 0), "G4 1/4, C5 1/4, E5 1/4, F5 1/4");
    // A half note pushed over a barline is tied across it.
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "7 c d C+left 6 i g");
    assert_eq!(voice(&doc, 0, 0), "G4 1/4, C5 1/2, D5 1/4~, D5 1/4");
    valid(&doc);
}

#[test]
fn lock_duration_keeps_the_rhythm_and_ends_with_it() {
    let (mut doc, mut input) = dorico();
    keys(
        &mut doc,
        &mut input,
        "7 . c d 5 e f C+left C+left l g a b c",
    );
    assert_eq!(voice(&doc, 0, 0), "G4 3/4, A4 1/4~, A4 1/2, B4 1/8, C5 1/8");
    assert!(!input.reinput, "it ended with the last note");
}

#[test]
fn alt_and_the_arrows_change_the_selection() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c d esc");
    keys(&mut doc, &mut input, "A+up S+A+up C+A+down");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, E#4 1/4");
    keys(&mut doc, &mut input, "A+= A+-");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, E#4 1/4");
    // Later by the grid, longer by the grid, twice as long.
    keys(&mut doc, &mut input, "A+right");
    assert_eq!(input.caret.as_ref().unwrap().at, f(3, 8));
    keys(&mut doc, &mut input, "S+A+right");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, E#4 3/8");
    keys(&mut doc, &mut input, "C+S+A+right");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, E#4 1/2~, E#4 1/8~, E#4 1/8");
    keys(&mut doc, &mut input, "C+S+A+left A+left");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, E#4 3/8");
    // Cut by the grid.
    keys(&mut doc, &mut input, "A+u");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, E#4 1/8, E#4 1/8, E#4 1/8");
    valid(&doc);
}

#[test]
fn alt_u_cuts_a_note_at_the_caret() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "7 c C+left right right A+u");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, C5 1/4");
}

#[test]
fn moving_notes_carries_what_hangs_on_them() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c s d S+s e esc");
    let id = |doc: &Document, i: usize| section(doc).staves["s-voice"].voices[0][i].id.clone();
    let first = id(&doc, 0);
    let sec = doc.score().arrangement[0].section_id.clone();
    doc.apply(Command::SetLyric {
        target: notare_engine::edit::LyricTarget::Section(sec),
        event: first.clone(),
        text: Some("la".into()),
        syllabic: None,
        extend: false,
    })
    .unwrap();
    keys(&mut doc, &mut input, "C+S+a A+right");
    assert_eq!(section(&doc).staves["s-voice"].voices[0][0].at, f(1, 8));
    assert_eq!(section(&doc).lyrics[0].event, first);
    assert_eq!(section(&doc).lines.len(), 1);
    assert_eq!(section(&doc).lines[0].from, first);
    valid(&doc);
    doc.undo();
    assert_eq!(section(&doc).staves["s-voice"].voices[0][0].at, f(0, 1));
}

#[test]
fn a_tuplet_moves_whole_and_never_over_a_barline() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "5");
    enter(&mut doc, &mut input, Popover::Tuplet, "3:2");
    keys(&mut doc, &mut input, "c d e esc A+] A+right");
    let v = &section(&doc).staves["s-voice"];
    assert_eq!(v.voices[0][0].at, f(1, 4));
    assert_eq!(v.tuplets.len(), 1);
    keys(&mut doc, &mut input, "A+right A+right A+[");
    let effect = input.key(
        &mut doc,
        KeyPress::with(
            Right,
            Mods {
                alt: true,
                ..Default::default()
            },
        ),
    );
    assert!(matches!(effect, Effect::Status(_)), "{effect:?}");
    assert_eq!(section(&doc).staves["s-voice"].voices[0][0].at, f(3, 4));
    valid(&doc);
}

#[test]
fn force_duration_works_the_same_in_every_key_map() {
    let new = Document::new(new_score(Template::LeadSheet, "T"));
    assert!(!new.force_duration, "it is off by default");
    for profile in Profile::ALL {
        let type_half_on_two = |force: bool| {
            let (mut doc, mut input) = start(profile, Template::LeadSheet, 0);
            doc.force_duration = force;
            input.choose_duration(&mut doc, f(1, 4));
            keys(&mut doc, &mut input, "c");
            input.choose_duration(&mut doc, f(1, 2));
            keys(&mut doc, &mut input, "d");
            input.choose_duration(&mut doc, f(1, 1));
            keys(&mut doc, &mut input, "e");
            valid(&doc);
            voice(&doc, 0, 0)
        };
        assert_eq!(
            type_half_on_two(true),
            "C5 1/4, D5 1/2, E5 1/4~, E5 3/4",
            "{profile:?}"
        );
        assert_eq!(
            type_half_on_two(false),
            "C5 1/4, D5 1/4~, D5 1/4, E5 1/4~, E5 3/4",
            "{profile:?}"
        );
    }
}

#[test]
fn force_duration_has_a_key_in_every_key_map() {
    for profile in Profile::ALL {
        let (mut doc, mut input) = start(profile, Template::LeadSheet, 0);
        let key = match profile {
            Profile::Sibelius | Profile::Dorico => "o",
            Profile::FinaleSimple | Profile::FinaleLaptop => "S+o",
        };
        keys(&mut doc, &mut input, key);
        assert!(!doc.force_duration, "{profile:?}");
        keys(&mut doc, &mut input, key);
        assert!(doc.force_duration, "{profile:?}");
    }
}

#[test]
fn a_note_split_for_the_meter_is_changed_as_one() {
    let (mut doc, mut input) = start(Profile::FinaleLaptop, Template::LeadSheet, 0);
    doc.force_duration = false;
    keys(&mut doc, &mut input, "5 c 6 d");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D5 1/4~, D5 1/4");
    // A sharp, a third above and a new value go on both pieces.
    keys(&mut doc, &mut input, "=");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D#5 1/4~, D#5 1/4");
    keys(&mut doc, &mut input, "S+f");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D#5+F5 1/4~, D#5+F5 1/4");
    keys(&mut doc, &mut input, "A+5");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D#5+F5 1/4");
    assert_eq!(input.caret.as_ref().unwrap().at, f(1, 2));
    keys(&mut doc, &mut input, "6 e .");
    assert_eq!(
        voice(&doc, 0, 0),
        "C5 1/4, D#5+F5 1/4, E5 1/2~, E5 1/4",
        "a dot lengthens the whole note"
    );
    keys(&mut doc, &mut input, "back");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, D#5+F5 1/4");
    valid(&doc);
}

#[test]
fn popovers_write_the_same_in_every_key_map() {
    for profile in Profile::ALL {
        let (mut doc, mut input) = start(profile, Template::LeadSheet, 0);
        input.choose_duration(&mut doc, f(1, 4));
        for (popover, text) in [
            (Popover::Time, "3/4"),
            (Popover::Key, "Eb"),
            (Popover::Clef, "bass"),
            (Popover::Tempo, "Allegro q=132"),
        ] {
            enter(&mut doc, &mut input, popover, text);
        }
        keys(&mut doc, &mut input, "c");
        keys(&mut doc, &mut input, "d e");
        input.stop();
        let first = section(&doc).staves["s-voice"].voices[0][0].id.clone();
        input.selected = Some((doc.score().arrangement[0].section_id.clone(), first.clone()));
        enter(&mut doc, &mut input, Popover::Dynamics, "mf");
        let s = section(&doc);
        assert_eq!((s.time.beats, s.key.fifths), (3, -3), "{profile:?}");
        let tempo = s.tempo.as_ref().unwrap();
        assert_eq!(tempo.text.as_deref(), Some("Allegro"));
        assert_eq!((tempo.beat_unit, tempo.bpm), (f(1, 4), 132.0));
        assert_eq!(s.staves["s-voice"].clef_changes.len(), 1);
        assert_eq!(s.texts[0].text, "mf");
        assert_eq!(s.texts[0].event.as_ref(), Some(&first));
        valid(&doc);
    }
}

#[test]
fn a_dynamic_typed_during_dorico_input_goes_on_the_next_note() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6");
    let effect = enter(&mut doc, &mut input, Popover::Dynamics, "p<");
    assert!(matches!(effect, Effect::Status(_)));
    keys(&mut doc, &mut input, "c d");
    enter(&mut doc, &mut input, Popover::Dynamics, "f");
    keys(&mut doc, &mut input, "e f");
    let s = section(&doc);
    let v = &s.staves["s-voice"].voices[0];
    let on = |id: &str| {
        s.texts
            .iter()
            .find(|t| t.event.as_deref() == Some(id))
            .map(|t| t.text.as_str())
    };
    assert_eq!((on(&v[0].id), on(&v[2].id)), (Some("p"), Some("f")));
    let line = &s.lines[0];
    assert_eq!(line.line_type, "hairpin.cresc");
    assert_eq!((&line.from, &line.to), (&v[0].id, &v[2].id));
    // One Undo takes a note and its marking away together.
    doc.undo_many(2);
    assert_eq!(section(&doc).texts.len(), 1);
    // A mistake is reported while the popover is open.
    assert!(
        input
            .enter(&mut doc, Popover::Holds, "forever", false)
            .is_err()
    );
    valid(&doc);
}

#[test]
fn hairpins_and_ornaments_cover_the_selection() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c d e f esc C+S+a");
    enter(&mut doc, &mut input, Popover::Dynamics, "mp<f");
    enter(&mut doc, &mut input, Popover::Holds, "fermata");
    enter(&mut doc, &mut input, Popover::Ornaments, "tr");
    enter(&mut doc, &mut input, Popover::Clef, "8va");
    enter(&mut doc, &mut input, Popover::Tempo, "rit.");
    let s = section(&doc);
    let v = &s.staves["s-voice"].voices[0];
    let kinds: Vec<&str> = s.lines.iter().map(|l| l.line_type.as_str()).collect();
    assert_eq!(kinds, ["hairpin.cresc", "trill", "ottava.8va", "rit"]);
    assert!(s.lines.iter().all(|l| l.from == v[0].id && l.to == v[3].id));
    assert_eq!(v[0].articulations, [Articulation::Fermata]);
    for (popover, text) in [
        (Popover::Ornaments, "arp"),
        (Popover::Ornaments, "tr m3"),
        (Popover::Time, "2+3/8"),
        (Popover::Bars, "2q"),
        (Popover::Key, "open"),
    ] {
        let error = input.enter(&mut doc, popover, text, false).unwrap_err();
        assert!(error.contains("not supported yet"), "{text}: {error}");
    }
    valid(&doc);
}

#[test]
fn holds_reach_both_staves_of_a_piano_unless_local() {
    let (mut doc, mut input) = start(Profile::Dorico, Template::VoiceAndPiano, 1);
    keys(&mut doc, &mut input, "7 c C+left down c C+left up");
    input.stop();
    let sec = doc.score().arrangement[0].section_id.clone();
    let staves: Vec<String> = doc.score().instruments[1]
        .staves
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let first = section(&doc).staves[&staves[0]].voices[0][0].id.clone();
    input.selected = Some((sec, first));
    input
        .enter(&mut doc, Popover::Holds, "fermata", true)
        .unwrap();
    let marks = |doc: &Document, i: usize| {
        section(doc).staves[&staves[i]].voices[0][0]
            .articulations
            .len()
    };
    assert_eq!((marks(&doc, 0), marks(&doc, 1)), (1, 0));
    enter(&mut doc, &mut input, Popover::Holds, "fermata");
    assert_eq!((marks(&doc, 0), marks(&doc, 1)), (1, 1));
}

#[test]
fn bars_and_barlines() {
    let (mut doc, mut input) = dorico();
    let bars = |doc: &Document| notare_engine::bars::section_bars(section(doc)).len();
    let before = bars(&doc);
    keys(&mut doc, &mut input, "6 c d");
    enter(&mut doc, &mut input, Popover::Bars, "2");
    assert_eq!(bars(&doc), before + 2);
    enter(&mut doc, &mut input, Popover::Bars, "-2");
    assert_eq!(bars(&doc), before);
    enter(&mut doc, &mut input, Popover::Bars, "||");
    assert_eq!(section(&doc).barlines[0].at, f(1, 1));
    assert_eq!(section(&doc).barlines[0].barline_type, BarlineType::Double);
    enter(&mut doc, &mut input, Popover::Bars, "|");
    assert!(section(&doc).barlines.is_empty());
}

#[test]
fn a_pickup_is_typed_after_the_meter() {
    let (mut doc, mut input) = dorico();
    enter(&mut doc, &mut input, Popover::Time, "3/4,1");
    let s = section(&doc);
    assert_eq!((s.time.beats, s.pickup), (3, Some(f(1, 4))));
    keys(&mut doc, &mut input, "C+right");
    assert_eq!(input.caret.as_ref().unwrap().at, f(1, 4));
    assert!(
        input
            .enter(&mut doc, Popover::Time, "4/4,1", false)
            .is_err()
    );
}

#[test]
fn note_tools_add_and_transpose() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c d");
    enter(&mut doc, &mut input, Popover::NoteTools, "3,-6");
    assert_eq!(voice(&doc, 0, 0), "C5 1/4, F4+D5+F5 1/4");
    keys(&mut doc, &mut input, "esc C+S+a");
    enter(&mut doc, &mut input, Popover::NoteTools, "t-min3");
    assert_eq!(voice(&doc, 0, 0), "A4 1/4, D4+B4+D5 1/4");
    enter(&mut doc, &mut input, Popover::NoteTools, "t2");
    assert_eq!(voice(&doc, 0, 0), "B4 1/4, E4+C5+E5 1/4");
}

#[test]
fn markings_open_again_and_change_in_place() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c d e f esc C+S+a");
    enter(&mut doc, &mut input, Popover::Dynamics, "<");
    enter(&mut doc, &mut input, Popover::Techniques, "pizz.");
    enter(&mut doc, &mut input, Popover::Tempo, "Allegro q.=80");
    enter(&mut doc, &mut input, Popover::Key, "f#");
    enter(&mut doc, &mut input, Popover::RehearsalMark, "");
    enter(&mut doc, &mut input, Popover::Chords, "Am7");
    let sec = doc.score().arrangement[0].section_id.clone();
    let zero = Fraction::ZERO;
    let s = section(&doc);
    let (line, text) = (s.lines[0].id.clone(), s.texts[0].id.clone());
    let open = |doc: &Document, input: &NoteInput, m: &Marking| {
        input.reopen(doc.score(), &sec, m).unwrap()
    };
    let expected = [
        (Marking::Line(line.clone()), Popover::Dynamics, "<"),
        (Marking::Text(text.clone()), Popover::Techniques, "pizz."),
        (Marking::Tempo(zero), Popover::Tempo, "Allegro q.=80"),
        (Marking::Key(zero), Popover::Key, "A"),
        (Marking::Time(zero), Popover::Time, "4/4"),
        (Marking::RehearsalMark(zero), Popover::RehearsalMark, "A"),
        (Marking::Chord(zero), Popover::Chords, "Am7"),
    ];
    for (marking, popover, text) in &expected {
        assert_eq!(
            open(&doc, &input, marking),
            (*popover, (*text).to_owned()),
            "{marking:?}"
        );
    }
    let mut change = |m: Marking, text: &str| {
        input.rewrite(&mut doc, &sec, &m, text).unwrap();
    };
    change(Marking::Line(line), "p>pp");
    change(Marking::Text(text), "arco");
    change(Marking::Tempo(zero), "Presto");
    change(Marking::Key(zero), "Bb");
    change(Marking::Chord(zero), "");
    let s = section(&doc);
    assert_eq!(s.lines[0].line_type, "hairpin.dim");
    let mut words: Vec<&str> = s.texts.iter().map(|t| t.text.as_str()).collect();
    words.sort_unstable();
    assert_eq!(words, ["arco", "p", "pp"]);
    assert_eq!(s.tempo.as_ref().unwrap().text.as_deref(), Some("Presto"));
    assert_eq!(s.key.fifths, -2);
    assert!(s.chord_symbols.is_empty());
    valid(&doc);
}

#[test]
fn f_types_a_note_during_input_and_flips_outside_it() {
    let (mut doc, mut input) = dorico();
    keys(&mut doc, &mut input, "6 c f esc");
    let stem = |doc: &Document, input: &NoteInput| {
        let (section, event) = input.selected.clone().expect("the last note");
        doc.score().sections[&section].staves["s-voice"].voices[0]
            .iter()
            .find(|e| e.id == event)
            .expect("it is there")
            .stem
    };
    assert_eq!(stem(&doc, &input), None);
    keys(&mut doc, &mut input, "f");
    assert_ne!(stem(&doc, &input), None);
}

#[test]
fn chord_symbols_stop_twice_in_an_empty_bar() {
    let stops = |profile, meter: &str| {
        let (mut doc, mut input) = start(profile, Template::LeadSheet, 0);
        enter(&mut doc, &mut input, Popover::Time, meter);
        let loc = input.caret.clone().unwrap().loc;
        let end = bars::section_bars(section(&doc))[0].end();
        let mut stops = input.chord_stops(doc.score(), &loc);
        stops.retain(|at| *at < end);
        stops
    };
    let sibelius = |meter| stops(Profile::Sibelius, meter);
    assert_eq!(sibelius("4/4"), [f(0, 1), f(1, 2)]);
    assert_eq!(sibelius("3/4"), [f(0, 1), f(1, 4)]);
    assert_eq!(sibelius("2/4"), [f(0, 1), f(1, 4)]);
    assert_eq!(sibelius("6/8"), [f(0, 1), f(3, 8)]);
    // Dorico stops on every beat.
    assert_eq!(
        stops(Profile::Dorico, "4/4"),
        [f(0, 1), f(1, 4), f(1, 2), f(3, 4)]
    );
}

#[test]
fn deleting_a_bar_on_a_staff_without_chord_symbols_leaves_them() {
    let (mut doc, mut input) = start(Profile::Sibelius, Template::VoiceAndPiano, 0);
    enter(&mut doc, &mut input, Popover::Chords, "gm");
    input.stop();
    let shows: Vec<(String, bool)> = doc
        .score()
        .instruments
        .iter()
        .flat_map(|i| {
            i.staves
                .iter()
                .map(|s| (s.id.clone(), i.show_chord_symbols))
        })
        .collect();
    assert!(shows.iter().any(|s| s.1) && shows.iter().any(|s| !s.1));
    for (staff, shown) in shows {
        input.range = Some(Range {
            section: doc.score().arrangement[0].section_id.clone(),
            staves: vec![staff],
            from: f(0, 1),
            to: f(1, 1),
        });
        input.clear_passage(&mut doc, true).unwrap();
        assert_eq!(section(&doc).chord_symbols.is_empty(), shown);
        if shown {
            doc.undo();
        }
    }
}
