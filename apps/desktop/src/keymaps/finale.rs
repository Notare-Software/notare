//! The Finale key maps in the window: the Full keyboard and Laptop sets.

use notare_engine::input::{KeyCode, KeyPress, PadKey};

use super::{Grid, KeyMap, Keypad};
use crate::commands::{Cmd, alt, ctrl, ctrl_shift, display, press};

pub static FULL: KeyMap = KeyMap {
    label: "Finale",
    name: "Finale keys, Full keyboard",
    window_keys,
    shortcut: |cmd| shortcut(cmd, false),
    keypad: Keypad::Single("Finale, Full keyboard", grid),
    chosen: "Finale keys, Full keyboard: durations are on the numeric keypad. \
             Without one, choose Finale Laptop",
    hint: Some(
        "Full keyboard: the numeric keypad picks durations and the number row adds \
         intervals. Without a numeric keypad, choose Finale Laptop.",
    ),
    options: OPTIONS,
};

pub static LAPTOP: KeyMap = KeyMap {
    label: "Finale Laptop",
    name: "Finale keys, Laptop Set",
    window_keys,
    shortcut: |cmd| shortcut(cmd, true),
    keypad: Keypad::Single("Finale, Laptop Set", grid),
    chosen: "Finale keys, Laptop Set: 0 to 8 choose durations, F2 to F8 add intervals",
    hint: Some(
        "Laptop Set: 0 to 8 pick durations and F2 to F8 add intervals. With a numeric \
         keypad, choose Finale.",
    ),
    options: OPTIONS,
};

const OPTIONS: &[(Cmd, &str)] = &[(
    Cmd::DurationCommits,
    "Duration keys enter notes: a duration writes a note at the caret's height, \
     as in Speedy Entry",
)];

fn window_keys() -> Vec<(KeyPress, Cmd)> {
    use Cmd::*;
    vec![
        (press(KeyCode::Letter('k'), true, true, false), Palette),
        (press(KeyCode::F(9), false, false, false), ArrangementPanel),
        (press(KeyCode::F(10), false, false, false), InspectorPanel),
        (press(KeyCode::Letter('p'), true, true, false), PreviewMode),
        (press(KeyCode::Letter('z'), true, true, false), UndoHistory),
    ]
}

/// The keys of Finale's two sets (see `docs/phase-2.7.md`).
fn shortcut(cmd: Cmd, laptop: bool) -> Option<String> {
    use Cmd::*;
    let of = |code, shift, command, alt| display(press(code, shift, command, alt));
    let sign = |symbol| of(KeyCode::Symbol(symbol), false, false, laptop);
    let half = |symbol, pad| {
        if laptop {
            KeyCode::Symbol(symbol)
        } else {
            KeyCode::Pad(pad)
        }
    };
    let digit = |d| {
        if laptop {
            KeyCode::Digit(d)
        } else {
            KeyCode::Pad(PadKey::Digit(d))
        }
    };
    let articulation = |letter| {
        if laptop {
            format!("`, then {letter}")
        } else {
            format!("{}, then {letter}", alt("A"))
        }
    };
    Some(match cmd {
        Duration(7) => of(digit(8), false, false, false),
        Duration(8) if laptop => of(KeyCode::Digit(0), false, false, false),
        Duration(8) => of(KeyCode::Digit(0), true, true, true),
        Duration(d) => of(digit(7 - d), false, false, false),
        Rest if laptop => "Tab".into(),
        Rest => "Keypad 0".into(),
        Sharp => sign('='),
        Flat => sign('-'),
        HalfStepUp => of(half('=', PadKey::Plus), false, false, false),
        HalfStepDown => of(half('-', PadKey::Minus), false, false, false),
        Voice(v) => of(KeyCode::Digit(v + 1), true, false, true),
        Respell => alt("E"),
        Flip => "L".into(),
        Accent => articulation("A"),
        Staccato => articulation("S"),
        Tenuto => articulation("T"),
        Clef => alt("C"),
        KeySignature => alt("K"),
        TimeSignature => alt("T"),
        NoteInput => of(KeyCode::Enter, false, false, false),
        Dot => ".".into(),
        Natural => "N".into(),
        Triplet => "9".into(),
        Grace => ctrl("G"),
        Appoggiatura => of(KeyCode::Letter('g'), false, true, true),
        Tie => "T".into(),
        FlipTie => ctrl("F"),
        AutomaticTie => ctrl_shift("F"),
        Lyrics => ctrl("L"),
        ChordSymbol => ctrl("K"),
        Expression | Dynamic => ctrl("E"),
        Technique => ctrl("T"),
        ForceDuration => of(KeyCode::Letter('o'), true, false, false),
        TupletRatio => alt("9"),
        RehearsalMark => ctrl("R"),
        EditMode => ctrl_shift("P"),
        _ => return None,
    })
}

/// Finale's keypad: durations 64th to double whole on 1 to 8, as in its Full
/// keyboard set. In the Laptop Set the same buttons work with the mouse.
fn grid() -> Grid {
    use Cmd::*;
    let d = |n| Some(Duration(n));
    [
        [None, Some(Tie), None, Some(HalfStepDown)],
        [d(0), d(7), Some(Triplet), Some(HalfStepUp)],
        [d(3), d(2), d(1), None],
        [d(6), d(5), d(4), Some(NoteInput)],
        [Some(Rest), None, Some(Dot), None],
    ]
}
