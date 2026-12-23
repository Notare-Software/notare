//! The gate for percussion: a drum part is entered with each key map's own
//! keys, with the mouse and from the list of drums, and its drum map changed.

use notare_engine::input::{KeyCode, Profile};
use notare_engine::templates::Template;
use notare_model::{Fraction, Notehead, StemDirection};

use crate::app::{DrumMessage, Editor, InputMessage, Message, OverlayMessage, ScoreMessage};
use crate::board::x_of;
use crate::commands::Cmd;
use crate::gate::{
    block_of_section, board_painter, click_board, editor, ink, keys, plain, round_trip,
};

use crate::surface::SurfaceEvent;

use KeyCode::*;

const KIT: &str = "s-drum-kit";
const GUITAR: &str = "s-acoustic-guitar";

fn run(ed: &mut Editor, cmd: Cmd) {
    let _ = ed.update(Message::Run(cmd));
}

fn send(ed: &mut Editor, message: DrumMessage) {
    let _ = ed.update(Message::Drums(message));
}

/// A drum kit and a guitar, with the caret on the drums in note input.
fn drummer(profile: Profile) -> (Editor, String) {
    let mut ed = editor(Template::Blank);
    let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
    for name in ["Drum Kit", "Acoustic Guitar"] {
        let _ = ed.update(Message::Score(ScoreMessage::AddInstrument(name.into())));
    }
    let section = ed.selected_section().unwrap().to_owned();
    click_staff(&mut ed, &section, KIT, Fraction::ZERO, 2.0, false);
    run(&mut ed, Cmd::NoteInput);
    run(&mut ed, Cmd::Duration(3));
    assert!(ed.input.active);
    (ed, section)
}

/// Clicks a staff at a time in the section, this far below its top line.
fn click_staff(ed: &mut Editor, section: &str, staff: &str, at: Fraction, y: f32, shift: bool) {
    let (x, y) = place(ed, section, staff, at, y);
    click_board(ed, x, y, shift);
}

fn place(ed: &Editor, section: &str, staff: &str, at: Fraction, y: f32) -> (f32, f32) {
    let block = &ed.board.blocks[block_of_section(ed, section)];
    let map = &block.strip.as_ref().expect("expanded").map;
    let (ox, oy) = block.strip_origin();
    let staff = map.staves.iter().find(|s| s.staff == staff).expect("staff");
    let x = x_of(map, at).expect("a bar") + 0.1;
    (ox + x, oy + staff.top + y)
}

/// The drums of a voice, as `at drum+drum`.
fn part(ed: &Editor, section: &str, voice: usize) -> Vec<String> {
    let voices = &ed.doc.score().sections[section].staves[KIT].voices;
    let events = voices.get(voice).into_iter().flatten();
    let events = events.filter(|e| !e.notes.is_empty());
    events
        .map(|e| {
            let drums: Vec<_> = e.notes.iter().filter_map(|n| n.drum.as_deref()).collect();
            format!("{} {}", e.at, drums.join("+"))
        })
        .collect()
}

/// Hands in voice 1 and feet in voice 2, whichever way they are typed.
#[test]
fn a_drum_part_in_every_key_map() {
    for profile in [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
        Profile::Dorico,
    ] {
        let (mut ed, section) = drummer(profile);
        match profile {
            Profile::Sibelius => {
                // Hands first: G is the hi-hat's line.
                for _ in 0..4 {
                    plain(&mut ed, Letter('g'));
                }
                // Then back for the feet, from the list of drums.
                for _ in 0..4 {
                    plain(&mut ed, Left);
                }
                send(&mut ed, DrumMessage::Enter("kick".into()));
            }
            Profile::Dorico => {
                for i in 0..2 {
                    // Q writes chords; the kick is a voice of its own.
                    plain(&mut ed, Letter('q'));
                    plain(&mut ed, Letter('g'));
                    plain(&mut ed, Letter(if i == 0 { 'f' } else { 'c' }));
                    plain(&mut ed, Letter('q'));
                    assert_eq!(ed.input.cursor.caret.as_ref().unwrap().at, eighths(i + 1));
                }
            }
            _ => {
                // Up and Down choose, Return enters.
                assert_eq!(chosen(&ed), "kick");
                plain(&mut ed, Enter);
                while chosen(&ed) != "snare" {
                    plain(&mut ed, Up);
                }
                plain(&mut ed, Enter);
            }
        }
        let feet = part(&ed, &section, 1);
        match profile {
            Profile::Sibelius => {
                let hats = ["0/1 hihat", "1/8 hihat", "1/4 hihat", "3/8 hihat"];
                assert_eq!(part(&ed, &section, 0), hats);
                assert_eq!(feet, ["0/1 kick"]);
            }
            Profile::Dorico => {
                assert_eq!(part(&ed, &section, 0)[1], "1/8 snare+hihat");
            }
            _ => {
                assert_eq!(part(&ed, &section, 0), ["1/8 snare"]);
                assert_eq!(feet, ["0/1 kick"]);
            }
        }
        assert!(
            ink(
                &board_painter(&ed),
                1600,
                1200,
                &format!("drums-{profile:?}")
            ) > 100
        );
        round_trip(&mut ed, &format!("drums-{profile:?}"));
    }
}

fn eighths(n: i64) -> Fraction {
    Fraction::new(n, 8)
}

