//! The Sibelius key map in the window.

use notare_engine::input::{KeyCode, KeyPress, PadLayout as Layout};

use super::{Grid, KeyMap, Keypad};
use crate::commands::{Cmd, alt, c, ctrl, ctrl_shift, display, press};

pub static SIBELIUS: KeyMap = KeyMap {
    label: "Sibelius",
    name: "Sibelius keys",
    window_keys,
    shortcut,
    keypad: Keypad::Layouts(grid),
    chosen: "",
    hint: None,
    options: &[(
        Cmd::LaptopKeys,
        "Laptop keys (Sibelius): the number row is the Keypad, \
         Shift+1 to 9 add intervals",
    )],
};

fn window_keys() -> Vec<(KeyPress, Cmd)> {
    use Cmd::*;
    vec![
        (press(KeyCode::Symbol(','), false, false, false), Palette),
        (
            press(KeyCode::Letter('n'), false, true, true),
            ArrangementPanel,
        ),
        (press(KeyCode::Letter('k'), false, true, true), Keypad),
        (
            press(KeyCode::Letter('i'), true, true, false),
            InspectorPanel,
        ),
        (press(KeyCode::Letter('x'), false, true, true), HidePanels),
        (c('f'), Find),
        (c('g'), FindNext),
        (press(KeyCode::Letter('g'), false, true, true), GoToBar),
        (press(KeyCode::Letter('z'), true, true, false), UndoHistory),
        (press(KeyCode::Letter('y'), true, true, false), RedoHistory),
        (press(KeyCode::Digit(0), false, true, false), Fit),
        (press(KeyCode::Digit(1), false, true, false), Zoom100),
        // Use Multirests in Sibelius.
        (
            press(KeyCode::Letter('m'), true, true, false),
            MultiBarRests,
        ),
        // Sibelius's Instrument Change.
        (
            press(KeyCode::Letter('i'), true, true, true),
            ChangeInstrument,
        ),
        // Sibelius's Paste as Cue.
        (press(KeyCode::Letter('v'), true, true, true), PasteAsCue),
        // Sibelius leaves Alt+E free.
        (press(KeyCode::Letter('e'), false, false, true), MakeEndings),
    ]
}

fn shortcut(cmd: Cmd) -> Option<String> {
    use Cmd::*;
    let mac = cfg!(target_os = "macos");
    let f8 = |key: &str| format!("F8, Keypad {key}");
    let f9 = |key: &str| format!("F9, Keypad {key}");
    let f10 = |key: &str| format!("F10, Keypad {key}");
    let f11 = |key: &str| format!("F11, Keypad {key}");
    Some(match cmd {
        NoteInput => "N".into(),
        Duration(6) => f8("1"),
        Duration(7) => f8("6"),
        Duration(d @ 0..=5) => format!("Keypad {}", 6 - d),
        Dot => "Keypad .".into(),
        DoubleDot => f8("."),
        Rest => "Keypad 0".into(),
        BarRest => f8("0"),
        Natural => "Keypad 7".into(),
        Sharp => "Keypad 8".into(),
        Flat => "Keypad 9".into(),
        Voice(v) => alt(&(v + 1).to_string()),
        Triplet => ctrl("3"),
        Tuplet(n) => ctrl(&n.to_string()),
        StickyTuplets => display(press(KeyCode::Letter('k'), true, false, true)),
        Grace => ";".into(),
        Appoggiatura => f8("8"),
        Tie => "Keypad Enter".into(),
        Repeat => "R".into(),
        Respell => "Return".into(),
        Flip => "X".into(),
        SwapVoices => display(press(KeyCode::Letter('v'), true, false, false)),
        MoveStaffUp => ctrl_shift("Up"),
        MoveStaffDown => ctrl_shift("Down"),
        PadLayout(n) => format!("F{n}"),
        NextPadLayout => "Keypad +".into(),
        Accent if mac => "Keypad =".into(),
        Accent => "Keypad /".into(),
        Staccato if mac => "Keypad /".into(),
        Staccato => "Keypad *".into(),
        Tenuto if mac => "Keypad *".into(),
        Tenuto => "Keypad -".into(),
        Marcato => f10("5"),
        Staccatissimo => f10("8"),
        Fermata => f10("6"),
        BreathMark => f10("1"),
        Caesura => f10("2"),
        Tremolo(n) => f9(&n.to_string()),
        BuzzRoll => f9("6"),
        TremoloWithNext => f9("Enter"),
        Beam(n) => f9(&(n + 7).to_string()),
        Arpeggio(3) => f11("3"),
        Arpeggio(n) => f11(&(n + 7).to_string()),
        Scoop => f11("4"),
        Fall => f11("5"),
        Doit => f11("6"),
        Plop => f11("1"),
        IrregularBar => alt("B"),
        Slur => "S".into(),
        Hairpin => "H".into(),
        Diminuendo => display(press(KeyCode::Letter('h'), true, false, false)),
        Lines => "L".into(),
        Clef => "Q".into(),
        KeySignature => "K".into(),
        TimeSignature => "T".into(),
        AddInstrument => "I".into(),
        AddBar => ctrl("B"),
        InsertBar => ctrl_shift("B"),
        DeleteBars => ctrl("Backspace"),
        Lyrics => ctrl("L"),
        ChordSymbol => ctrl("K"),
        Expression | Dynamic => ctrl("E"),
        Technique => ctrl("T"),
        Tempo => display(press(KeyCode::Letter('t'), false, true, true)),
        ForceDuration => "O".into(),
        RehearsalMark => ctrl("R"),
        _ => return None,
    })
}

