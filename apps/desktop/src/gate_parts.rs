//! The gate for parts: one instrument read alone in Preview, with nothing but
//! Notare.

use notare_engine::edit::Document;
use notare_engine::input::{Gallery, KeyCode, Marking, Profile, Range};
use notare_engine::templates::Template;

use crate::app::{CueMessage, Editor, Message, Mode, OverlayMessage, PreviewMessage, ScoreMessage};
use crate::board::Board;
use crate::commands::Cmd;
use crate::gate::{
    bar_point, begin, block_of_section, click_bar, click_board, editor, enter_text, ink, keys,
    letters, plain, round_trip, shift,
};
use crate::painter::Palette;
use crate::shell::ListKind;
use crate::surface::SurfaceEvent;
use notare_model::Fraction;

/// The score with a flute part that is mostly rests.
fn winter_roads() -> Editor {
    let text = include_str!("../../../fixtures/winter-roads.notare.json");
    let mut ed = editor(Template::Blank);
    ed.doc = Document::new(notare_model::load_str(text).unwrap().score);
    ed.board = Board::new(ed.doc.score(), &Default::default()).into();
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
    assert!(part_width(&mut ed) > 1.3 * joined);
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

/// The cues of a staff in the verse, as (source, bar, bars).
fn verse_cues(ed: &Editor, staff: &str) -> Vec<(String, f64, f64)> {
    let cues = ed.doc.score().sections[VERSE].staves[staff].cues.iter();
    cues.map(|c| (c.from.clone(), c.at.to_f64(), c.dur.to_f64()))
        .collect()
}

/// Selects bars of a staff in the verse, by where they start and end.
fn select(ed: &mut Editor, staff: &str, from: i64, to: i64) {
    ed.input.cursor.range = Some(Range {
        section: VERSE.into(),
        staves: vec![staff.into()],
        from: Fraction::new(from, 1),
        to: Fraction::new(to, 1),
    });
}

/// Winter Roads in Edit, with no cue in the verse.
fn without_cue(profile: Profile) -> Editor {
    let mut ed = winter_roads();
    let _ = ed.update(Message::Run(Cmd::KeyMap(profile)));
    let _ = ed.update(Message::Run(Cmd::EditMode));
    let _ = ed.remove_marking(VERSE, &cello_cue());
    assert_eq!(verse_cues(&ed, "s-fl"), []);
    ed
}

fn cello_cue() -> Marking {
    Marking::Cue("s-fl".into(), "cue1".into())
}

/// The left, right and middle of the cello's cue on the board.
fn cue_box(ed: &Editor) -> (f32, f32, f32) {
    let (bi, mark) = ed.mark_box(VERSE, &cello_cue()).expect("on the canvas");
    let block = &ed.board.blocks[bi];
    let y = (mark.top + mark.bottom) / 2.0;
    let (x, top) = block.strip_origin();
    (x + mark.left, x + mark.right, top + y)
}

#[test]
fn a_cue_is_added_with_the_keys_of_every_key_map() {
    let cue = [("s-vc".to_owned(), 3.0, 2.0)];
    for profile in Profile::ALL {
        let mut ed = without_cue(profile);
        match profile {
            // Copy what they hear, select their rests, Paste as Cue.
            Profile::Sibelius => {
                select(&mut ed, "s-vc", 3, 5);
                keys(&mut ed, KeyCode::Letter('c'), false, true, false);
                select(&mut ed, "s-fl", 3, 5);
                keys(&mut ed, KeyCode::Letter('v'), true, true, true);
            }
            // Select what they hear, and tick who gets it.
            Profile::FinaleSimple | Profile::FinaleLaptop => {
                select(&mut ed, "s-vc", 3, 5);
                assert!(ed.can(Cmd::AddCueNotes));
                let _ = ed.update(Message::Run(Cmd::AddCueNotes));
                let readers = &ed.shell.cues.as_ref().expect("the dialog is open").readers;
                let readers: Vec<_> = readers.iter().map(|r| (&*r.0.name, r.0.rests)).collect();
                assert_eq!(readers, [("Flute", true), ("Clarinet in Bb", false)]);
                let _ = ed.update(Message::Cues(CueMessage::Tick(0, true)));
                plain(&mut ed, KeyCode::Enter);
                assert_eq!(ed.shell.cues, None);
            }
            // Select their rests, and type who they hear.
            Profile::Dorico => {
                select(&mut ed, "s-fl", 3, 5);
                shift(&mut ed, 'u');
                enter_text(&mut ed, "Cello");
            }
        }
        assert_eq!(verse_cues(&ed, "s-fl"), cue, "{profile:?}: {}", ed.status);
        // One step to undo.
        let _ = ed.update(Message::Run(Cmd::Undo));
        assert_eq!(verse_cues(&ed, "s-fl"), []);
    }
}

#[test]
fn the_dialog_closes_without_a_change_and_needs_notes() {
    let mut ed = without_cue(Profile::FinaleSimple);
    select(&mut ed, "s-vc", 3, 5);
    let _ = ed.update(Message::Run(Cmd::AddCueNotes));
    let _ = ed.update(Message::Cues(CueMessage::Tick(0, true)));
    plain(&mut ed, KeyCode::Escape);
    assert_eq!(ed.shell.cues, None);
    assert_eq!(verse_cues(&ed, "s-fl"), []);
    // The flute's rests are no music to show.
    select(&mut ed, "s-fl", 3, 5);
    assert!(!ed.can(Cmd::AddCueNotes));
}

#[test]
fn the_label_of_a_cue_is_selected_resized_and_deleted() {
    let mut ed = winter_roads();
    let _ = ed.update(Message::Run(Cmd::EditMode));
    let bars = |ed: &Editor| {
        let cue = &verse_cues(ed, "s-fl")[0];
        (cue.1, cue.2)
    };
    let (left, _, y) = cue_box(&ed);
    click_board(&mut ed, left + 4.0, y, false);
    let selected = Some((VERSE.to_owned(), cello_cue()));
    assert_eq!(ed.selected_mark, selected);

    // Shift and an arrow move its end by a beat, with Ctrl by a bar.
    keys(&mut ed, KeyCode::Left, true, false, false);
    assert_eq!(bars(&ed), (3.0, 1.75));
    keys(&mut ed, KeyCode::Right, true, true, false);
    assert_eq!(bars(&ed), (3.0, 2.0));
    keys(&mut ed, KeyCode::Left, true, true, false);
    assert_eq!(bars(&ed), (3.0, 1.0));
    keys(&mut ed, KeyCode::Right, true, true, false);
    assert_eq!(ed.selected_mark, selected);

    // Either end can be dragged. It moves once, when it is let go.
    let drag = |ed: &mut Editor, x: f32, to: f32| {
        let (from, to) = (ed.camera.to_screen(x, y), ed.camera.to_screen(to, y));
        let send = |ed: &mut Editor, event| {
            let _ = ed.update(Message::Surface(event));
        };
        let at = |p: (f32, f32)| iced::Point::new(p.0, p.1);
        let button = iced::mouse::Button::Left;
        send(
            ed,
            SurfaceEvent::Pressed {
                at: at(from),
                button,
                modifiers: Default::default(),
            },
        );
        send(ed, SurfaceEvent::Moved { at: at(to) });
        assert_eq!(bars(ed), (3.0, 2.0), "not while it is held");
        send(ed, SurfaceEvent::Released { at: at(to), button });
    };
    let (left, right, _) = cue_box(&ed);
    let block = &ed.board.blocks[block_of_section(&ed, VERSE)];
    let (x, bars_at) = (
        block.strip_origin().0,
        &block.strip.as_ref().unwrap().map.bars,
    );
    let (third, fourth) = (x + bars_at[2].left, x + bars_at[3].right);
    drag(&mut ed, right - 0.3, fourth + 0.5);
    assert_eq!(bars(&ed), (3.0, 1.0));
    let _ = ed.update(Message::Run(Cmd::Undo));
    drag(&mut ed, left + 0.3, third + 0.5);
    assert_eq!(bars(&ed), (2.0, 3.0));
    let _ = ed.update(Message::Run(Cmd::Undo));

    // Return opens it to name another instrument, and Delete removes it.
    let _ = ed.reopen_marking(VERSE.into(), cello_cue());
    enter_text(&mut ed, "Clarinet in Bb");
    assert_eq!(verse_cues(&ed, "s-fl"), [("s-cl".to_owned(), 3.0, 2.0)]);
    ed.selected_mark = Some((VERSE.to_owned(), cello_cue()));
    plain(&mut ed, KeyCode::Delete);
    assert_eq!(verse_cues(&ed, "s-fl"), []);
}

/// Selects bars of a staff by clicking the first and Shift-clicking the last.
fn click_bars(ed: &mut Editor, block: usize, staff: usize, bars: (usize, usize)) {
    for (bar, shift) in [(bars.0, false), (bars.1, true)] {
        let (x, y) = bar_point(ed, block, staff, bar);
        click_board(ed, x, y, shift);
    }
}

/// The Phase 3.2 gate: a part with a cue, an instrument change and long
/// rests, from a blank score, with each key map's keys.
#[test]
fn a_part_with_a_cue_an_instrument_change_and_long_rests() {
    for profile in Profile::ALL {
        let mut ed = editor(Template::Blank);
        let run = |ed: &mut Editor, cmd| {
            let _ = ed.update(Message::Run(cmd));
        };
        run(&mut ed, Cmd::KeyMap(profile));
        for name in ["Flute", "Cello"] {
            let _ = ed.update(Message::Score(ScoreMessage::AddInstrument(name.into())));
        }
        let section = ed.selected_section().unwrap().to_owned();
        let block = block_of_section(&ed, &section);
        // Ten bars for the cello, and the flute comes in for the last four.
        for (staff, bar, music) in [(1, 0, "cgaefcfgac"), (0, 6, "dega")] {
            click_bar(&mut ed, block, staff, bar);
            begin(&mut ed, 7);
            letters(&mut ed, music);
            plain(&mut ed, KeyCode::Escape);
            plain(&mut ed, KeyCode::Escape);
        }
        // The last two bars are for piccolo.
        click_bars(&mut ed, block, 0, (8, 9));
        run(&mut ed, Cmd::ChangeInstrument);
        pick(&mut ed, "Piccolo");
        // The flute hears the cello for the two bars before it comes in.
        let (flute, cello) = ((0, (4, 5)), (1, (4, 5)));
        match profile {
            Profile::Sibelius => {
                click_bars(&mut ed, block, cello.0, cello.1);
                keys(&mut ed, KeyCode::Letter('c'), false, true, false);
                click_bars(&mut ed, block, flute.0, flute.1);
                keys(&mut ed, KeyCode::Letter('v'), true, true, true);
            }
            Profile::FinaleSimple | Profile::FinaleLaptop => {
                click_bars(&mut ed, block, cello.0, cello.1);
                run(&mut ed, Cmd::AddCueNotes);
                let _ = ed.update(Message::Cues(CueMessage::Tick(0, true)));
                let _ = ed.update(Message::Cues(CueMessage::Save));
            }
            Profile::Dorico => {
                click_bars(&mut ed, block, flute.0, flute.1);
                shift(&mut ed, 'u');
                enter_text(&mut ed, "Cello");
            }
        }

        let score = round_trip(&mut ed, "part.notare");
        let part = &score.sections[&section];
        let cues = &part.staves["s-flute"].cues;
        let cues: Vec<_> = cues.iter().map(|c| (&*c.from, c.at, c.dur)).collect();
        let bars = |n| Fraction::new(n, 1);
        assert_eq!(
            cues,
            [("s-cello", bars(4), bars(2))],
            "{profile:?}: {}",
            ed.status
        );

        // Read alone in Preview: four bars of rest, the cue under its name,
        // and the change of instrument.
        run(&mut ed, Cmd::PreviewMode);
        let _ = ed.update(Message::Preview(PreviewMessage::Target(Some(
            "i-flute".into(),
        ))));
        let preview = ed.preview_painter(Palette::new(ed.look())).unwrap();
        let texts = preview.list.items.iter().filter_map(|item| match item {
            notare_layout::Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        });
        let texts: Vec<_> = texts.collect();
        for name in ["Vc.", "Piccolo"] {
            assert!(texts.contains(&name), "{name}: {texts:?}");
        }
        assert!(ink(&preview, 900, 900, "gate-part") > 1000);
        // The number over them is the one figure 4 that goes with the option.
        let fours = |ed: &Editor| {
            let preview = ed.preview_painter(Palette::new(ed.look())).unwrap();
            let four = |item: &&notare_layout::Item| {
                matches!(
                    item,
                    notare_layout::Item::Glyph {
                        codepoint: 0xE084,
                        ..
                    }
                )
            };
            preview.list.items.iter().filter(four).count()
        };
        let joined = fours(&ed);
        run(&mut ed, Cmd::MultiBarRests);
        assert_eq!(joined, fours(&ed) + 1);
    }
}