fn chosen(ed: &Editor) -> String {
    ed.input.drum(ed.doc.score()).unwrap()
}

/// A click enters the drum nearest the pointer, and Shift-click adds one.
#[test]
fn drums_with_the_mouse() {
    let (mut ed, section) = drummer(Profile::Sibelius);
    // Above the staff is the hi-hat; the snare is in the third space.
    let (x, y) = place(&ed, &section, KIT, Fraction::ZERO, -0.4);
    let (sx, sy) = ed.camera.to_screen(x, y);
    let at = iced::Point::new(sx, sy);
    let _ = ed.update(Message::Surface(SurfaceEvent::Moved { at }));
    let (_, _, shadow) = ed.marks().shadow.expect("a shadow note");
    let top = ed.marks().caret.unwrap().2;
    assert_eq!(shadow, top - 0.5, "on the hi-hat's line");
    click_board(&mut ed, x, y, false);
    assert_eq!(part(&ed, &section, 0), ["0/1 hihat"]);
    let marks = ed.marks();
    assert_eq!(marks.string, Some(marks.caret.unwrap().2 - 0.5));
    click_staff(&mut ed, &section, KIT, Fraction::ZERO, 1.6, true);
    click_staff(&mut ed, &section, KIT, Fraction::ZERO, 3.6, true);
    assert_eq!(part(&ed, &section, 0), ["0/1 snare+hihat"]);
    assert_eq!(part(&ed, &section, 1), ["0/1 kick"]);
    // The notes are where the pointer was.
    let block = &ed.board.blocks[block_of_section(&ed, &section)];
    let map = &block.strip.as_ref().unwrap().map;
    let staff = map.staves.iter().find(|s| s.staff == KIT).unwrap();
    let mut heights: Vec<f32> = map
        .notes
        .iter()
        .filter(|n| n.staff == KIT)
        .map(|n| (n.top + n.bottom) / 2.0 - staff.top)
        .collect();
    heights.sort_by(f32::total_cmp);
    for (height, there) in heights.iter().zip([-0.5, 1.5, 3.5]) {
        assert!((height - there).abs() < 0.3, "{heights:?}");
    }
    // A guitar still takes pitches.
    click_staff(&mut ed, &section, GUITAR, Fraction::ZERO, 2.0, false);
    let guitar = &ed.doc.score().sections[&section].staves[GUITAR].voices[0];
    assert!(guitar[0].notes[0].pitch().is_some());
    assert!(!ed.can(Cmd::DrumMap));
}

/// The dialog adds, renames, changes and removes drums as one edit.
#[test]
fn the_drum_map_dialog() {
    let (mut ed, section) = drummer(Profile::Sibelius);
    plain(&mut ed, Letter('c'));
    let before = ed.doc.score().clone();
    run(&mut ed, Cmd::DrumMap);
    let row = |ed: &Editor, name: &str| {
        let draft = ed.shell.drum_map.as_ref().unwrap();
        draft.drums.iter().position(|d| d.1.name == name).unwrap()
    };
    let crash = row(&ed, "Crash 2");
    send(&mut ed, DrumMessage::Remove(crash));
    let ride = row(&ed, "Ride");
    send(&mut ed, DrumMessage::Name(ride, "Big ride ".into()));
    send(&mut ed, DrumMessage::Add);
    // Keys go to the dialog, not to the music.
    plain(&mut ed, Letter('c'));
    assert_eq!(*ed.doc.score(), before);
    // The new drum needs a name.
    plain(&mut ed, Enter);
    let draft = ed.shell.drum_map.clone().unwrap();
    assert!(draft.error.unwrap().contains("name"));
    let new = draft.drums.len() - 1;
    send(&mut ed, DrumMessage::Name(new, "Cowbell".into()));
    send(&mut ed, DrumMessage::Position(new, 12));
    send(&mut ed, DrumMessage::Head(new, Some(Notehead::TriangleUp)));
    send(&mut ed, DrumMessage::Stem(new, Some(StemDirection::Up)));
    send(&mut ed, DrumMessage::Sound(new, Some(56)));
    send(&mut ed, DrumMessage::Save);
    assert!(ed.shell.drum_map.is_none());
    let drums = &ed.doc.score().instruments[0].staves[0].drums;
    assert_eq!(drums["ride"].name, "Big ride");
    assert!(!drums.contains_key("crash-2"));
    let (last, cowbell) = drums.last().unwrap();
    assert_eq!((last.as_str(), cowbell.midi), ("cowbell", Some(56)));
    send(&mut ed, DrumMessage::Enter("cowbell".into()));
    assert_eq!(part(&ed, &section, 0), ["0/1 snare", "1/8 cowbell"]);
    run(&mut ed, Cmd::DrumMap);
    let used = ed.shell.drum_map.as_ref().unwrap().used.clone();
    assert_eq!(used, ["snare", "cowbell"]);
    // Esc changes nothing, in a field or out of it.
    let name = row(&ed, "Kick");
    send(&mut ed, DrumMessage::Name(name, "Boom".into()));
    let _ = ed.update(Message::Overlay(OverlayMessage::FieldEscape));
    assert!(ed.shell.drum_map.is_none());
    round_trip(&mut ed, "drums-map");
    keys(&mut ed, Letter('z'), false, true, false);
    keys(&mut ed, Letter('z'), false, true, false);
    assert_eq!(*ed.doc.score(), before, "one undo for the whole dialog");
}
