//! The gate for tab: a guitar part with a tab staff is entered with each key
//! map's own keys and with the mouse, tuned, and saved.

use notare_engine::edit::TabView;
use notare_engine::input::{KeyCode, PadKey, Profile};
use notare_engine::templates::Template;
use notare_layout::STRING_GAP;
use notare_model::{Event, Fraction, Pitch};

use crate::app::{Editor, InputMessage, Message, ScoreMessage};
use crate::board::x_of;
use crate::commands::Cmd;
use crate::gate::{
    block_of_section, board_painter, click_board, editor, ink, keys, plain, round_trip,
};

use KeyCode::*;

const NOTES: &str = "s-acoustic-guitar";
const TAB: &str = "s-acoustic-guitar-tab";

fn run(ed: &mut Editor, cmd: Cmd) {
    let _ = ed.update(Message::Run(cmd));
}

fn score(ed: &mut Editor, message: ScoreMessage) {
    let _ = ed.update(Message::Score(message));
}

/// A guitar with a tab staff, added with the ribbon's commands.
fn guitar(profile: Profile) -> (Editor, String) {
    let mut ed = editor(Template::Blank);
    let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
    score(
        &mut ed,
        ScoreMessage::AddInstrument("Acoustic Guitar".into()),
    );
    let section = ed.selected_section().unwrap().to_owned();
    click_staff(&mut ed, &section, NOTES, Fraction::ZERO, 2.0);
    assert!(!ed.is_on(Cmd::TabStaff));
    run(&mut ed, Cmd::TabStaff);
    assert!(ed.is_on(Cmd::TabStaff) && !ed.is_on(Cmd::TabOnly));
    (ed, section)
}

/// Clicks a staff at a time in the section, this far below its top.
fn click_staff(ed: &mut Editor, section: &str, staff: &str, at: Fraction, y: f32) {
    let block = &ed.board.blocks[block_of_section(ed, section)];
    let map = &block.strip.as_ref().expect("expanded").map;
    let (ox, oy) = block.strip_origin();
    let staff = map.staves.iter().find(|s| s.staff == staff).expect("staff");
    let x = x_of(map, at).expect("a bar") + 0.1;
    let y = staff.top + y;
    click_board(ed, ox + x, oy + y, false);
}

fn events<'a>(ed: &'a Editor, section: &str) -> Vec<&'a Event> {
    let voice = &ed.doc.score().sections[section].staves[NOTES].voices[0];
    voice.iter().filter(|e| !e.notes.is_empty()).collect()
}

/// Every note as its sound and string.
fn frets(ed: &Editor, section: &str) -> Vec<Vec<(i32, Option<u8>)>> {
    let note = |n: &notare_model::Note| (n.pitch().map_or(0, Pitch::midi), n.string);
    let notes = events(ed, section).into_iter();
    notes.map(|e| e.notes.iter().map(note).collect()).collect()
}

/// An E minor chord, then the open low string and fret 12 on the first.
#[test]
fn a_tab_part_in_every_key_map() {
    for profile in [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
        Profile::Dorico,
    ] {
        let (mut ed, section) = guitar(profile);
        // The caret goes to the string that is clicked.
        run(&mut ed, Cmd::NoteInput);
        run(&mut ed, Cmd::Duration(2));
        assert!(ed.input.active);
        click_staff(
            &mut ed,
            &section,
            TAB,
            Fraction::ZERO,
            3.0 * STRING_GAP + 0.3,
        );
        assert!(events(&ed, &section).is_empty(), "a click types nothing");
        assert_eq!(ed.input.tab(ed.doc.score()).unwrap().string, 4);
        let marks = ed.marks();
        let (_, _, top, height) = marks.caret.unwrap();
        assert_eq!(height, 5.0 * STRING_GAP);
        assert_eq!(marks.string, Some(top + 3.0 * STRING_GAP));
        assert!(ink(&board_painter(&ed), 1600, 1200, &format!("tab-{profile:?}")) > 100);
        match profile {
            Profile::Sibelius | Profile::Dorico => {
                let next = if profile == Profile::Dorico {
                    Space
                } else {
                    Right
                };
                let codes = [
                    Digit(2),
                    Down,
                    Digit(2),
                    Down,
                    Digit(0),
                    next,
                    Digit(0),
                    next,
                    Up,
                    Up,
                    Up,
                    Up,
                    Up,
                    Digit(1),
                    Digit(2),
                ];
                for code in codes {
                    plain(&mut ed, code);
                }
            }
            _ => {
                let fret = |ed: &mut Editor, d: u8| {
                    if profile == Profile::FinaleSimple {
                        plain(ed, Pad(PadKey::Digit(d)));
                    } else {
                        keys(ed, Digit(d), true, true, false);
                    }
                };
                fret(&mut ed, 2);
                keys(&mut ed, Digit(5), false, false, true);
                fret(&mut ed, 2);
                keys(&mut ed, Digit(6), false, false, true);
                fret(&mut ed, 0);
                plain(&mut ed, Enter);
                plain(&mut ed, Digit(1));
                if profile == Profile::FinaleSimple {
                    keys(&mut ed, Pad(PadKey::Digit(2)), false, true, false);
                } else {
                    // Without a keypad, two digits typed quickly.
                    fret(&mut ed, 1);
                    fret(&mut ed, 2);
                }
            }
        }
        let part = frets(&ed, &section);
        let chord = vec![(40, Some(6)), (47, Some(5)), (52, Some(4))];
        assert_eq!(part[0], chord, "{profile:?}");
        assert_eq!(part[1], [(40, Some(6))], "{profile:?}");
        assert_eq!(part[2], [(76, Some(1))], "{profile:?}");
        round_trip(&mut ed, &format!("tab-{profile:?}"));
    }
}

