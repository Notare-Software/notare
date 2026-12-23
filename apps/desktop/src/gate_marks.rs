//! The gate for the markings added before Phase 3: one note of a chord chosen
//! with the mouse, tremolos, arpeggios and noteheads from the Keypad and the
//! ribbon, irregular bars, and sections without a name.

use notare_engine::input::{KeyCode, PadKey, PadLayout, Popover};
use notare_engine::templates::Template;
use notare_model::{ArpeggioKind, Articulation, Event, Fraction, Notehead, TremoloKind};

use crate::app::{Editor, InputMessage, Message, PopoverMessage, SectionMessage};
use crate::commands::Cmd;
use crate::gate::{
    block_of_section, board_painter, click_board, click_event, editor, enter_text, ink, keys,
    letters, notes, plain, round_trip,
};

fn run(ed: &mut Editor, cmd: Cmd) {
    let _ = ed.update(Message::Run(cmd));
}

/// Four quarters, the first a chord of three notes, with it selected.
fn a_chord() -> (Editor, String, Vec<String>) {
    let mut ed = editor(Template::LeadSheet);
    let section = ed.selected_section().unwrap().to_owned();
    run(&mut ed, Cmd::NoteInput);
    run(&mut ed, Cmd::Duration(2));
    letters(&mut ed, "cdef");
    run(&mut ed, Cmd::NoteInput);
    let ids = notes(ed.doc.score(), &section, "s-voice");
    let b = block_of_section(&ed, &section);
    click_event(&mut ed, b, &ids[0]);
    run(&mut ed, Cmd::NoteTools);
    enter_text(&mut ed, "3,5");
    assert_eq!(first(&ed, &section, &ids).notes.len(), 3);
    (ed, section, ids)
}

fn first<'a>(ed: &'a Editor, section: &str, ids: &[String]) -> &'a Event {
    event(ed, section, &ids[0])
}

fn event<'a>(ed: &'a Editor, section: &str, id: &str) -> &'a Event {
    let s = &ed.doc.score().sections[section];
    let (staff, v, i) = notare_engine::edit::find_event(s, id).expect("the event");
    &s.staves[&staff].voices[v][i]
}

/// Clicks one notehead.
fn click_note(ed: &mut Editor, section: &str, id: &str, note: usize) {
    let b = block_of_section(ed, section);
    let block = &ed.board.blocks[b];
    let (ox, oy) = block.strip_origin();
    let notes = &block.strip.as_ref().expect("expanded").map.notes;
    let n = notes
        .iter()
        .find(|n| n.event == id && n.note == note)
        .expect("the notehead");
    let (x, y) = ((n.left + n.right) / 2.0, (n.top + n.bottom) / 2.0);
    click_board(ed, ox + x, oy + y, false);
}

/// A click on a notehead chooses that note: marks go on it alone, Delete
/// takes it alone, and a second click has the whole chord again.
#[test]
fn one_note_of_a_chord_with_the_mouse() {
    let (mut ed, section, ids) = a_chord();
    click_note(&mut ed, &section, &ids[0], 1);
    let chosen = ed.marks().note.expect("the note is marked");
    assert_eq!((chosen.1.event.as_str(), chosen.1.note), (&*ids[0], 1));
    run(&mut ed, Cmd::GhostNote);
    run(&mut ed, Cmd::Fingering);
    enter_text(&mut ed, "3");
    let e = first(&ed, &section, &ids);
    let ghosts: Vec<bool> = e.notes.iter().map(|n| n.ghost).collect();
    assert_eq!(ghosts, [false, true, false]);
    assert_eq!(e.notes[1].fingering.as_deref(), Some("3"));
    assert_eq!(e.notes[0].fingering, None);
    assert!(ink(&board_painter(&ed), 1200, 900, "one-note") > 100);

    // The same notehead again: the whole chord, still selected.
    click_note(&mut ed, &section, &ids[0], 1);
    assert_eq!(ed.marks().note, None);
    assert_eq!(ed.marks().events.len(), 1);
    // The single note after it has no notes to choose from.
    click_note(&mut ed, &section, &ids[1], 0);
    assert_eq!(ed.marks().note, None);

    click_note(&mut ed, &section, &ids[0], 1);
    plain(&mut ed, KeyCode::Delete);
    let e = first(&ed, &section, &ids);
    assert_eq!(e.notes.len(), 2);
    assert!(e.notes.iter().all(|n| !n.ghost));
    assert_eq!(ed.marks().note, None);
}

