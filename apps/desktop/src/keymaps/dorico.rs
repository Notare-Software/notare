//! The Dorico key map in the window.

use notare_engine::input::{KeyCode, KeyPress};

use super::{Grid, KeyMap, Keypad};
use crate::commands::{Cmd, alt, display, press};

pub static DORICO: KeyMap = KeyMap {
    label: "Dorico",
    name: "Dorico keys",
    window_keys,
    shortcut,
    keypad: Keypad::Single("Dorico", grid),
    chosen: "Dorico keys: Shift+N starts note input, 1 to 9 choose durations, \
             Shift with a letter opens a popover",
    hint: Some(
        "1 to 9 pick durations (6 a quarter), Space moves the caret on, and Shift \
         with a letter opens a popover for each kind of marking.",
    ),
    options: &[],
};

fn window_keys() -> Vec<(KeyPress, Cmd)> {
    use Cmd::*;
    vec![
        // Dorico's jump bar.
        (press(KeyCode::Letter('j'), false, false, false), Palette),
        (press(KeyCode::Letter('k'), true, true, false), Palette),
        // Dorico's left and right zones, and all of them.
        (
            press(KeyCode::Digit(7), false, true, false),
            ArrangementPanel,
        ),
        (press(KeyCode::Digit(9), false, true, false), InspectorPanel),
        (press(KeyCode::Digit(0), false, true, false), HidePanels),
        (press(KeyCode::Letter('g'), false, true, false), GoToBar),
        (press(KeyCode::Letter('z'), true, true, false), Redo),
        (press(KeyCode::Letter('z'), false, false, false), ZoomIn),
        (press(KeyCode::Letter('x'), false, false, false), ZoomOut),
    ]
}

fn shortcut(cmd: Cmd) -> Option<String> {
    use Cmd::*;
    let shift = |c| display(press(KeyCode::Letter(c), true, false, false));
    let of = |code, shift, command, alt| display(press(code, shift, command, alt));
    Some(match cmd {
        NoteInput => shift('n'),
        Insert => "I".into(),
        Duration(7) => "9".into(),
        Duration(8) => "1".into(),
        Duration(6) => "2".into(),
        Duration(d) => (8 - d).to_string(),
        Dot => ".".into(),
        Rest => ",".into(),
        Natural => "0".into(),
        Sharp => "=".into(),
        Flat => "-".into(),
        HalfStepUp => of(KeyCode::Up, true, false, true),
        HalfStepDown => of(KeyCode::Down, true, false, true),
        TupletRatio => ";".into(),
        Grace => "/".into(),
        Tie => "T".into(),
        Repeat => "R".into(),
        ReinputPitches => "L".into(),
        ForceDuration => "O".into(),
        ChordMode => "Q".into(),
        PitchFirst => "K".into(),
        Flip => "F".into(),
        MoveStaffUp => alt("N"),
        MoveStaffDown => alt("M"),
        Accent => "[".into(),
        Staccato => "]".into(),
        Marcato => "'".into(),
        Tenuto => "\\".into(),
        Staccatissimo => "}".into(),
        Slur => "S".into(),
        Dynamic | Expression => shift('d'),
        KeySignature => shift('k'),
        TimeSignature => shift('m'),
        Tempo => shift('t'),
        Clef => shift('c'),
        Barline => shift('b'),
        Ornaments => shift('o'),
        Technique => shift('p'),
        Holds => shift('h'),
        StaffText => shift('x'),
        SystemText => of(KeyCode::Letter('x'), true, false, true),
        Lyrics => shift('l'),
        ChordSymbol => shift('q'),
        RehearsalMark => shift('a'),
        NoteTools => shift('i'),
        Fingering => shift('f'),
        Tremolos => shift('r'),
        Cue => shift('u'),
        Stress => "{".into(),
        Unstress if cfg!(target_os = "macos") => "\"".into(),
        Unstress => "@".into(),
        _ => return None,
    })
}

/// Dorico has no keypad of its own, so the floating one is laid out as its
/// note values run on the number row, with the marks for the next note.
fn grid() -> Grid {
    use Cmd::*;
    let d = |n| Some(Duration(n));
    [
        [Some(NoteInput), Some(Accent), Some(Staccato), Some(Tenuto)],
        [Some(Natural), Some(Sharp), Some(Flat), Some(Marcato)],
        [d(2), d(1), d(0), None],
        [d(5), d(4), d(3), Some(Tie)],
        [Some(Rest), None, Some(Dot), None],
    ]
}
