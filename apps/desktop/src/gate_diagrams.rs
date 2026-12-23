//! The gate for Chord Diagrams: they are turned on, another shape is picked,
//! and one is clicked on the fretboard, with nothing but Notare.

use notare_engine::diagrams::shape_for;
use notare_engine::input::{KeyCode, Marking};
use notare_engine::templates::Template;
use notare_model::Fraction;

use crate::app::{DiagramMessage, Editor, Message, OverlayMessage, ScoreMessage};
use crate::commands::Cmd;
use crate::gate::{board_painter, click_board, editor, enter_text, ink, plain, round_trip};

const GUITAR: &str = "i-acoustic-guitar";
const UKE: &str = "i-ukulele";

fn run(ed: &mut Editor, cmd: Cmd) {
    let _ = ed.update(Message::Run(cmd));
}

fn send(ed: &mut Editor, message: DiagramMessage) {
    let _ = ed.update(Message::Diagram(message));
}

/// A guitar and a ukulele with C at the start of bar 1 and bar 2, diagrams
/// shown on both.
fn strummer() -> (Editor, String) {
    let mut ed = editor(Template::Blank);
    for name in ["Acoustic Guitar", "Ukulele"] {
        let _ = ed.update(Message::Score(ScoreMessage::AddInstrument(name.into())));
    }
    let section = ed.selected_section().unwrap().to_owned();
    for (staff, bar) in [("s-acoustic-guitar", 0), ("s-ukulele", 1)] {
        caret(&mut ed, &section, staff, bar);
        run(&mut ed, Cmd::ChordSymbol);
        enter_text(&mut ed, "C");
        let _ = ed.update(Message::Overlay(OverlayMessage::FieldEscape));
        assert!(!ed.is_on(Cmd::ChordDiagrams));
        run(&mut ed, Cmd::ChordDiagrams);
        assert!(ed.is_on(Cmd::ChordDiagrams));
    }
    (ed, section)
}

fn caret(ed: &mut Editor, section: &str, staff: &str, bar: i64) {
    ed.input.cursor.caret = Some(notare_engine::input::Caret {
        loc: notare_engine::edit::Loc {
            section: section.into(),
            staff: staff.into(),
            voice: 0,
        },
        at: Fraction::new(bar, 1),
        pitch: None,
    });
}

/// Clicks the Chord Symbol at the start of a bar, over a staff.
fn click_chord(ed: &mut Editor, section: &str, staff: &str, bar: i64) {
    let what = Marking::Chord(Fraction::new(bar, 1));
    let (b, _) = ed.mark_box(section, &what).expect("drawn");
    let block = &ed.board.blocks[b];
    let marks = &block.strip.as_ref().unwrap().map.marks;
    let m = marks
        .iter()
        .find(|m| m.staff == staff && crate::popovers::marking(m) == what)
        .expect("over the staff");
    let (ox, oy) = block.strip_origin();
    let (x, y) = (ox + (m.left + m.right) / 2.0, oy + (m.top + m.bottom) / 2.0);
    click_board(ed, x, y, false);
    assert_eq!(ed.selected_mark, Some((section.to_owned(), what)));
}

/// The frets shown on both chords, from the lowest string.
fn shown(ed: &Editor, section: &str, instrument: &str) -> [String; 2] {
    let score = ed.doc.score();
    let instrument = score.instruments.iter().find(|i| i.id == instrument);
    let chords = &score.sections[section].chord_symbols;
    [0, 1].map(|i| {
        let shape = shape_for(score, instrument.unwrap(), &chords[i]).expect("a shape");
        let fret = |f: &Option<u8>| f.map_or("x".into(), |f| f.to_string());
        shape.frets.iter().rev().map(fret).collect()
    })
}

