//! `docs/finale-keys.md`: the printable cheat sheet for Finale's key sets.
//!
//! The sheet is generated from the table below. The tests check the table
//! against the key handler in both directions (every key listed works, every
//! key that works is listed) and against the shortcuts in the menus, so the
//! sheet can't drift from the app. Write it again with
//! `UPDATE_CHEAT_SHEET=1 cargo test -p notare-desktop cheat_sheet`.

use notare_engine::edit::{Document, Loc};
use notare_engine::input::{Caret, Effect, KeyCode, KeyPress, NoteInput, PadKey, Profile};
use notare_engine::templates::{Template, new_score};
use notare_model::Fraction;

use KeyCode::*;

use crate::commands::{Cmd, app_wide, display, press};
use crate::keymaps::window_keys;

/// One action and its keys.
type Row = (&'static str, Vec<KeyPress>);

/// Modifiers, as in the sheet's text.
#[derive(Clone, Copy)]
enum With {
    Nothing,
    Shift,
    Ctrl,
    Alt,
    CtrlShift,
    CtrlAlt,
    ShiftAlt,
    All,
}

fn k(with: With, code: KeyCode) -> KeyPress {
    let (shift, command, alt) = match with {
        With::Nothing => (false, false, false),
        With::Shift => (true, false, false),
        With::Ctrl => (false, true, false),
        With::Alt => (false, false, true),
        With::CtrlShift => (true, true, false),
        With::CtrlAlt => (false, true, true),
        With::ShiftAlt => (true, false, true),
        With::All => (true, true, true),
    };
    press(code, shift, command, alt)
}

fn pad(d: u8) -> KeyCode {
    Pad(PadKey::Digit(d))
}

/// The same modifiers on a run of keys.
fn run(with: With, codes: impl Iterator<Item = KeyCode>) -> Vec<KeyPress> {
    codes.map(|c| k(with, c)).collect()
}

/// Note entry, by group, for one key set.
fn note_keys(laptop: bool) -> Vec<(&'static str, Vec<Row>)> {
    use With::*;
    // The keys that differ between the sets.
    let one = |full: &[KeyPress], lap: &[KeyPress]| if laptop { lap } else { full }.to_vec();
    let durations = if laptop {
        run(Nothing, (0..=8).map(Digit))
    } else {
        run(Nothing, (1..=8).map(pad))
    };
    let above = if laptop {
        run(Nothing, (2..=8).map(F))
    } else {
        run(Nothing, (1..=8).map(Digit))
    };
    let below = if laptop {
        run(Shift, (2..=9).map(F))
    } else {
        run(Shift, (2..=9).map(Digit))
    };
    let durations = vec![
        (
            if laptop {
                "Choose a duration: 0 a 128th, 1 a 64th, 5 a quarter, 7 a whole, 8 a double whole"
            } else {
                "Choose a duration: 1 a 64th, 5 a quarter, 7 a whole, 8 a double whole"
            },
            durations,
        ),
        (
            "Choose a duration, with or without a keypad (0 a 128th)",
            run(All, (0..=8).map(Digit)),
        ),
        (
            "Change the last note's duration",
            run(Alt, (0..=8).map(Digit)),
        ),
        (
            "Dot, or undot, the last note",
            one(
                &[k(Nothing, Symbol('.')), k(Nothing, Pad(PadKey::Dot))],
                &[k(Nothing, Symbol('.'))],
            ),
        ),
        (
            "Start a triplet on the last note",
            one(
                &[k(Nothing, Digit(9)), k(Nothing, pad(9))],
                &[k(Nothing, Digit(9))],
            ),
        ),
        (
            "Start a tuplet of any ratio on the last note",
            one(&[k(Alt, Digit(9)), k(Alt, pad(9))], &[k(Alt, Digit(9))]),
        ),
    ];
    vec![
        ("Durations", durations),
        (
            "Notes and rests",
            vec![
                (
                    "Add a note, at the octave nearest the last one",
                    run(Nothing, ('a'..='g').map(Letter)),
                ),
                (
                    "Add a note at the caret's height",
                    one(
                        &[k(Nothing, Enter), k(Nothing, Pad(PadKey::Enter))],
                        &[k(Nothing, Enter)],
                    ),
                ),
                (
                    "Move the caret up or down",
                    vec![k(Nothing, Up), k(Nothing, Down)],
                ),
                (
                    "Move the caret an octave",
                    vec![k(Shift, Up), k(Shift, Down)],
                ),
                (
                    "Rest",
                    one(
                        &[
                            k(Nothing, pad(0)),
                            k(Nothing, Digit(0)),
                            k(Nothing, Tab),
                            k(Shift, Enter),
                            k(Alt, Enter),
                        ],
                        &[k(Nothing, Tab), k(Shift, Enter), k(Alt, Enter)],
                    ),
                ),
                (
                    "Turn a note into a rest, or back",
                    vec![k(Nothing, Letter('r'))],
                ),
                ("Make the last note a grace note", vec![k(Alt, Letter('g'))]),
                (
                    "Grace note before the next note",
                    vec![k(Ctrl, Letter('g'))],
                ),
                (
                    "Appoggiatura before the next note",
                    vec![k(CtrlAlt, Letter('g')), k(All, Letter('g'))],
                ),
                (
                    "Delete",
                    vec![
                        k(Nothing, Delete),
                        k(Nothing, Backspace),
                        k(Shift, Backspace),
                    ],
                ),
            ],
        ),
        (
            "Chords",
            vec![
                (
                    "Add a letter to the chord",
                    run(Shift, ('a'..='g').map(Letter)),
                ),
                ("Add the caret's height to the chord", vec![k(Ctrl, Enter)]),
                (
                    if laptop {
                        "Add an interval above, second to octave"
                    } else {
                        "Add an interval above, unison to octave"
                    },
                    above,
                ),
                (
                    "Add a ninth above",
                    one(&[k(CtrlShift, Digit(9))], &[k(CtrlShift, F(9))]),
                ),
                ("Add an interval below, second to ninth", below),
            ],
        ),
        (
            "Pitch",
            vec![
                (
                    "Sharp",
                    one(&[k(Nothing, Symbol('='))], &[k(Alt, Symbol('='))]),
                ),
                (
                    "Flat",
                    one(&[k(Nothing, Symbol('-'))], &[k(Alt, Symbol('-'))]),
                ),
                ("Natural", vec![k(Nothing, Letter('n'))]),
                ("Double sharp", vec![k(Shift, Symbol('='))]),
                ("Double flat", vec![k(Shift, Symbol('-'))]),
                (
                    "Up a half step",
                    one(&[k(Nothing, Pad(PadKey::Plus))], &[k(Nothing, Symbol('='))]),
                ),
                (
                    "Down a half step",
                    one(
                        &[k(Nothing, Pad(PadKey::Minus))],
                        &[k(Nothing, Symbol('-'))],
                    ),
                ),
                (
                    "Move the last note up or down a step",
                    vec![k(Alt, Up), k(Alt, Down)],
                ),
                (
                    "Move the last note an octave",
                    vec![k(ShiftAlt, Up), k(ShiftAlt, Down)],
                ),
                (
                    "Respell enharmonically",
                    vec![k(Nothing, Symbol('\\')), k(Alt, Letter('e'))],
                ),
            ],
        ),
        (
            "Ties, stems and beams",
            vec![
                (
                    "Tie to the next note",
                    one(
                        &[k(Nothing, Letter('t')), k(Nothing, Pad(PadKey::Slash))],
                        &[k(Nothing, Letter('t'))],
                    ),
                ),
                (
                    "Tie to the note before",
                    one(
                        &[k(Shift, Letter('t')), k(Ctrl, Pad(PadKey::Slash))],
                        &[k(Shift, Letter('t'))],
                    ),
                ),
                ("Flip the stem", vec![k(Nothing, Letter('l'))]),
                ("Automatic stem", vec![k(Shift, Letter('l'))]),
                (
                    "Break or join the beam from the note before",
                    vec![k(Nothing, Symbol('/'))],
                ),
                ("Automatic beam", vec![k(Shift, Symbol('/'))]),
            ],
        ),
        (
            "Markings",
            vec![
                (
                    "Articulation: then S staccato, A accent, T tenuto",
                    one(
                        &[k(Alt, Letter('a')), k(Nothing, Pad(PadKey::Star))],
                        &[k(Nothing, Symbol('`')), k(Alt, Letter('a'))],
                    ),
                ),
                (
                    "The same, and keep it for the notes that follow",
                    one(
                        &[k(All, Letter('a')), k(Ctrl, Pad(PadKey::Star))],
                        &[k(ShiftAlt, Symbol('`')), k(All, Letter('a'))],
                    ),
                ),
                ("Clef", vec![k(Alt, Letter('c'))]),
                ("Key signature", vec![k(Alt, Letter('k'))]),
                ("Time signature", vec![k(Alt, Letter('t'))]),
            ],
        ),
        (
            "Moving and selecting",
            vec![
                (
                    "Note before or after",
                    vec![k(Nothing, Left), k(Nothing, Right)],
                ),
                ("Bar before or after", vec![k(Ctrl, Left), k(Ctrl, Right)]),
                (
                    "Next note of the chord, then the staff above or below",
                    vec![k(Ctrl, Up), k(Ctrl, Down)],
                ),
                ("Layer (voice) 1 to 4", run(ShiftAlt, (1..=4).map(Digit))),
                (
                    "Extend the selection, when the caret is off",
                    vec![
                        k(Shift, Left),
                        k(Shift, Right),
                        k(Shift, Up),
                        k(Shift, Down),
                    ],
                ),
                (
                    "Extend the selection by bars, when the caret is off",
                    vec![k(CtrlShift, Left), k(CtrlShift, Right)],
                ),
                (
                    "Stop note input, then clear the selection",
                    vec![k(Nothing, Escape)],
                ),
            ],
        ),
        (
            "Text (Notare's own keys)",
            vec![
                ("Lyrics", vec![k(Ctrl, Letter('l'))]),
                ("Chord Symbol", vec![k(Ctrl, Letter('k'))]),
                ("Expression", vec![k(Ctrl, Letter('e'))]),
                ("Technique", vec![k(Ctrl, Letter('t'))]),
                ("Rehearsal Mark", vec![k(Ctrl, Letter('r'))]),
            ],
        ),
    ]
}

/// Keys as the sheet writes them, the same on every system: a run of more
/// than five as its first and last.
fn written(keys: &[KeyPress]) -> String {
    let code = |k: &KeyPress| match display(*k).as_str() {
        s if s.ends_with('`') => format!("`` {s} ``"),
        s => format!("`{s}`"),
    };
    match keys {
        [first, .., last] if keys.len() > 5 => format!("{} to {}", code(first), code(last)),
        _ => keys.iter().map(code).collect::<Vec<_>>().join(", "),
    }
}

fn sheet() -> String {
    let mut out = String::from(
        "# Finale keys\n\n\
         A cheat sheet for Notare's two Finale key maps, chosen in **Note Input ›\n\
         Keyboard** or Preferences: **Finale** is Finale's Full keyboard set and\n\
         **Finale Laptop** its Laptop Set. On macOS, Ctrl is Cmd and Alt is Option.\n\
         \"The last note\" is the one just typed, or the selected one.\n\n\
         This page is generated; see `apps/desktop/src/cheat_sheet.rs`.\n",
    );
    let full = note_keys(false);
    let laptop = note_keys(true);
    for ((group, full), (_, laptop)) in full.iter().zip(&laptop) {
        out += &format!("\n## {group}\n\n| | Finale | Finale Laptop |\n| --- | --- | --- |\n");
        for ((what, a), (other, b)) in full.iter().zip(laptop) {
            // Where the sets differ in what a run covers, the longer text
            // says so for both.
            let what = if what.len() >= other.len() {
                what
            } else {
                other
            };
            out += &format!("| {what} | {} | {} |\n", written(a), written(b));
        }
    }
    out += "\n## Window\n\n| | Both |\n| --- | --- |\n";
    let mut seen = Vec::new();
    for (key, cmd) in window_keys(Profile::FinaleSimple)
        .into_iter()
        .chain(app_wide())
    {
        if !seen.contains(&cmd) {
            seen.push(cmd);
            let name = cmd.name();
            out += &format!("| {} | {} |\n", name.trim_end_matches('…'), written(&[key]));
        }
    }
    out += "\n## Different from Finale\n\n\
        - **Backspace** deletes, as Delete does. In Finale it clears the caret and\n  \
          Shift+Backspace deletes; both delete here.\n\
        - **Ctrl+E** opens Expression text. In Finale it switches between Page and\n  \
          Scroll view, which the View tab does here.\n\
        - **Ctrl+L, Ctrl+K, Ctrl+T and Ctrl+R** open lyrics, Chord Symbols, Technique\n  \
          text and Rehearsal Marks, which Finale enters with its tools.\n\
        - **Esc** stops note input, then clears the selection. There are no tools to\n  \
          return to.\n\
        - **4 and 5** outside note input don't respace the music: Notare always\n  \
          spaces it.\n\
        - **F6** adds a sixth in the Laptop Set, as in Finale.\n\n\
        These Finale keys do nothing yet. They are in the [backlog](backlog.md),\n\
        marked Finale: **H** (hide or show), **Ctrl+F** and **Ctrl+Shift+F** (flip a\n\
        tie, and back), **Alt+/** (flatten a beam), **6 to 9** outside note input\n\
        (programmable transpositions), **Ctrl+Alt+V** (paste several times) and\n\
        **Ctrl+Shift+V** (paste through a filter).\n";
    out
}

/// What a key does with two notes typed, with the caret on or off.
fn pressed(profile: Profile, key: KeyPress, active: bool) -> Effect {
    let mut doc = Document::new(new_score(Template::LeadSheet, "T"));
    let mut input = NoteInput::default();
    input.profile = profile;
    let section = doc.score().arrangement[0].section_id.clone();
    input.start(Caret {
        loc: Loc {
            section,
            staff: "s-voice".into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    for letter in ['c', 'd'] {
        input.key(&mut doc, press(Letter(letter), false, false, false));
    }
    if !active {
        input.active = false;
    }
    input.key(&mut doc, key)
}

fn works(profile: Profile, key: KeyPress) -> bool {
    [true, false]
        .into_iter()
        .any(|active| pressed(profile, key, active) != Effect::Unhandled)
}

#[test]
fn the_sheet_lists_exactly_the_keys_that_work() {
    let codes: Vec<KeyCode> = ('a'..='z')
        .map(Letter)
        .chain((0..=9).map(Digit))
        .chain((0..=9).map(pad))
        .chain((1..=12).map(F))
        .chain("=-/\\.`,;'[]".chars().map(Symbol))
        .chain(
            [
                PadKey::Dot,
                PadKey::Enter,
                PadKey::Plus,
                PadKey::Minus,
                PadKey::Slash,
                PadKey::Star,
                PadKey::Equal,
            ]
            .map(Pad),
        )
        .chain([
            Up, Down, Left, Right, PageUp, PageDown, Home, End, Enter, Escape, Delete, Backspace,
            Tab,
        ])
        .collect();
    let mut wrong = Vec::new();
    for (profile, laptop) in [
        (Profile::FinaleSimple, false),
        (Profile::FinaleLaptop, true),
    ] {
        let listed: Vec<KeyPress> = note_keys(laptop)
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .flat_map(|(_, keys)| keys)
            .collect();
        for key in &listed {
            if !works(profile, *key) {
                wrong.push(format!("{profile:?}: {} does nothing", display(*key)));
            }
            // Shift+Up and Down differ with the caret on and off.
            let twice = matches!(key.code, Up | Down);
            if !twice && listed.iter().filter(|k| *k == key).count() > 1 {
                wrong.push(format!("{profile:?}: {} is listed twice", display(*key)));
            }
        }
        // Esc, Delete and Backspace work whatever else is held.
        let any = [Escape, Delete, Backspace];
        for code in codes.iter().filter(|c| !any.contains(c)) {
            for bits in 0..8 {
                let key = press(*code, bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                if works(profile, key) && !listed.contains(&key) {
                    wrong.push(format!("{profile:?}: {} is not listed", display(key)));
                }
            }
        }
        // Menus and tooltips show only keys on the sheet.
        let shown = |s: &str| {
            listed
                .iter()
                .copied()
                .chain(window_keys(profile).into_iter().map(|(k, _)| k))
                .chain(app_wide().into_iter().map(|(k, _)| k))
                .any(|k| display(k) == s)
        };
        for cmd in Cmd::all() {
            if let Some(s) = cmd.shortcut(profile)
                && !shown(s.split(", then ").next().unwrap_or(&s))
            {
                wrong.push(format!("{profile:?}: {cmd:?} shows {s}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The keys left unbound until file format v2 (see `docs/backlog.md`).
#[test]
fn keys_waiting_for_the_backlog_do_nothing() {
    for profile in [Profile::FinaleSimple, Profile::FinaleLaptop] {
        for key in [
            k(With::Nothing, Letter('h')),
            k(With::Ctrl, Letter('f')),
            k(With::CtrlShift, Letter('f')),
            k(With::Alt, Symbol('/')),
            k(With::CtrlAlt, Letter('v')),
            k(With::CtrlShift, Letter('v')),
        ] {
            assert!(!works(profile, key), "{} in {profile:?}", display(key));
            assert!(window_keys(profile).iter().all(|(k, _)| *k != key));
        }
    }
}

// macOS writes modifiers with its own symbols; the sheet uses Ctrl and Alt.
#[test]
#[cfg_attr(target_os = "macos", ignore)]
fn cheat_sheet_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/finale-keys.md");
    if std::env::var_os("UPDATE_CHEAT_SHEET").is_some() {
        std::fs::write(path, sheet()).unwrap();
    }
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(
        saved.replace("\r\n", "\n"),
        sheet(),
        "run UPDATE_CHEAT_SHEET=1 cargo test -p notare-desktop cheat_sheet"
    );
}