/// The Keypad's grid for a layout. On a Mac the top row is Clear, = / *, and
/// the marks follow the keys.
fn grid(layout: Layout) -> Grid {
    use Cmd::*;
    let next = Some(NextPadLayout);
    match layout {
        Layout::Notes => [
            [Some(NoteInput), Some(Accent), Some(Staccato), Some(Tenuto)],
            [Some(Natural), Some(Sharp), Some(Flat), next],
            [
                Some(Duration(2)),
                Some(Duration(1)),
                Some(Duration(0)),
                None,
            ],
            [
                Some(Duration(5)),
                Some(Duration(4)),
                Some(Duration(3)),
                Some(Tie),
            ],
            [Some(Rest), None, Some(Dot), None],
        ],
        Layout::More => [
            [Some(NoteInput), None, None, None],
            [Some(Grace), Some(Appoggiatura), None, next],
            [None, None, Some(Duration(7)), None],
            [Some(Duration(6)), None, None, Some(Tie)],
            [Some(BarRest), None, Some(DoubleDot), None],
        ],
        Layout::Beams => [
            [Some(NoteInput), None, None, None],
            [Some(Beam(0)), Some(Beam(1)), Some(Beam(2)), next],
            [Some(Tremolo(4)), Some(Tremolo(5)), Some(BuzzRoll), None],
            [
                Some(Tremolo(1)),
                Some(Tremolo(2)),
                Some(Tremolo(3)),
                Some(TremoloWithNext),
            ],
            [None, None, None, None],
        ],
        Layout::Jazz => [
            [Some(NoteInput), None, None, None],
            [
                Some(Arpeggio(0)),
                Some(Arpeggio(1)),
                Some(Arpeggio(2)),
                next,
            ],
            [Some(Scoop), Some(Fall), Some(Doit), None],
            [Some(Plop), None, Some(Arpeggio(3)), Some(Tie)],
            [None, None, None, None],
        ],
        Layout::Articulations => [
            [Some(NoteInput), None, None, None],
            [Some(Staccato), Some(Staccatissimo), Some(Tenuto), next],
            [Some(Accent), Some(Marcato), Some(Fermata), None],
            [Some(BreathMark), Some(Caesura), None, Some(Tie)],
            [None, None, None, None],
        ],
    }
}
