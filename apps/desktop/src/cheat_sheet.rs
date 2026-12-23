//! `docs/finale-keys.md` and `docs/dorico-keys.md`: the printable cheat sheets.
//!
//! The sheets are generated from the tables below. The tests check the table
//! against the key handler in both directions (every key listed works, every
//! key that works is listed) and against the shortcuts in the menus, so a
//! sheet can't drift from the app. Write them again with
//! `UPDATE_CHEAT_SHEET=1 cargo test -p notare-desktop cheat_sheet`.

use notare_engine::edit::{Command, Document, Loc, TabView};
use notare_engine::input::{Caret, Effect, KeyCode, KeyPress, NoteInput, PadKey, Profile};
use notare_engine::templates::{self, Template, new_score};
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
#[expect(clippy::too_many_lines, reason = "one list")]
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
                ("Flip the tie", vec![k(Ctrl, Letter('f'))]),
                ("Automatic tie direction", vec![k(CtrlShift, Letter('f'))]),
                ("Flip the stem", vec![k(Nothing, Letter('l'))]),
                (
                    "Force Duration on or off (Notare's own key)",
                    vec![k(Shift, Letter('o'))],
                ),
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
                (
                    "Dynamics and Expression",
                    vec![
                        k(Ctrl, Letter('e')),
                        k(Nothing, Letter('x')),
                        k(Alt, Letter('x')),
                    ],
                ),
                ("Technique", vec![k(Ctrl, Letter('t'))]),
                ("Rehearsal Mark", vec![k(Ctrl, Letter('r'))]),
            ],
        ),
    ]
}

