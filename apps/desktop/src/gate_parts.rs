//! The gate for parts: one instrument read alone in Preview, with nothing but
//! Notare.

use notare_engine::edit::Document;
use notare_engine::input::{Gallery, KeyCode, Marking, Profile, Range};
use notare_engine::templates::Template;

use crate::app::{Editor, Message, Mode, OverlayMessage, PreviewMessage};
use crate::commands::Cmd;
use crate::gate::{editor, ink, keys};
use crate::painter::Palette;
use crate::shell::ListKind;
use notare_model::Fraction;

/// The score with a flute part that is mostly rests.
fn winter_roads() -> Editor {
    let text = include_str!("../../../fixtures/winter-roads.notare.json");
    let mut ed = editor(Template::Blank);
    ed.doc = Document::new(notare_model::load_str(text).unwrap().score);
    ed
}

/// The width of the flute's part in Preview, in staff spaces.
fn part_width(ed: &mut Editor) -> f32 {
    let _ = ed.update(Message::Preview(PreviewMessage::Landscape(true)));
    let _ = ed.update(Message::Preview(PreviewMessage::Target(Some(
        "i-fl".into(),
    ))));
    let preview = ed.preview_painter(Palette::new(ed.look())).unwrap();
    preview.list.width
}

#[test]
fn long_rests_are_joined_in_preview_and_can_be_turned_off() {
    let mut ed = winter_roads();
    assert_eq!(ed.input.prefs.profile, Profile::Sibelius);
    let _ = ed.update(Message::Run(Cmd::PreviewMode));
    assert!(ed.is_on(Cmd::MultiBarRests));
    let joined = part_width(&mut ed);
    let preview = ed.preview_painter(Palette::new(ed.look())).unwrap();
    assert!(ink(&preview, 900, 900, "flute-part") > 1000);

    // Sibelius's own key turns them off and on again.
    keys(&mut ed, KeyCode::Letter('m'), true, true, false);
    assert!(!ed.is_on(Cmd::MultiBarRests));
    assert!(part_width(&mut ed) > 1.5 * joined);
    keys(&mut ed, KeyCode::Letter('m'), true, true, false);
    assert_eq!(part_width(&mut ed), joined);

    // From Edit the command goes to Preview, where its effect shows.
    let _ = ed.update(Message::Run(Cmd::EditMode));
    let _ = ed.update(Message::Run(Cmd::MultiBarRests));
    assert_eq!(ed.mode, Mode::Preview);
}

const VERSE: &str = "sec-verse";

/// The changes of instrument in the verse, as (bar, name).
fn verse_changes(ed: &Editor) -> Vec<(f64, String)> {
    let changes = ed.doc.score().sections[VERSE].instrument_changes.iter();
    changes.map(|c| (c.at.to_f64(), c.name.clone())).collect()
}

/// Selects the flute's sixth and seventh bar of the verse.
fn select_passage(ed: &mut Editor) {
    ed.input.cursor.range = Some(Range {
        section: VERSE.into(),
        staves: vec!["s-fl".into()],
        from: Fraction::new(5, 1),
        to: Fraction::new(7, 1),
    });
}

/// Picks an instrument from the open list.
fn pick(ed: &mut Editor, name: &str) {
    let list = ed.shell.list.as_ref().expect("the list is open");
    assert_eq!(list.kind, ListKind::Gallery(Gallery::InstrumentChange));
    let index = list.items.iter().position(|n| n == name).expect("listed");
    let _ = ed.update(Message::Overlay(OverlayMessage::ListPick(index)));
}

#[test]
fn a_passage_changes_instrument_in_every_key_map() {
    let after = [(5.0, "Piccolo".to_owned()), (7.0, "Flute".to_owned())];
    for profile in Profile::ALL {
        let mut ed = winter_roads();
        let _ = ed.update(Message::Run(Cmd::KeyMap(profile)));
        let _ = ed.update(Message::Run(Cmd::EditMode));
        select_passage(&mut ed);
        assert!(ed.can(Cmd::ChangeInstrument));
        if profile == Profile::Sibelius {
            keys(&mut ed, KeyCode::Letter('i'), true, true, true);
        } else {
            let _ = ed.update(Message::Run(Cmd::ChangeInstrument));
        }
        pick(&mut ed, "Piccolo");
        assert_eq!(verse_changes(&ed), after, "{profile:?}");
    }
}

#[test]
fn the_canvas_names_the_new_instrument_and_delete_takes_it_away() {
    let mut ed = winter_roads();
    select_passage(&mut ed);
    let _ = ed.update(Message::Run(Cmd::ChangeInstrument));
    pick(&mut ed, "Piccolo");
    let block = ed.board.blocks.iter().find(|b| b.section == VERSE).unwrap();
    let strip = block.strip.as_ref().unwrap();
    let marks: Vec<_> = strip
        .map
        .marks
        .iter()
        .map(crate::popovers::marking)
        .collect();
    for bar in [5, 7] {
        let marking = Marking::Instrument("s-fl".into(), Fraction::new(bar, 1));
        assert!(marks.contains(&marking), "bar {bar}");
    }
    // The name pinned to the window's edge follows it too.
    let x = |bar: usize| strip.map.bars[bar].left + 5.0;
    assert_eq!(strip.name_at("i-fl", x(0)), "Flute");
    assert_eq!(strip.name_at("i-fl", x(6)), "Piccolo");
    assert_eq!(strip.name_at("i-cl", x(6)), "Clarinet in Bb");

    let piccolo = Marking::Instrument("s-fl".into(), Fraction::new(5, 1));
    // Return opens the list again, and Delete removes the change with its end.
    let _ = ed.reopen_marking(VERSE.into(), piccolo.clone());
    assert!(ed.shell.list.is_some());
    let _ = ed.remove_marking(VERSE, &piccolo);
    assert_eq!(verse_changes(&ed), []);
}
