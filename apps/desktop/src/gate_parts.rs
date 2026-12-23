//! The gate for parts: one instrument read alone in Preview, with nothing but
//! Notare.

use notare_engine::edit::Document;
use notare_engine::input::{KeyCode, Profile};
use notare_engine::templates::Template;

use crate::app::{Editor, Message, Mode, PreviewMessage};
use crate::commands::Cmd;
use crate::gate::{editor, ink, keys};
use crate::painter::Palette;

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