/// Dorico's keys, by group.
#[expect(clippy::too_many_lines, reason = "one list")]
fn dorico_keys() -> Vec<(&'static str, Vec<Row>)> {
    use With::*;
    let letter = |with, c| vec![k(with, Letter(c))];
    let symbol = |c| vec![k(Nothing, Symbol(c))];
    let pair = |with, a, b| vec![k(with, a), k(with, b)];
    vec![
        (
            "Note input",
            vec![
                (
                    "Start at the selection, or stop",
                    vec![k(Shift, Letter('n')), k(Nothing, Enter)],
                ),
                (
                    "Stop note input, then clear the selection",
                    vec![k(Nothing, Escape)],
                ),
                (
                    "Move the caret on by the chosen duration",
                    vec![k(Nothing, Space)],
                ),
                (
                    "Move the caret by the grid, or to the next note",
                    pair(Nothing, Left, Right),
                ),
                ("Move the caret by a bar", pair(Ctrl, Left, Right)),
                (
                    "Move the caret to the staff above or below",
                    pair(Nothing, Up, Down),
                ),
                (
                    "Move the caret to the top or bottom staff",
                    pair(Ctrl, Up, Down),
                ),
                ("Grid finer or coarser", pair(Alt, Symbol('['), Symbol(']'))),
            ],
        ),
        (
            "Notes and rests",
            vec![
                (
                    "Choose a duration: 1 a 128th, 4 a 16th, 5 an eighth, 6 a quarter, \
                     7 a half, 8 a whole, 9 a double whole",
                    run(Nothing, (1..=9).map(Digit)),
                ),
                (
                    "Dotted notes on or off (or the duration twice quickly)",
                    symbol('.'),
                ),
                ("One to four dots, then none", vec![k(Alt, Symbol('.'))]),
                (
                    "Add a note, at the octave nearest the last one",
                    run(Nothing, ('a'..='g').map(Letter)),
                ),
                (
                    "Add a note above the last one",
                    run(ShiftAlt, ('a'..='g').map(Letter)),
                ),
                (
                    "Add a note below the last one (on macOS, Control and the letter)",
                    run(CtrlAlt, ('a'..='g').map(Letter)),
                ),
                (
                    "Flat, sharp or natural for the next note",
                    vec![
                        k(Nothing, Symbol('-')),
                        k(Nothing, Symbol('=')),
                        k(Nothing, Digit(0)),
                    ],
                ),
                ("Rests on or off: letters then type rests", symbol(',')),
                ("A rest, while rests are on", letter(Nothing, 'y')),
                ("Tie", letter(Nothing, 't')),
                ("Delete", vec![k(Nothing, Delete), k(Nothing, Backspace)]),
            ],
        ),
        (
            "Ways of typing",
            vec![
                (
                    "Chord mode: letters stack above the last note",
                    letter(Nothing, 'q'),
                ),
                ("Insert mode", letter(Nothing, 'i')),
                (
                    "What Insert mode moves: the voice, the staff or all staves",
                    letter(Alt, 'i'),
                ),
                ("Where Insert mode stops moving", letter(ShiftAlt, 'i')),
                ("Pitch before duration", letter(Nothing, 'k')),
                (
                    "Lock duration: new pitches over the rhythm there",
                    letter(Nothing, 'l'),
                ),
                (
                    "Force Duration: notes exactly as typed",
                    letter(Nothing, 'o'),
                ),
                ("Tuplet, such as 3:2", symbol(';')),
                (
                    "End the tuplet",
                    vec![k(Nothing, Symbol(':')), k(Shift, Symbol(';'))],
                ),
                ("Grace notes on or off", symbol('/')),
                (
                    "Grace notes with or without a slash",
                    vec![k(Alt, Symbol('/'))],
                ),
                ("Next voice", letter(Nothing, 'v')),
                ("New voice", letter(Shift, 'v')),
                ("New voice for slashes", letter(ShiftAlt, 'v')),
                (
                    "Start a slur, and end it on the selected note",
                    vec![k(Nothing, Letter('s')), k(Shift, Letter('s'))],
                ),
            ],
        ),
        (
            "Articulations, before the note or on the selection",
            vec![
                ("Accent", symbol('[')),
                ("Staccato", symbol(']')),
                ("Marcato", symbol('\'')),
                (
                    "Tenuto",
                    vec![
                        k(Nothing, Symbol('#')),
                        k(Shift, Digit(3)),
                        k(Nothing, Symbol('\\')),
                    ],
                ),
                (
                    "Staccatissimo",
                    vec![k(Nothing, Symbol('}')), k(Shift, Symbol(']'))],
                ),
                (
                    "Stressed",
                    vec![k(Nothing, Symbol('{')), k(Shift, Symbol('['))],
                ),
                (
                    "Unstressed (on macOS, `\"`)",
                    vec![
                        k(Nothing, Symbol('@')),
                        k(Shift, Digit(2)),
                        k(Nothing, Symbol('"')),
                        k(Shift, Symbol('\'')),
                    ],
                ),
                (
                    "Tenuto and staccato",
                    vec![
                        k(Nothing, Symbol('~')),
                        k(Shift, Symbol('`')),
                        k(Nothing, Symbol('|')),
                        k(Shift, Symbol('\\')),
                    ],
                ),
            ],
        ),
        (
            "Popovers",
            vec![
                (
                    "Dynamics and hairpins: `p`, `mp<f`, `cresc`",
                    letter(Shift, 'd'),
                ),
                (
                    "Key signature: `Eb`, `f#` for F♯ minor, `open`",
                    letter(Shift, 'k'),
                ),
                (
                    "Time signature and pick-up: `3/4`, `2+3/8`, `C`, `4/4,1`",
                    letter(Shift, 'm'),
                ),
                ("Tempo: `Allegro`, `q=120`, `rit.`", letter(Shift, 't')),
                ("Clef or octave line: `bass`, `8va`", letter(Shift, 'c')),
                (
                    "Bars and barlines: `2` adds two bars, `-1` deletes one, `2q` adds an irregular bar",
                    letter(Shift, 'b'),
                ),
                (
                    "Ornaments: `tr`, `gliss`, `arp`, `fall`",
                    letter(Shift, 'o'),
                ),
                ("Playing techniques: `pizz.`, `arco`", letter(Shift, 'p')),
                (
                    "Holds and pauses: `fermata`, `breath`, `caesura`",
                    letter(Shift, 'h'),
                ),
                ("Staff text", letter(Shift, 'x')),
                ("System text", letter(ShiftAlt, 'x')),
                (
                    "Lyrics: Space, `-` in a word, `_` for two words on a note",
                    letter(Shift, 'l'),
                ),
                (
                    "Chord Symbols: Space and Tab move on, with Shift back",
                    letter(Shift, 'q'),
                ),
                ("Rehearsal Mark", letter(Shift, 'a')),
                (
                    "Add intervals or transpose: `3`, `-6`, `t3`",
                    letter(Shift, 'i'),
                ),
                (
                    "Fingering, one for each note of a chord: `1,3,5`",
                    letter(Shift, 'f'),
                ),
                (
                    "Tremolos: `///`, `///2` between two notes, `z` a buzz roll",
                    letter(Shift, 'r'),
                ),
                (
                    "Cue notes over the selected rests, by instrument: `Clarinet`",
                    letter(Shift, 'u'),
                ),
            ],
        ),
        (
            "Changing the selection, or the note just typed",
            vec![
                ("Up or down a step", pair(Alt, Up, Down)),
                ("Up or down a half step", pair(ShiftAlt, Up, Down)),
                ("Up or down an octave", pair(CtrlAlt, Up, Down)),
                (
                    "Respell with the letter above or below",
                    pair(Alt, Symbol('='), Symbol('-')),
                ),
                (
                    "Earlier or later by the grid",
                    vec![
                        k(Alt, Left),
                        k(Alt, Right),
                        k(CtrlAlt, Left),
                        k(CtrlAlt, Right),
                    ],
                ),
                ("Shorter or longer by the grid", pair(ShiftAlt, Left, Right)),
                ("Half or twice as long", pair(All, Left, Right)),
                ("Split by the grid, or at the caret", letter(Alt, 'u')),
                (
                    "Move to the staff above or below",
                    vec![k(Alt, Letter('n')), k(Alt, Letter('m'))],
                ),
                ("Repeat after itself", letter(Nothing, 'r')),
                (
                    "Flip stems and lines, outside note input",
                    letter(Nothing, 'f'),
                ),
            ],
        ),
        (
            "Selecting, outside note input",
            vec![
                (
                    "Next or previous item",
                    vec![k(Nothing, Tab), k(Shift, Tab)],
                ),
                ("Extend by item", pair(Shift, Left, Right)),
                ("Extend by bar", pair(CtrlShift, Left, Right)),
                ("Extend by staff", pair(Shift, Up, Down)),
                (
                    "More of the same: the bar, the staff, every staff",
                    letter(CtrlShift, 'a'),
                ),
                ("Clear the selection", letter(Ctrl, 'd')),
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

/// The keys that are different on a tab staff, in both of Finale's sets.
fn finale_tab_keys() -> Vec<Row> {
    use With::*;
    vec![
        ("Choose a string", run(Nothing, (1..=8).map(Digit))),
        (
            "Go to the string above or below",
            run(Nothing, [Up, Down].into_iter()),
        ),
        (
            "Enter a fret on the string and move on",
            run(Nothing, (0..=9).map(pad)),
        ),
        ("Enter frets 10 to 19", run(Ctrl, (0..=9).map(pad))),
        (
            "Enter a fret without a keypad",
            run(CtrlShift, (0..=9).map(Digit)),
        ),
        (
            "Enter fret 0",
            vec![k(Nothing, Enter), k(Nothing, Pad(PadKey::Enter))],
        ),
        (
            "Choose a string, and add the next fret to the last note",
            run(Alt, (1..=8).map(Digit)),
        ),
        (
            "Choose a duration: 0 a 128th, 5 a quarter, 7 a whole",
            run(CtrlAlt, (0..=8).map(pad)),
        ),
        (
            "Change the last note's duration",
            run(CtrlAlt, (0..=8).map(Digit)),
        ),
        (
            "Play the last note on the string above or below",
            run(Alt, [Up, Down].into_iter()),
        ),
    ]
}

/// The keys that are different on a tab staff in Dorico's key map.
fn dorico_tab_keys() -> Vec<Row> {
    use With::*;
    vec![
        (
            "Enter a fret on the string; two digits typed quickly are one fret",
            run(Nothing, (0..=9).map(Digit)),
        ),
        ("The same, with a keypad", run(Nothing, (0..=9).map(pad))),
        (
            "Enter a note by name, at its lowest fret on the string",
            run(Nothing, ('a'..='g').map(Letter)),
        ),
        (
            "Go to the string above or below, then to the next staff",
            run(Nothing, [Up, Down].into_iter()),
        ),
        ("A longer duration", vec![k(Nothing, Symbol('='))]),
        ("A shorter duration", vec![k(Nothing, Symbol('-'))]),
    ]
}

/// What the keys do on a percussion staff, in one of Finale's sets.
fn finale_drum_keys(laptop: bool) -> Vec<Row> {
    use With::*;
    let pad_enter = (!laptop).then_some(k(Nothing, Pad(PadKey::Enter)));
    let enter = std::iter::once(k(Nothing, Enter)).chain(pad_enter);
    vec![
        (
            "Choose the next drum up or down; two on one line are two steps",
            run(Nothing, [Up, Down].into_iter()),
        ),
        ("Enter the chosen drum", enter.collect()),
        ("Add the chosen drum to the last note", vec![k(Ctrl, Enter)]),
        (
            "Enter the drum on that line, read in the treble clef",
            run(Nothing, ('a'..='g').map(Letter)),
        ),
        (
            "Add the drum on that line to the last note",
            run(Shift, ('a'..='g').map(Letter)),
        ),
        (
            "Change the last note to the next drum up or down",
            vec![k(Alt, Up), k(Alt, Down)],
        ),
    ]
}

/// What the keys do on a percussion staff in Dorico's key map.
fn dorico_drum_keys() -> Vec<Row> {
    use With::*;
    vec![
        (
            "Choose the next drum up or down, then go to the next staff",
            run(Nothing, [Up, Down].into_iter()),
        ),
        ("Enter the chosen drum", vec![k(Nothing, Letter('y'))]),
        (
            "Enter the drum on that line, read in the treble clef",
            run(Nothing, ('a'..='g').map(Letter)),
        ),
        (
            "Chord mode: drums go on the same beat until it is off",
            vec![k(Nothing, Letter('q'))],
        ),
        (
            "Change the last note to the next drum up or down",
            vec![k(Alt, Up), k(Alt, Down)],
        ),
    ]
}

/// The words above the percussion keys.
const ON_DRUMS: &str = "\n## On a percussion staff\n\nThese keys work with the drums of the \
    drum map there. The others work as\nabove, but a drum has no pitch and no accidentals. Kick and \
    hi-hat pedal go\ninto voice 2 by themselves.\n\n";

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
    out += "\n## On a tab staff\n\nThese keys are different there. The others work as above. In the Laptop Set,\n\
        two digits typed quickly are one fret: Ctrl+Shift with 1 and 2 for 12.\n\n\
        | | Both |\n| --- | --- |\n";
    for (what, keys) in finale_tab_keys() {
        out += &format!("| {what} | {} |\n", written(&keys));
    }
    out += ON_DRUMS;
    out += "| | Finale | Finale Laptop |\n| --- | --- | --- |\n";
    for ((what, full), (_, laptop)) in finale_drum_keys(false).iter().zip(finale_drum_keys(true)) {
        out += &format!("| {what} | {} | {} |\n", written(full), written(&laptop));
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
        Change Instrument has no key of its own, as in Finale: it is in the Home tab,\n\
        the Notations menu and the Command palette.\n\n\
        These Finale keys do nothing yet. They are in the [backlog](backlog.md),\n\
        marked Finale: **6 to 9** outside note input (programmable\n\
        transpositions), **Ctrl+Alt+V** (paste several times) and **Ctrl+Shift+V**\n\
        (paste through a filter). **H** (hide or\n\
        show) and **Alt+/** (flatten a beam) do nothing: Notare has neither.\n";
    out
}

fn dorico_sheet() -> String {
    let mut out = String::from(
        "# Dorico keys\n\n\
         A cheat sheet for Notare's Dorico key map, chosen in **Note Input ›\n\
         Keyboard** or Preferences. On macOS, Ctrl is Cmd and Alt is Option, except\n\
         where a row says otherwise.\n\n\
         This page is generated; see `apps/desktop/src/cheat_sheet.rs`.\n",
    );
    for (group, rows) in dorico_keys() {
        out += &format!("\n## {group}\n\n| | Keys |\n| --- | --- |\n");
        for (what, keys) in rows {
            out += &format!("| {what} | {} |\n", written(&keys));
        }
    }
    out += "\n## On a tab staff\n\nThese keys are different there, during note input. The others work as\nabove: Space moves on.\n\n\
        | | Keys |\n| --- | --- |\n";
    for (what, keys) in dorico_tab_keys() {
        out += &format!("| {what} | {} |\n", written(&keys));
    }
    out += ON_DRUMS;
    out += "| | Keys |\n| --- | --- |\n";
    for (what, keys) in dorico_drum_keys() {
        out += &format!("| {what} | {} |\n", written(&keys));
    }
    out += "\n## Window\n\n| | Keys |\n| --- | --- |\n";
    let keys: Vec<_> = window_keys(Profile::Dorico)
        .into_iter()
        .chain(app_wide())
        .collect();
    let mut seen = Vec::new();
    for (_, cmd) in &keys {
        if !seen.contains(cmd) {
            seen.push(*cmd);
            let all: Vec<KeyPress> = keys
                .iter()
                .filter(|(_, c)| c == cmd)
                .map(|(k, _)| *k)
                .collect();
            let name = cmd.name();
            out += &format!("| {} | {} |\n", name.trim_end_matches('…'), written(&all));
        }
    }
    out += "\n## In a popover\n\n\
        Return writes the entry and Esc closes the field. Dynamics and techniques\n\
        go once on each selected instrument, and holds on every staff of it;\n\
        Alt+Return writes to the selected staves only. Up and Down choose from the\n\
        list. During note input a marking goes on the note about to be typed.\n\n\
        To change a marking that is there, click it and press Return, or\n\
        double-click it. Delete removes it.\n\n\
        ## Different from Dorico\n\n\
        - **Ctrl+1 to Ctrl+5** do nothing: Notare has no Setup, Write, Engrave, Play\n  \
          and Print modes.\n\
        - **Shift+Up and Shift+Down** do nothing during note input: the caret stays\n  \
          on one staff.\n\
        - **Space and P** don't play yet; playback comes later.\n\n\
        Change Instrument has no key of its own, as in Dorico: it is in the Home tab,\n\
        the Notations menu and the Command palette.\n\n\
        Dorico notations Notare does not have yet are in the [backlog](backlog.md).\n";
    out
}

/// What a key does with two notes typed, with the caret on or off.
fn pressed(profile: Profile, key: KeyPress, active: bool) -> Effect {
    let mut doc = Document::new(new_score(Template::LeadSheet, "T"));
    let mut input = NoteInput::default();
    input.prefs.profile = profile;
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
    // Y types a rest only while rests are on.
    input.dorico.rest_mode = active && key.code == Letter('y');
    input.key(&mut doc, key)
}

fn works(profile: Profile, key: KeyPress) -> bool {
    [true, false]
        .into_iter()
        .any(|active| pressed(profile, key, active) != Effect::Unhandled)
}

/// What a key does with two notes typed on a guitar, with the caret on its
/// tab staff or on the notation.
fn pressed_on_a_guitar(profile: Profile, key: KeyPress, tab: bool) -> Option<String> {
    let mut doc = Document::new(new_score(Template::Blank, "T"));
    let instrument = templates::instrument("Acoustic Guitar").unwrap();
    doc.apply(Command::AddInstrument { instrument }).unwrap();
    doc.apply(Command::SetTabView {
        instrument: "i-acoustic-guitar".into(),
        view: TabView::Both,
    })
    .unwrap();
    let mut input = NoteInput::default();
    input.prefs.profile = profile;
    input.start(Caret {
        loc: Loc {
            section: doc.score().arrangement[0].section_id.clone(),
            staff: "s-acoustic-guitar".into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    for letter in ['c', 'd'] {
        input.key(&mut doc, press(Letter(letter), false, false, false));
    }
    if tab {
        input.enter_staff(doc.score(), "s-acoustic-guitar-tab", Some(2));
    }
    let effect = input.key(&mut doc, key);
    // Which string is chosen counts too, but notation has none.
    let string = input.tab(doc.score()).map_or(2, |t| t.string);
    let staff = input.shown_staff(doc.score()) != Some("s-acoustic-guitar-tab".into());
    let music = notare_model::save_string(doc.score());
    let after = format!("{:?} {:?} {string} {music}", input.cursor, input.next);
    (effect != Effect::Unhandled).then(|| format!("{after} {}", staff == tab))
}

/// What a key does with two notes typed on a percussion staff.
fn pressed_on_drums(profile: Profile, key: KeyPress) -> bool {
    let mut doc = Document::new(new_score(Template::Blank, "T"));
    let instrument = templates::instrument("Drum Kit").unwrap();
    doc.apply(Command::AddInstrument { instrument }).unwrap();
    let mut input = NoteInput::default();
    input.prefs.profile = profile;
    input.start(Caret {
        loc: Loc {
            section: doc.score().arrangement[0].section_id.clone(),
            staff: "s-drum-kit".into(),
            voice: 0,
        },
        at: Fraction::ZERO,
        pitch: None,
    });
    for letter in ['c', 'a'] {
        input.key(&mut doc, press(Letter(letter), false, false, false));
    }
    let effect = input.key(&mut doc, key);
    !matches!(effect, Effect::Unhandled | Effect::Status(_))
}

/// The percussion sections list only keys that work there.
#[test]
fn the_sheets_list_the_keys_for_drums() {
    for (profile, rows) in [
        (Profile::FinaleSimple, finale_drum_keys(false)),
        (Profile::FinaleLaptop, finale_drum_keys(true)),
        (Profile::Dorico, dorico_drum_keys()),
    ] {
        for key in rows.into_iter().flat_map(|(_, keys)| keys) {
            assert!(
                pressed_on_drums(profile, key),
                "{profile:?}: {} does nothing",
                display(key)
            );
        }
    }
}

/// The tab sections list the keys that do something else on a tab staff.
#[test]
fn the_sheets_list_the_keys_that_differ_on_tab() {
    let mut wrong = Vec::new();
    for (profile, rows) in [
        (Profile::FinaleSimple, finale_tab_keys()),
        (Profile::FinaleLaptop, finale_tab_keys()),
        (Profile::Dorico, dorico_tab_keys()),
    ] {
        let listed: Vec<KeyPress> = rows.into_iter().flat_map(|(_, keys)| keys).collect();
        for code in codes() {
            for bits in 0..8 {
                let key = press(code, bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                // These go to the next staff, which is another one from here.
                if matches!(code, Up | Down) && key.mods.command {
                    continue;
                }
                let tab = pressed_on_a_guitar(profile, key, true);
                let differs = tab != pressed_on_a_guitar(profile, key, false);
                let name = display(key);
                match listed.contains(&key) {
                    true if tab.is_none() => {
                        wrong.push(format!("{profile:?}: {name} does nothing"))
                    }
                    false if differs => wrong.push(format!("{profile:?}: {name} is not listed")),
                    _ => {}
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every key without its modifiers.
fn codes() -> Vec<KeyCode> {
    ('a'..='z')
        .map(Letter)
        .chain((0..=9).map(Digit))
        .chain((0..=9).map(pad))
        .chain((1..=12).map(F))
        .chain("=-/\\.`,;'[]{}|~#:\"@".chars().map(Symbol))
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
            Tab, Space,
        ])
        .collect()
}

#[test]
fn the_sheets_list_exactly_the_keys_that_work() {
    let codes = codes();
    let mut wrong = Vec::new();
    for (profile, groups) in [
        (Profile::FinaleSimple, note_keys(false)),
        (Profile::FinaleLaptop, note_keys(true)),
        (Profile::Dorico, dorico_keys()),
    ] {
        let listed: Vec<KeyPress> = groups
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .flat_map(|(_, keys)| keys)
            .collect();
        for key in &listed {
            if !works(profile, *key) {
                wrong.push(format!("{profile:?}: {} does nothing", display(*key)));
            }
            // Shift+Up and Down differ with the caret on and off, as do
            // Dorico's letters.
            let twice = matches!(key.code, Up | Down)
                || (profile == Profile::Dorico && key.code == Letter('f'));
            if !twice && listed.iter().filter(|k| *k == key).count() > 1 {
                wrong.push(format!("{profile:?}: {} is listed twice", display(*key)));
            }
        }
        // Esc, Delete and Backspace work whatever else is held.
        let any = [Escape, Delete, Backspace];
        for code in codes.iter().filter(|c| !any.contains(c)) {
            // These are typed with Shift, which the sheet does not repeat.
            let shifted = matches!(code, Symbol('{' | '}' | '|' | '~' | '#' | ':' | '"' | '@'));
            for bits in (0..8).filter(|bits| !shifted || bits & 1 == 0) {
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

/// The keys left unbound for now (see `docs/backlog.md`).
#[test]
fn keys_waiting_for_the_backlog_do_nothing() {
    for profile in [Profile::FinaleSimple, Profile::FinaleLaptop] {
        for key in [
            k(With::Nothing, Letter('h')),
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
    for (name, sheet) in [("finale", sheet()), ("dorico", dorico_sheet())] {
        let path = format!("{}/../../docs/{name}-keys.md", env!("CARGO_MANIFEST_DIR"));
        if std::env::var_os("UPDATE_CHEAT_SHEET").is_some() {
            std::fs::write(&path, &sheet).unwrap();
        }
        let saved = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            saved.replace("\r\n", "\n") == sheet,
            "{name}: run UPDATE_CHEAT_SHEET=1 cargo test -p notare-desktop cheat_sheet"
        );
    }
}