/// F9 and F11 with their keys, and the same marks from the ribbon.
#[test]
fn tremolos_arpeggios_and_jazz_marks() {
    let (mut ed, section, ids) = a_chord();
    let pad = |ed: &mut Editor, d| plain(ed, KeyCode::Pad(PadKey::Digit(d)));
    plain(&mut ed, KeyCode::F(9));
    assert_eq!(ed.input.layout, PadLayout::Beams);
    pad(&mut ed, 3);
    let tremolo = |ed: &Editor| {
        let t = first(ed, &section, &ids).tremolo.as_ref();
        t.map(|t| (t.kind, t.strokes))
    };
    assert_eq!(tremolo(&ed), Some((TremoloKind::Single, Some(3))));
    run(&mut ed, Cmd::Tremolo(2));
    assert_eq!(tremolo(&ed), Some((TremoloKind::Single, Some(2))));
    plain(&mut ed, KeyCode::F(11));
    pad(&mut ed, 8);
    pad(&mut ed, 5);
    let e = first(&ed, &section, &ids);
    assert_eq!(e.arpeggio.as_ref().unwrap().kind, ArpeggioKind::Up);
    assert_eq!(e.articulations, [Articulation::Fall]);
    run(&mut ed, Cmd::Noteheads);
    assert!(ed.shell.list.is_some() || ed.text_entry.is_some());
    assert!(ink(&board_painter(&ed), 1200, 900, "marks") > 100);
    round_trip(&mut ed, "marks");
}

/// Shift+Alt+1 is a cross notehead, on the chosen note alone.
#[test]
fn notehead_keys() {
    let (mut ed, section, ids) = a_chord();
    click_note(&mut ed, &section, &ids[0], 0);
    keys(&mut ed, KeyCode::Digit(1), true, false, true);
    let e = first(&ed, &section, &ids);
    assert_eq!(e.notes[0].head, Some(Notehead::Cross));
    assert_eq!(e.notes[1].head, None);
}

/// Alt+B opens the popover; `3e` puts in a bar of three eighths.
#[test]
fn an_irregular_bar() {
    let (mut ed, section, _) = a_chord();
    let bars = |ed: &Editor| {
        let b = block_of_section(ed, &section);
        let map = &ed.board.blocks[b].strip.as_ref().unwrap().map;
        map.bars
            .iter()
            .map(|b| b.end - b.start)
            .collect::<Vec<Fraction>>()
    };
    let before = bars(&ed);
    keys(&mut ed, KeyCode::Letter('b'), false, false, true);
    assert_eq!(
        ed.text_entry.as_ref().map(|t| t.popover),
        Some(Popover::Bars)
    );
    enter_text(&mut ed, "3e");
    let mut after = before;
    after.insert(1, Fraction::new(3, 8));
    assert_eq!(bars(&ed), after);
}

/// A section can go without a name. The window calls it by its place, and
/// keys that are not major say so.
#[test]
fn a_section_without_a_name() {
    let (mut ed, section, _) = a_chord();
    let _ = ed.update(Message::Section(SectionMessage::Name(String::new())));
    let _ = ed.update(Message::Section(SectionMessage::SubmitName));
    assert_eq!(ed.doc.score().sections[&section].name, "");
    let block = |ed: &Editor| ed.board.blocks[block_of_section(ed, &section)].clone();
    assert_eq!(block(&ed).title, "Section 1");
    for (key, time, details) in [
        ("f#", "2+3/8", "F♯ minor · 2+3/8"),
        ("open", "C", "Open key · C"),
    ] {
        for (cmd, text) in [(Cmd::KeySignature, key), (Cmd::TimeSignature, time)] {
            let _ = ed.update(Message::Section(SectionMessage::SelectBlock(0)));
            ed.input.cursor.clear_selection();
            ed.input.cursor.caret = None;
            run(&mut ed, cmd);
            let _ = ed.update(Message::Popover(PopoverMessage::Input(text.into())));
            let _ = ed.update(Message::Popover(PopoverMessage::Submit));
        }
        let shown = block(&ed).details;
        assert!(shown.starts_with(details), "{shown}");
    }
    let _ = ed.update(Message::Input(InputMessage::KeypadLayout(PadLayout::Jazz)));
    assert!(ed.is_on(Cmd::PadLayout(11)));
}