/// Outside note input, a click on a fret chooses its note, and digits change
/// it. The buttons move it to another string.
#[test]
fn frets_change_where_they_are_clicked() {
    let (mut ed, section) = guitar(Profile::Sibelius);
    click_staff(&mut ed, &section, TAB, Fraction::ZERO, 0.0);
    run(&mut ed, Cmd::NoteInput);
    for code in [Digit(3), Down, Digit(1), Escape] {
        plain(&mut ed, code);
    }
    let id = events(&ed, &section)[0].id.clone();
    let block = &ed.board.blocks[block_of_section(&ed, &section)];
    let map = &block.strip.as_ref().unwrap().map;
    let (ox, oy) = block.strip_origin();
    let fret = |note| {
        let mut on_tab = map.notes.iter().filter(|n| n.staff == TAB);
        let n = on_tab.find(|n| n.event == id && n.note == note).unwrap();
        (ox + (n.left + n.right) / 2.0, oy + (n.top + n.bottom) / 2.0)
    };
    // The lower note is on string 2.
    let (x, y) = fret(0);
    click_board(&mut ed, x, y, false);
    assert_eq!(ed.input.cursor.chord_note, Some((id, 0)));
    assert_eq!(ed.input.tab(ed.doc.score()).unwrap().string, 2);
    plain(&mut ed, Digit(3));
    assert_eq!(frets(&ed, &section), [[(62, Some(2)), (67, Some(1))]]);
    assert!(ed.can(Cmd::StringDown));
    run(&mut ed, Cmd::StringDown);
    assert_eq!(frets(&ed, &section), [[(62, Some(3)), (67, Some(1))]]);

    // A click in an empty bar of the tab selects that bar of the music.
    click_staff(&mut ed, &section, TAB, Fraction::new(3, 2), 1.0);
    let range = ed.input.cursor.range.clone().unwrap();
    assert_eq!(range.staves, [NOTES]);
    let (_, _, top, _, bottom) = ed.marks().ranges[0];
    assert!(bottom - top > 12.0, "both staves are marked");
}

/// The Score panel sets the staves, the tuning and the capo.
#[test]
fn staves_tuning_and_capo() {
    let (mut ed, section) = guitar(Profile::Sibelius);
    let id = ed.doc.score().instruments[0].id.clone();
    let tuning = |ed: &Editor| {
        ed.doc.score().instruments[0].staves[0]
            .tuning
            .clone()
            .unwrap()
    };
    score(&mut ed, ScoreMessage::Capo(id.clone(), 2));
    score(
        &mut ed,
        ScoreMessage::Tuning(id.clone(), "D2 A2 D3 G3 B3 E4".into()),
    );
    assert_eq!(tuning(&ed).capo, 2);
    assert_eq!(
        notare_engine::tunings::text(&tuning(&ed)),
        "D2 A2 D3 G3 B3 E4"
    );
    // Not a tuning: nothing changes, and the status bar says what to type.
    score(&mut ed, ScoreMessage::Tuning(id.clone(), "D A D".into()));
    assert_eq!(
        notare_engine::tunings::text(&tuning(&ed)),
        "D2 A2 D3 G3 B3 E4"
    );
    assert!(ed.status.contains("octave"), "{}", ed.status);
    // Tab alone shows on the same staff.
    click_staff(&mut ed, &section, TAB, Fraction::ZERO, 0.0);
    run(&mut ed, Cmd::TabOnly);
    assert!(ed.is_on(Cmd::TabOnly));
    assert_eq!(
        TabView::of(&ed.doc.score().instruments[0]),
        Some(TabView::Tab)
    );
    run(&mut ed, Cmd::TabStaff);
    assert_eq!(
        TabView::of(&ed.doc.score().instruments[0]),
        Some(TabView::Notation)
    );
    score(&mut ed, ScoreMessage::Staves(id, TabView::Both));
    assert!(ed.is_on(Cmd::TabStaff));
    round_trip(&mut ed, "tab-settings");
}