#[test]
fn chord_diagrams_with_the_mouse() {
    let (mut ed, section) = strummer();
    assert_eq!(shown(&ed, &section, GUITAR), ["x32010", "x32010"]);
    assert_eq!(shown(&ed, &section, UKE), ["0003", "0003"]);

    // Pick another shape for every C on the guitar.
    click_chord(&mut ed, &section, "s-acoustic-guitar", 0);
    assert!(ed.can(Cmd::ChordDiagram));
    run(&mut ed, Cmd::ChordDiagram);
    let draft = ed.shell.diagram.as_ref().expect("open");
    assert_eq!(draft.instrument, GUITAR);
    assert!(draft.shapes.len() > 1 && draft.everywhere);
    assert!(ink(&board_painter(&ed), 1280, 800, "diagram-dialog") > 0);
    send(&mut ed, DiagramMessage::Pick(1));
    let picked: String = {
        let shape = &ed.shell.diagram.as_ref().unwrap().shape;
        let fret = |f: &Option<u8>| f.map_or("x".into(), |f| f.to_string());
        shape.frets.iter().rev().map(fret).collect()
    };
    assert_ne!(picked, "x32010");
    plain(&mut ed, KeyCode::Enter);
    assert!(ed.shell.diagram.is_none());
    assert_eq!(shown(&ed, &section, GUITAR), [picked.clone(), picked]);
    assert_eq!(shown(&ed, &section, UKE), ["0003", "0003"]);
    run(&mut ed, Cmd::Undo);
    assert_eq!(shown(&ed, &section, GUITAR), ["x32010", "x32010"]);

    // Click one for the second C only, on the ukulele.
    click_chord(&mut ed, &section, "s-ukulele", 1);
    run(&mut ed, Cmd::ChordDiagram);
    assert_eq!(ed.shell.diagram.as_ref().unwrap().instrument, UKE);
    for (string, fret) in [(3, 5), (2, 4), (1, 3), (0, 3)] {
        let now = ed.shell.diagram.as_ref().unwrap().shape.frets[string];
        if now != Some(fret) {
            send(&mut ed, DiagramMessage::Fret(string, fret));
        }
    }
    send(&mut ed, DiagramMessage::Barre(true));
    let draft = ed.shell.diagram.as_ref().unwrap();
    let barre = &draft.shape.barres[0];
    assert_eq!((barre.fret, barre.from, barre.to), (3, 1, 2));
    send(&mut ed, DiagramMessage::Everywhere(false));
    send(&mut ed, DiagramMessage::Save);
    assert!(ed.shell.diagram.is_none());
    assert_eq!(shown(&ed, &section, UKE), ["0003", "5433"]);
    assert_eq!(shown(&ed, &section, GUITAR), ["x32010", "x32010"]);
    round_trip(&mut ed, "diagrams.notare");

    // Escape changes nothing.
    let before = ed.doc.score().clone();
    run(&mut ed, Cmd::ChordDiagram);
    send(&mut ed, DiagramMessage::Nut(0));
    plain(&mut ed, KeyCode::Escape);
    assert!(ed.shell.diagram.is_none());
    assert_eq!(*ed.doc.score(), before);
}

/// Clicks on the fretboard: fingers, open and muted strings, and a barre
/// that goes away when it can't be played.
#[test]
fn the_fretboard_editor() {
    let (mut ed, section) = strummer();
    click_chord(&mut ed, &section, "s-ukulele", 0);
    run(&mut ed, Cmd::ChordDiagram);
    let frets = |ed: &Editor| ed.shell.diagram.as_ref().unwrap().shape.frets.clone();
    assert_eq!(frets(&ed), [Some(3), Some(0), Some(0), Some(0)]);
    send(&mut ed, DiagramMessage::Fret(0, 3));
    assert_eq!(frets(&ed)[0], Some(0), "a second click takes it off");
    send(&mut ed, DiagramMessage::Nut(0));
    assert_eq!(frets(&ed)[0], None);
    send(&mut ed, DiagramMessage::Nut(0));
    assert_eq!(frets(&ed)[0], Some(0));
    for string in 0..4 {
        send(&mut ed, DiagramMessage::Fret(string, 2));
    }
    send(&mut ed, DiagramMessage::Barre(true));
    let barres = |ed: &Editor| ed.shell.diagram.as_ref().unwrap().shape.barres.len();
    assert_eq!(barres(&ed), 1);
    send(&mut ed, DiagramMessage::Nut(1));
    assert_eq!(barres(&ed), 0, "an open string under it");
    send(&mut ed, DiagramMessage::Neck(-1));
    assert_eq!(ed.shell.diagram.as_ref().unwrap().first, 1);
    send(&mut ed, DiagramMessage::Neck(1));
    assert_eq!(ed.shell.diagram.as_ref().unwrap().first, 2);
    send(&mut ed, DiagramMessage::Instrument(GUITAR.into()));
    assert_eq!(frets(&ed).len(), 6);
    send(&mut ed, DiagramMessage::Cancel);
    // With no diagrams shown there is nothing to change.
    for on in [GUITAR, UKE] {
        let _ = ed.update(Message::Score(ScoreMessage::Diagrams(on.into(), false)));
    }
    assert!(!ed.can(Cmd::ChordDiagram));
}
