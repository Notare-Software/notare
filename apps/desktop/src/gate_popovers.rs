//! The Phase 2.8 gate: a choir score with only Dorico's keys, and a time
//! signature, key signature, clef, tempo and dynamic typed into popovers
//! opened from the ribbon, the Command palette and each key map's keys.

use iced::keyboard::Modifiers;
use notare_engine::input::{Action, KeyCode, KeyPress, Marking, Mods, Popover, Profile};
use notare_engine::templates::Template;
use notare_model::{Clef, Fraction, Step};

use crate::app::{
    Editor, FileMessage, InputMessage, Message, OverlayMessage, PopoverMessage, SectionMessage,
    WindowMessage, ZoomMessage,
};
use crate::commands::Cmd;
use crate::gate::{
    block_of_section, board_painter, click_bar, click_board, click_event, editor, enter_text, ink,
    keys, letters, notes, plain, round_trip, send, shift, type_text, voice,
};
use crate::shell::Tab;

fn symbol(ed: &mut Editor, c: char) {
    plain(ed, KeyCode::Symbol(c));
}

fn digit(ed: &mut Editor, d: u8) {
    plain(ed, KeyCode::Digit(d));
}

#[test]
fn a_four_part_choir_score_with_dorico_keys() {
    let mut ed = editor(Template::ChoirSatb);
    let _ = ed.update(Message::Input(InputMessage::Profile(Profile::Dorico)));
    let verse = ed.selected_section().unwrap().to_owned();
    let staves: Vec<String> = ed
        .doc
        .score()
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .collect();
    // The section's key, meter and tempo, before any notes.
    for (letter, text) in [('k', "G"), ('m', "3/4"), ('t', "Andante")] {
        shift(&mut ed, letter);
        enter_text(&mut ed, text);
    }
    // Return starts input at the caret; Down goes to the next part. Bar 1 is
    // three quarters, bar 2 a dotted half.
    let parts = ["g a b g", "d d d d", "b c d b", "g f g g"];
    for (i, part) in parts.iter().enumerate() {
        let b = block_of_section(&ed, &verse);
        click_bar(&mut ed, b, i, 0);
        plain(&mut ed, KeyCode::Enter);
        assert!(ed.input.active);
        digit(&mut ed, 6);
        if i == 0 {
            // A dynamic goes on the note about to be typed.
            shift(&mut ed, 'd');
            enter_text(&mut ed, "p");
            assert!(ed.input.active, "a popover does not stop input");
        }
        let (bar1, bar2) = part.split_at(5);
        letters(&mut ed, bar1);
        digit(&mut ed, 7);
        symbol(&mut ed, '.');
        letters(&mut ed, bar2);
        plain(&mut ed, KeyCode::Escape);
        assert!(!ed.input.active);
        let v = voice(ed.doc.score(), &verse, &staves[i], 0);
        let durs: Vec<_> = v
            .iter()
            .filter(|e| !e.notes.is_empty())
            .map(|e| e.dur)
            .collect();
        assert_eq!(
            durs,
            [(1, 4), (1, 4), (1, 4), (3, 4)].map(|(a, b)| Fraction::new(a, b)),
            "staff {i}"
        );
    }
    let soprano = notes(ed.doc.score(), &verse, &staves[0]);
    let s = &ed.doc.score().sections[&verse];
    assert_eq!(s.key.fifths, 1);
    assert_eq!((s.time.beats, s.time.beat_type), (3, 4));
    let p = s.texts.iter().find(|t| t.text == "p").unwrap();
    assert_eq!(p.event.as_ref(), Some(&soprano[0]));

    // A second voice in the alto.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 1, 0);
    shift(&mut ed, 'n');
    shift(&mut ed, 'v');
    digit(&mut ed, 6);
    letters(&mut ed, "b a g");
    plain(&mut ed, KeyCode::Escape);
    let v2 = voice(ed.doc.score(), &verse, &staves[1], 1);
    assert_eq!(v2.iter().filter(|e| !e.notes.is_empty()).count(), 3);

    // Lyrics, a fermata, a hairpin over the first bar, a Rehearsal Mark and
    // a clef.
    let b = block_of_section(&ed, &verse);
    click_event(&mut ed, b, &soprano[0]);
    shift(&mut ed, 'l');
    type_text(&mut ed, &["Now ", "the ", "day "]);
    enter_text(&mut ed, "is_over");
    let lyrics = &ed.doc.score().sections[&verse].lyrics;
    assert_eq!(lyrics.len(), 4);
    assert_eq!(lyrics[3].text, "is over");
    let b = block_of_section(&ed, &verse);
    click_event(&mut ed, b, &soprano[3]);
    shift(&mut ed, 'h');
    enter_text(&mut ed, "fermata");
    click_bar(&mut ed, b, 0, 0);
    shift(&mut ed, 'd');
    enter_text(&mut ed, "p<f");
    shift(&mut ed, 'a');
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 2, 0);
    shift(&mut ed, 'c');
    enter_text(&mut ed, "bass");
    let s = &ed.doc.score().sections[&verse];
    assert_eq!(
        s.lines
            .iter()
            .filter(|l| l.line_type == "hairpin.cresc")
            .count(),
        1
    );
    assert_eq!(s.rehearsal_marks[0].text, "A");
    let last = voice(ed.doc.score(), &verse, &staves[0], 0)
        .iter()
        .find(|e| e.id == soprano[3])
        .unwrap();
    assert_eq!(last.articulations, [notare_model::Articulation::Fermata]);

    let score = round_trip(&mut ed, "evening-hymn-dorico.notare.json");
    assert_eq!(score.instruments.len(), 4);
    let _ = ed.update(Message::Zoom(ZoomMessage::FitWidth));
    assert!(ink(&board_painter(&ed), 1200, 900, "choir-dorico-board") > 3000);
}

/// How a test opens a popover.
#[derive(Debug, Clone, Copy)]
enum From {
    Ribbon,
    Palette,
    Key(KeyPress),
}

fn open(ed: &mut Editor, from: From, cmd: Cmd) {
    let _ = match from {
        From::Ribbon => {
            let tab = crate::ribbon::tab_of(cmd).unwrap_or_else(|| panic!("{cmd:?} on the ribbon"));
            let _ = ed.update(Message::Window(WindowMessage::RibbonTab(tab)));
            ed.update(Message::Run(cmd))
        }
        From::Palette => {
            let _ = ed.update(Message::Run(Cmd::Palette));
            let _ = ed.update(Message::Overlay(OverlayMessage::PaletteQuery(cmd.name())));
            assert_eq!(
                crate::overlays::palette_matches(ed).first(),
                Some(&cmd),
                "{}",
                cmd.name()
            );
            ed.update(Message::Overlay(OverlayMessage::PaletteSubmit))
        }
        From::Key(key) => ed.update(Message::Key(key)),
    };
}

/// A key map's keys for the five popovers, if it has them.
fn popover_keys(profile: Profile) -> [Option<KeyPress>; 5] {
    let key = |c, shift, command, alt| {
        Some(KeyPress::with(
            KeyCode::Letter(c),
            Mods {
                shift,
                command,
                alt,
            },
        ))
    };
    match profile {
        Profile::Sibelius => [
            key('t', false, false, false),
            key('k', false, false, false),
            key('q', false, false, false),
            key('t', false, true, true),
            key('e', false, true, false),
        ],
        Profile::FinaleSimple | Profile::FinaleLaptop => [
            key('t', false, false, true),
            key('k', false, false, true),
            key('c', false, false, true),
            None,
            key('x', false, false, false),
        ],
        Profile::Dorico => ['m', 'k', 'c', 't', 'd'].map(|c| key(c, true, false, false)),
    }
}

#[test]
fn five_popovers_from_everywhere_in_every_key_map() {
    let entries = [
        (Cmd::TimeSignature, Popover::Time, "3/4"),
        (Cmd::KeySignature, Popover::Key, "Eb"),
        (Cmd::Clef, Popover::Clef, "bass"),
        (Cmd::Tempo, Popover::Tempo, "Allegro q=120"),
        (Cmd::Dynamic, Popover::Dynamics, "mf"),
    ];
    for profile in Profile::ALL {
        let own = popover_keys(profile);
        for how in 0..3 {
            let mut ed = editor(Template::LeadSheet);
            let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
            // A note to mark.
            let _ = ed.update(Message::Input(InputMessage::Toggle));
            let _ = ed.update(Message::Run(Cmd::Duration(2)));
            letters(&mut ed, "c");
            plain(&mut ed, KeyCode::Escape);
            let section = ed.selected_section().unwrap().to_owned();
            let ids = notes(ed.doc.score(), &section, "s-voice");
            let b = block_of_section(&ed, &section);
            click_event(&mut ed, b, &ids[0]);
            for (i, (cmd, popover, text)) in entries.into_iter().enumerate() {
                let from = match (how, own[i]) {
                    (0, _) => From::Ribbon,
                    (1, _) => From::Palette,
                    (_, Some(key)) => From::Key(key),
                    // No key in this key map: the menu runs the command.
                    (_, None) => {
                        assert_eq!(cmd.shortcut(profile), None);
                        From::Ribbon
                    }
                };
                open(&mut ed, from, cmd);
                assert_eq!(
                    ed.text_entry.as_ref().map(|t| t.popover),
                    Some(popover),
                    "{profile:?} {from:?}: {}",
                    ed.status
                );
                assert!(ed.popover_anchor().is_some());
                enter_text(&mut ed, text);
                assert!(ed.text_entry.is_none());
            }
            let s = &ed.doc.score().sections[&section];
            let what = format!("{profile:?} {how}");
            assert_eq!(
                (s.time.beats, s.time.beat_type, s.key.fifths),
                (3, 4, -3),
                "{what}"
            );
            assert_eq!(
                s.staves["s-voice"]
                    .clef_changes
                    .first()
                    .map(|c| (c.at, c.clef)),
                Some((Fraction::ZERO, Clef::Bass)),
                "{what}"
            );
            assert_eq!(s.tempo.as_ref().unwrap().bpm, 120.0, "{what}");
            assert_eq!(s.texts[0].text, "mf", "{what}");
        }
    }
}

/// Every popover a key or a button opens is on the ribbon.
#[test]
fn every_popover_is_on_the_ribbon() {
    let on_ribbon: Vec<Popover> = Tab::ALL
        .into_iter()
        .flat_map(crate::ribbon::commands)
        .filter_map(|c| match c.action() {
            Some(Action::Popover(popover)) => Some(popover),
            _ => None,
        })
        .collect();
    for popover in Popover::ALL {
        assert!(on_ribbon.contains(&popover), "{popover:?}");
    }
    assert!(crate::ribbon::tab_of(Cmd::ForceDuration).is_some());
}

/// A lead sheet with quarter notes C D E F, in Dorico's keys.
fn four_notes(profile: Profile) -> (Editor, String, Vec<String>) {
    let mut ed = editor(Template::LeadSheet);
    let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
    let _ = ed.update(Message::Input(InputMessage::Toggle));
    let _ = ed.update(Message::Run(Cmd::Duration(2)));
    letters(&mut ed, "c d e f");
    plain(&mut ed, KeyCode::Escape);
    let section = ed.selected_section().unwrap().to_owned();
    let ids = notes(ed.doc.score(), &section, "s-voice");
    assert_eq!(ids.len(), 4);
    let b = block_of_section(&ed, &section);
    click_event(&mut ed, b, &ids[0]);
    (ed, section, ids)
}

#[test]
fn a_mistake_stays_in_the_field_with_the_reason() {
    let (mut ed, section, _) = four_notes(Profile::Sibelius);
    let before = ed.doc.score().clone();
    for (cmd, text) in [
        (Cmd::TimeSignature, "3"),
        (Cmd::TimeSignature, "2+x/8"),
        (Cmd::KeySignature, "H"),
        (Cmd::KeySignature, "opened"),
        (Cmd::Clef, "banjo"),
        (Cmd::Barline, "2w3"),
        (Cmd::Ornaments, "turn"),
        (Cmd::Fingering, "thumb?"),
        (Cmd::Tremolos, "//////"),
        (Cmd::ChordSymbol, "hello"),
    ] {
        let _ = ed.update(Message::Run(cmd));
        let _ = ed.update(Message::Popover(PopoverMessage::Input(text.into())));
        let _ = ed.update(Message::Popover(PopoverMessage::Submit));
        let entry = ed.text_entry.as_ref().expect("still open");
        assert!(entry.error.is_some(), "{text}");
        assert_eq!(entry.value, text);
        assert_eq!(ed.doc.score(), &before);
        // Typing again clears the message; Esc closes and changes nothing.
        let _ = ed.update(Message::Popover(PopoverMessage::Input(format!("{text}x"))));
        assert!(ed.text_entry.as_ref().unwrap().error.is_none());
        let _ = ed.update(Message::Overlay(OverlayMessage::FieldEscape));
        assert!(ed.text_entry.is_none());
    }
    assert!(ed.doc.score().sections[&section].chord_symbols.is_empty());
}

#[test]
fn the_list_under_the_field() {
    let (mut ed, section, _) = four_notes(Profile::FinaleSimple);
    let _ = ed.update(Message::Run(Cmd::TimeSignature));
    // Down shows what each row types; Return enters it.
    plain(&mut ed, KeyCode::Down);
    plain(&mut ed, KeyCode::Down);
    assert_eq!(ed.text_entry.as_ref().unwrap().value, "3/4");
    plain(&mut ed, KeyCode::Up);
    plain(&mut ed, KeyCode::Up);
    let choices = Popover::Time.choices();
    let last = choices.last().unwrap();
    assert_eq!(ed.text_entry.as_ref().unwrap().value, last.0);
    plain(&mut ed, KeyCode::Enter);
    let t = &ed.doc.score().sections[&section].time;
    assert_eq!(notare_engine::input::time_text(**t), last.0);
    assert_eq!((t.beats, t.beat_type), (7, 8));
}

/// Every row of every list can be entered.
#[test]
fn every_choice_is_an_entry() {
    for popover in Popover::ALL {
        for (text, name) in popover.choices() {
            let (mut ed, _, _) = four_notes(Profile::Dorico);
            let _ = ed.open_popover(popover);
            let _ = ed.update(Message::Popover(PopoverMessage::Input(text.clone())));
            let _ = ed.update(Message::Popover(PopoverMessage::Submit));
            let left = ed.text_entry.map(|t| t.error);
            assert_eq!(left, None, "{popover:?}: {text} ({name})");
        }
    }
}

#[test]
fn chord_symbols_move_by_note_beat_and_bar() {
    let (mut ed, section, _) = four_notes(Profile::Dorico);
    let at = |ed: &Editor| {
        ed.doc.score().sections[&section]
            .chord_symbols
            .iter()
            .map(|c| c.at)
            .collect::<Vec<_>>()
    };
    let q = |n| Fraction::new(n, 4);
    shift(&mut ed, 'q');
    type_text(&mut ed, &["C ", "G "]);
    // Shift+Space goes back, and what is typed there takes the old one's place.
    let _ = ed.update(Message::Window(WindowMessage::Modifiers(Modifiers::SHIFT)));
    type_text(&mut ed, &[" "]);
    let _ = ed.update(Message::Window(
        WindowMessage::Modifiers(Modifiers::empty()),
    ));
    type_text(&mut ed, &["F "]);
    assert_eq!(at(&ed), [q(0), q(1)]);
    // Tab goes to the next bar; Space then goes beat by beat, as Dorico does
    // where there are no notes.
    let _ = ed.update(Message::Popover(PopoverMessage::Input("Am".into())));
    plain(&mut ed, KeyCode::Tab);
    type_text(&mut ed, &["D ", "E"]);
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert_eq!(at(&ed), [q(0), q(1), q(2), q(4), q(5)]);
    // Sibelius and Finale stop at every note and rest, and in an empty bar at
    // the first beat and the middle one.
    for profile in [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
    ] {
        let (mut ed, _, _) = four_notes(profile);
        let _ = ed.update(Message::Run(Cmd::ChordSymbol));
        type_text(&mut ed, &["c ", "f ", " ", "c#m7 ", "gm ", "bb ", "f/a "]);
        // Tab skips the rest of a bar.
        let _ = ed.update(Message::Popover(PopoverMessage::Input("eb".into())));
        plain(&mut ed, KeyCode::Tab);
        let _ = ed.update(Message::Popover(PopoverMessage::Input("d".into())));
        let _ = ed.update(Message::Popover(PopoverMessage::Submit));
        assert!(ed.text_entry.is_none());
        assert_eq!(
            at(&ed),
            [q(0), q(1), q(3), q(4), q(6), q(8), q(10), q(12)],
            "{profile:?}"
        );
        let roots: Vec<_> = ed.doc.score().sections[&section]
            .chord_symbols
            .iter()
            .map(notare_engine::edit::chord_text)
            .collect();
        assert_eq!(roots, ["C", "F", "C#m7", "Gm", "Bb", "F/A", "Eb", "D"]);
        // After the last stop it closes.
        let _ = ed.update(Message::Run(Cmd::ChordSymbol));
        type_text(&mut ed, &[" ", " "]);
        assert!(ed.text_entry.is_none(), "{profile:?}");
    }
}

/// Keys typed before the field is drawn again arrive on top of what it held;
/// the same letters typed afterwards are new.
#[test]
fn chord_symbols_typed_quickly_after_moving_on() {
    let (mut ed, section, _) = four_notes(Profile::Sibelius);
    let _ = ed.update(Message::Run(Cmd::ChordSymbol));
    let input = |ed: &mut Editor, text: &str| {
        let _ = ed.update(Message::Popover(PopoverMessage::Input(text.into())));
    };
    input(&mut ed, "c ");
    input(&mut ed, "c g");
    plain(&mut ed, KeyCode::Tab);
    input(&mut ed, "c gf");
    plain(&mut ed, KeyCode::Tab);
    for text in ["f", "fm"] {
        input(&mut ed, text);
    }
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let chords: Vec<_> = ed.doc.score().sections[&section]
        .chord_symbols
        .iter()
        .map(notare_engine::edit::chord_text)
        .collect();
    assert_eq!(chords, ["C", "G", "F", "Fm"]);
}

#[test]
fn chord_symbols_stop_at_rests_and_start_from_a_selected_bar() {
    let (mut ed, section, _) = four_notes(Profile::Sibelius);
    let b = block_of_section(&ed, &section);
    // Bar 2 becomes a quarter rest, a note and the rests after it.
    click_bar(&mut ed, b, 0, 1);
    let _ = ed.update(Message::Run(Cmd::Duration(2)));
    let _ = ed.update(Message::Run(Cmd::Rest));
    letters(&mut ed, "g");
    plain(&mut ed, KeyCode::Escape);
    click_bar(&mut ed, b, 0, 1);
    let _ = ed.update(Message::Run(Cmd::ChordSymbol));
    type_text(&mut ed, &["c ", "d ", "e ", "f"]);
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let at: Vec<_> = ed.doc.score().sections[&section]
        .chord_symbols
        .iter()
        .map(|c| c.at)
        .collect();
    assert_eq!(at, [4, 5, 6, 8].map(|n| Fraction::new(n, 4)));
}

/// A duration on the Keypad with an empty bar selected starts note input on
/// its first beat, with a rest of that value there.
#[test]
fn a_keypad_duration_on_an_empty_bar_starts_note_input() {
    for profile in Profile::ALL {
        // By clicking its whole rest, or the bar.
        for whole_rest in [true, false] {
            let (mut ed, section, ids) = four_notes(profile);
            let b = block_of_section(&ed, &section);
            if whole_rest {
                click_event(&mut ed, b, &ids[3]);
                plain(&mut ed, KeyCode::Right);
                assert!(
                    ed.input
                        .cursor
                        .selected
                        .as_ref()
                        .unwrap()
                        .1
                        .starts_with("gap:")
                );
            } else {
                click_bar(&mut ed, b, 0, 1);
                assert!(ed.input.cursor.range.is_some());
            }
            let before = ed.doc.score().clone();
            let _ = ed.update(Message::Run(Cmd::Duration(2)));
            assert!(ed.input.active, "{profile:?}");
            let caret = ed.input.cursor.caret.clone().unwrap();
            assert_eq!(caret.at, Fraction::new(1, 1));
            assert_eq!(caret.loc.staff, "s-voice");
            let bar2 = |ed: &Editor| {
                voice(ed.doc.score(), &section, "s-voice", 0)
                    .iter()
                    .filter(|e| e.at >= Fraction::new(1, 1))
                    .map(|e| (e.at, e.dur, e.notes.len()))
                    .collect::<Vec<_>>()
            };
            let quarter = Fraction::new(1, 4);
            assert_eq!(bar2(&ed)[0], (Fraction::new(1, 1), quarter, 0));
            // The next letter goes on beat 1. The rest was one undo step.
            letters(&mut ed, "g");
            assert_eq!(bar2(&ed)[0], (Fraction::new(1, 1), quarter, 1));
            let _ = ed.update(Message::Run(Cmd::Undo));
            let _ = ed.update(Message::Run(Cmd::Undo));
            assert_eq!(*ed.doc.score(), before, "{profile:?}");
        }
        // A whole note's value leaves the whole rest and starts input.
        let (mut ed, section, _) = four_notes(profile);
        let b = block_of_section(&ed, &section);
        click_bar(&mut ed, b, 0, 1);
        let before = ed.doc.score().clone();
        let _ = ed.update(Message::Run(Cmd::Duration(0)));
        assert!(ed.input.active);
        assert_eq!(*ed.doc.score(), before);
        // With notes selected it still changes their value.
        let (mut ed, section, _) = four_notes(profile);
        let _ = ed.update(Message::Run(Cmd::Duration(3)));
        assert!(!ed.input.active, "{profile:?}");
        let first = &voice(ed.doc.score(), &section, "s-voice", 0)[0];
        assert_eq!(first.dur, Fraction::new(1, 8));
    }
    // Sibelius's own keypad key does the same.
    let (mut ed, section, _) = four_notes(Profile::Sibelius);
    let b = block_of_section(&ed, &section);
    click_bar(&mut ed, b, 0, 1);
    plain(
        &mut ed,
        KeyCode::Pad(notare_engine::input::PadKey::Digit(4)),
    );
    assert!(ed.input.active);
}

/// Clicks the middle of a marking.
fn click_mark(ed: &mut Editor, section: &str, what: &Marking) {
    let (b, m) = ed.mark_box(section, what).expect("drawn");
    let (ox, oy) = ed.board.blocks[b].strip_origin();
    let (x, y) = (ox + (m.left + m.right) / 2.0, oy + (m.top + m.bottom) / 2.0);
    click_board(ed, x, y, false);
}

#[test]
fn markings_open_again() {
    for profile in Profile::ALL {
        let (mut ed, section, _) = four_notes(profile);
        let _ = ed.update(Message::Run(Cmd::Dynamic));
        enter_text(&mut ed, "p");
        let _ = ed.update(Message::Run(Cmd::Tempo));
        enter_text(&mut ed, "Adagio q=60");
        let text = Marking::Text(ed.doc.score().sections[&section].texts[0].id.clone());
        let tempo = Marking::Tempo(Fraction::ZERO);
        for (what, was, becomes) in [
            (&text, "p", "ff"),
            (&tempo, "Adagio q=60", "Presto q=180"),
            (&Marking::Time(Fraction::ZERO), "4/4", "2/4"),
        ] {
            click_mark(&mut ed, &section, what);
            assert!(ed.selected_mark.is_some(), "{what:?}");
            if profile == Profile::Dorico {
                plain(&mut ed, KeyCode::Enter);
            } else {
                click_mark(&mut ed, &section, what);
            }
            let entry = ed.text_entry.as_ref().expect("open again");
            assert_eq!(entry.value, was, "{profile:?}");
            enter_text(&mut ed, becomes);
        }
        let s = &ed.doc.score().sections[&section];
        assert_eq!(s.texts.len(), 1);
        assert_eq!(s.texts[0].text, "ff");
        assert_eq!(s.tempo.as_ref().unwrap().bpm, 180.0);
        assert_eq!(s.time.beats, 2);
        // Delete removes a selected marking.
        let text = Marking::Text(s.texts[0].id.clone());
        click_mark(&mut ed, &section, &text);
        plain(&mut ed, KeyCode::Delete);
        let s = &ed.doc.score().sections[&section];
        assert!(s.texts.is_empty(), "{profile:?}");
        assert_eq!(notes(ed.doc.score(), &section, "s-voice").len(), 4);
    }
}

#[test]
fn alt_return_marks_one_staff_of_the_instrument() {
    let score = |alt: bool| {
        let mut ed = editor(Template::VoiceAndPiano);
        let _ = ed.update(Message::Input(InputMessage::Profile(Profile::Dorico)));
        let section = ed.selected_section().unwrap().to_owned();
        for staff in [1, 2] {
            let b = block_of_section(&ed, &section);
            click_bar(&mut ed, b, staff, 0);
            plain(&mut ed, KeyCode::Enter);
            letters(&mut ed, "c");
            plain(&mut ed, KeyCode::Escape);
        }
        let b = block_of_section(&ed, &section);
        click_bar(&mut ed, b, 1, 0);
        shift(&mut ed, 'h');
        if alt {
            let _ = ed.update(Message::Window(WindowMessage::Modifiers(Modifiers::ALT)));
        }
        enter_text(&mut ed, "fermata");
        ed.doc.score().sections[&section]
            .staves
            .values()
            .flat_map(|c| c.voices.iter().flatten())
            .filter(|e| !e.articulations.is_empty())
            .count()
    };
    assert_eq!((score(false), score(true)), (2, 1));
}

/// Force Duration works the same in every key map, and is remembered.
#[test]
fn force_duration_in_every_key_map() {
    for profile in Profile::ALL {
        let mut ed = editor(Template::LeadSheet);
        let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
        assert!(!ed.is_on(Cmd::ForceDuration), "off to begin with");
        let key = KeyPress::with(
            KeyCode::Letter('o'),
            Mods {
                shift: matches!(profile, Profile::FinaleSimple | Profile::FinaleLaptop),
                ..Default::default()
            },
        );
        let written = |ed: &mut Editor| {
            let section = ed.selected_section().unwrap().to_owned();
            let _ = ed.update(Message::Section(SectionMessage::SelectBlock(0)));
            let _ = ed.update(Message::Run(Cmd::SelectAll));
            plain(ed, KeyCode::Delete);
            let b = block_of_section(ed, &section);
            click_bar(ed, b, 0, 0);
            // A quarter, then a half on beat 2.
            let _ = ed.update(Message::Input(InputMessage::Toggle));
            let _ = ed.update(Message::Run(Cmd::Duration(2)));
            letters(ed, "c");
            let _ = ed.update(Message::Run(Cmd::Duration(1)));
            letters(ed, "d");
            plain(ed, KeyCode::Escape);
            notes(ed.doc.score(), &section, "s-voice").len()
        };
        assert_eq!(written(&mut ed), 3, "{profile:?}: split over beat 3");
        send(&mut ed, key);
        assert!(ed.prefs.force_duration, "{profile:?}: saved");
        assert!(ed.status.contains("Force Duration on"));
        assert_eq!(written(&mut ed), 2, "{profile:?}");
        let _ = ed.update(Message::Run(Cmd::ForceDuration));
        assert!(!ed.prefs.force_duration);
        // A new score keeps the setting.
        send(&mut ed, key);
        let _ = ed.update(Message::File(FileMessage::New(Template::LeadSheet)));
        assert!(ed.doc.force_duration);
    }
}

/// The Re-input pitches button retypes pitches over the rhythm in every key
/// map, starting at the selected note.
#[test]
fn re_input_pitches_from_the_ribbon() {
    for profile in Profile::ALL {
        let mut ed = editor(Template::LeadSheet);
        let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
        let section = ed.selected_section().unwrap().to_owned();
        let b = block_of_section(&ed, &section);
        click_bar(&mut ed, b, 0, 0);
        // A half note, then two quarters.
        let _ = ed.update(Message::Input(InputMessage::Toggle));
        for (duration, letter) in [(1, "c"), (2, "d"), (2, "e")] {
            let _ = ed.update(Message::Run(Cmd::Duration(duration)));
            letters(&mut ed, letter);
        }
        plain(&mut ed, KeyCode::Escape);
        let written = |ed: &Editor| {
            let score = ed.doc.score();
            let events = &score.sections[&section].staves["s-voice"].voices[0];
            events
                .iter()
                .filter(|e| !e.notes.is_empty())
                .map(|e| (e.id.clone(), e.notes[0].pitch().unwrap().step, e.dur))
                .collect::<Vec<_>>()
        };
        let before = written(&ed);
        assert_eq!(before.len(), 3, "{profile:?}");

        ed.input.cursor.selected = Some((section.clone(), before[0].0.clone()));
        let _ = ed.update(Message::Run(Cmd::ReinputPitches));
        assert!(ed.is_on(Cmd::ReinputPitches), "{profile:?}: on");
        assert!(ed.input.active, "{profile:?}: ready to type");
        letters(&mut ed, "gab");
        let after = written(&ed);
        let steps: Vec<_> = after.iter().map(|e| e.1).collect();
        assert_eq!(steps, [Step::G, Step::A, Step::B], "{profile:?}");
        let durations = |notes: &[(String, Step, Fraction)]| -> Vec<Fraction> {
            notes.iter().map(|e| e.2).collect()
        };
        assert_eq!(durations(&after), durations(&before), "{profile:?}");

        // The button turns it off again. Dorico ends it with the last note.
        if ed.is_on(Cmd::ReinputPitches) {
            let _ = ed.update(Message::Run(Cmd::ReinputPitches));
        }
        assert!(!ed.is_on(Cmd::ReinputPitches), "{profile:?}: off");
    }
}

/// Dorico's window keys, the caret's shapes and the status bar.
#[test]
fn dorico_window_keys_and_caret() {
    let mut ed = editor(Template::LeadSheet);
    let _ = ed.update(Message::Input(InputMessage::Profile(Profile::Dorico)));
    plain(&mut ed, KeyCode::Letter('j'));
    assert!(ed.shell.palette.is_some());
    plain(&mut ed, KeyCode::Escape);
    let left = ed.prefs.arrangement_panel;
    keys(&mut ed, KeyCode::Digit(7), false, true, false);
    assert_ne!(ed.prefs.arrangement_panel, left);
    keys(&mut ed, KeyCode::Digit(0), false, true, false);
    assert!(!ed.prefs.inspector_panel && !ed.prefs.arrangement_panel);
    // Shift+F and Shift+R open their popovers.
    for (c, popover) in [('f', Popover::Fingerings), ('r', Popover::Tremolos)] {
        shift(&mut ed, c);
        assert_eq!(ed.text_entry.as_ref().map(|t| t.popover), Some(popover));
        let _ = ed.update(Message::Overlay(OverlayMessage::FieldEscape));
    }
    // A double-click on a staff starts input there.
    let section = ed.selected_section().unwrap().to_owned();
    let b = block_of_section(&ed, &section);
    click_bar(&mut ed, b, 0, 0);
    click_bar(&mut ed, b, 0, 0);
    assert!(ed.input.active);
    let usual = ed.marks().caret_shape;
    assert_eq!(usual, crate::painter::CaretShape::default());
    for c in ['i', 'q', 'l', 'o'] {
        plain(&mut ed, KeyCode::Letter(c));
    }
    symbol(&mut ed, ',');
    symbol(&mut ed, '/');
    let shape = ed.marks().caret_shape;
    assert!(shape.insert && shape.chord && shape.locked && shape.forced && shape.rest);
    assert!(shape.grace);
    let state = crate::ui::input_state(&ed);
    for word in [
        "Insert (voice)",
        "Chord",
        "Lock duration",
        "Rests",
        "Force Duration",
    ] {
        assert!(state.contains(word), "{state}");
    }
    assert!(ink(&board_painter(&ed), 1200, 900, "dorico-caret") > 100);
}

/// A whole rest in an empty bar can be clicked and reached with the arrows
/// like any other, and is stored only when something is done to it.
#[test]
fn rests_in_empty_bars_are_selected_like_any_other() {
    for profile in Profile::ALL {
        let mut ed = editor(Template::LeadSheet);
        let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
        let section = ed.selected_section().unwrap().to_owned();
        let b = block_of_section(&ed, &section);
        let before = ed.doc.score().clone();
        let rests: Vec<_> = {
            let block = &ed.board.blocks[b];
            let events = &block.strip.as_ref().unwrap().map.events;
            events
                .iter()
                .filter(|e| e.staff == "s-voice")
                .collect::<Vec<_>>()
        }
        .into_iter()
        .cloned()
        .collect();
        assert_eq!(rests.len(), 4, "one in each bar");
        // Click the second bar's rest.
        let click = |ed: &mut Editor, i: usize| {
            let (ox, oy) = ed.board.blocks[b].strip_origin();
            let e = &rests[i];
            let (x, y) = ed
                .camera
                .to_screen(ox + e.x + e.width / 2.0, oy + (e.top + e.bottom) / 2.0);
            ed.click(iced::Point::new(x, y), false);
        };
        let at = |ed: &Editor| {
            let marks = ed.marks();
            assert_eq!(marks.events.len(), 1, "{profile:?}");
            let id = marks.events[0].1.id.clone();
            rests.iter().position(|r| r.id == id).expect("a rest")
        };
        click(&mut ed, 1);
        assert_eq!(at(&ed), 1);
        assert!(ed.input.cursor.range.is_none());
        // Right stops in every bar, and Left comes back.
        for want in [2, 3, 3] {
            plain(&mut ed, KeyCode::Right);
            assert_eq!(at(&ed), want, "{profile:?}");
        }
        for want in [2, 1, 0, 0] {
            plain(&mut ed, KeyCode::Left);
            assert_eq!(at(&ed), want, "{profile:?}");
        }
        assert_eq!(*ed.doc.score(), before, "selecting changes nothing");
        assert!(ed.doc.undo_label().is_none() && !ed.doc.is_dirty());
        // A fermata goes on the rest, and one Undo takes both away.
        click(&mut ed, 1);
        let _ = ed.update(Message::Run(Cmd::Fermata));
        assert_ne!(*ed.doc.score(), before);
        assert!(notare_model::validate(ed.doc.score()).is_empty());
        let _ = ed.update(Message::Input(InputMessage::Undo));
        assert_eq!(*ed.doc.score(), before, "{profile:?}");
        // Delete leaves the empty bar as it was.
        click(&mut ed, 1);
        plain(&mut ed, KeyCode::Delete);
        assert_eq!(*ed.doc.score(), before, "{profile:?}");
        // Delete bars from the right-click menu.
        click(&mut ed, 1);
        assert!(
            ed.context_commands(false, true)
                .contains(&Some(Cmd::DeleteBars))
        );
        let _ = ed.update(Message::Run(Cmd::DeleteBars));
        let s = &ed.doc.score().sections[&section];
        assert_eq!(notare_engine::bars::section_bars(s).len(), 3);
    }
}

/// A middle bar's right-click menu deletes it, and a click on empty canvas
/// clears the selection.
#[test]
fn bar_menu_and_a_click_on_empty_canvas() {
    let mut ed = editor(Template::LeadSheet);
    let section = ed.selected_section().unwrap().to_owned();
    let b = block_of_section(&ed, &section);
    click_bar(&mut ed, b, 0, 1);
    assert!(ed.input.cursor.range.is_some());
    assert!(ed.can(Cmd::DeleteBars));
    assert!(
        ed.context_commands(false, false)
            .contains(&Some(Cmd::DeleteBars))
    );
    ed.click(iced::Point::new(-5000.0, -5000.0), false);
    assert!(ed.input.cursor.range.is_none() && ed.input.cursor.selected.is_none());
}

/// During note input the caret shows and the selected note does not.
#[test]
fn only_the_caret_shows_during_note_input() {
    let (mut ed, _, _) = four_notes(Profile::Sibelius);
    assert_eq!(ed.marks().events.len(), 1);
    let _ = ed.update(Message::Input(InputMessage::Toggle));
    let marks = ed.marks();
    assert!(marks.events.is_empty() && marks.caret.is_some());
    assert!(ed.input.cursor.selected.is_some(), "it is still selected");
    plain(&mut ed, KeyCode::Escape);
    assert_eq!(ed.marks().events.len(), 1);
}

/// An accidental holds for the rest of the bar, on its own line or space,
/// until another one is typed.
#[test]
fn accidentals_hold_to_the_end_of_the_bar() {
    for profile in [Profile::Sibelius, Profile::Dorico] {
        let mut ed = editor(Template::LeadSheet);
        let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
        let section = ed.selected_section().unwrap().to_owned();
        let _ = ed.update(Message::Input(InputMessage::Toggle));
        let _ = ed.update(Message::Run(Cmd::Duration(3)));
        let _ = ed.update(Message::Run(Cmd::Sharp));
        assert!(ed.is_on(Cmd::Sharp));
        letters(&mut ed, "c");
        assert!(!ed.is_on(Cmd::Sharp), "used up");
        letters(&mut ed, "c d c");
        let _ = ed.update(Message::Run(Cmd::Natural));
        letters(&mut ed, "c c");
        let _ = ed.update(Message::Run(Cmd::Flat));
        // The next bar starts again.
        letters(&mut ed, "c c c");
        let alters: Vec<_> = voice(ed.doc.score(), &section, "s-voice", 0)
            .iter()
            .flat_map(|e| e.notes.iter().map(|n| n.pitch().unwrap().alter))
            .collect();
        assert_eq!(alters, [1, 1, 0, 1, 0, 0, -1, -1, 0], "{profile:?}");
    }
    // Another octave reads as the key signature.
    let mut ed = editor(Template::LeadSheet);
    let section = ed.selected_section().unwrap().to_owned();
    let _ = ed.update(Message::Input(InputMessage::Toggle));
    let _ = ed.update(Message::Run(Cmd::Duration(3)));
    let _ = ed.update(Message::Run(Cmd::Sharp));
    letters(&mut ed, "c g c");
    let v = voice(ed.doc.score(), &section, "s-voice", 0);
    let c = |i: usize| {
        (
            v[i].notes[0].pitch().unwrap().octave,
            v[i].notes[0].pitch().unwrap().alter,
        )
    };
    assert_eq!(c(0).1, 1);
    let same = c(2).0 == c(0).0;
    assert_eq!(c(2).1, i8::from(same));
}

/// Outside note input the accidental buttons show the selected note's
/// accidental, and put it on or take it off.
#[test]
fn accidental_buttons_follow_the_selected_note() {
    for profile in Profile::ALL {
        let (mut ed, section, ids) = four_notes(profile);
        let lit = |ed: &Editor| [Cmd::Sharp, Cmd::Flat, Cmd::Natural].map(|c| ed.is_on(c));
        let alters = |ed: &Editor| {
            voice(ed.doc.score(), &section, "s-voice", 0)
                .iter()
                .filter(|e| e.at < Fraction::new(1, 1))
                .map(|e| e.notes[0].pitch().unwrap().alter)
                .collect::<Vec<_>>()
        };
        let none = [false; 3];
        // C D E F: a plain note shows nothing.
        assert_eq!(lit(&ed), none, "{profile:?}");
        let _ = ed.update(Message::Run(Cmd::Sharp));
        assert_eq!(lit(&ed), [true, false, false]);
        assert_eq!(alters(&ed), [1, 0, 0, 0]);
        let _ = ed.update(Message::Run(Cmd::Flat));
        assert_eq!(lit(&ed), [false, true, false]);
        assert_eq!(alters(&ed), [-1, 0, 0, 0]);
        let _ = ed.update(Message::Run(Cmd::Flat));
        assert_eq!(lit(&ed), none);
        assert_eq!(alters(&ed), [0, 0, 0, 0]);
        assert!(!ed.input.active, "it doesn't start note input");
        // A new key keeps the pitches, so in G major the F shows a natural.
        // Without it the F is sharp, and Sharp then shows that too.
        let _ = ed.update(Message::Run(Cmd::KeySignature));
        enter_text(&mut ed, "G");
        let b = block_of_section(&ed, &section);
        click_event(&mut ed, b, &ids[3]);
        assert_eq!(alters(&ed)[3], 0);
        assert_eq!(lit(&ed), [false, false, true]);
        let _ = ed.update(Message::Run(Cmd::Natural));
        assert_eq!(alters(&ed)[3], 1, "back to the key signature");
        assert_eq!(lit(&ed), none);
        let _ = ed.update(Message::Run(Cmd::Sharp));
        assert_eq!((alters(&ed)[3], lit(&ed)), (1, [true, false, false]));
        let _ = ed.update(Message::Run(Cmd::Sharp));
        assert_eq!((alters(&ed)[3], lit(&ed)), (1, none));
        // A rest shows nothing, stored or not.
        plain(&mut ed, KeyCode::Right);
        assert_eq!(lit(&ed), none);
        let before = ed.doc.score().clone();
        let _ = ed.update(Message::Run(Cmd::Sharp));
        assert_eq!(*ed.doc.score(), before);
    }
}

/// Typing a note's own letter over it keeps its accidental, whether it was
/// selected or the caret is on it. The buttons show it at the caret too.
#[test]
fn retyping_a_letter_keeps_its_accidental() {
    for profile in Profile::ALL {
        let next = matches!(profile, Profile::Sibelius | Profile::Dorico);
        // C sharp, D, E, F, with the C sharp selected.
        let sharp = || {
            let (mut ed, section, ids) = four_notes(profile);
            let _ = ed.update(Message::Run(Cmd::Sharp));
            (ed, section, ids)
        };
        let first = |ed: &Editor, section: &str| {
            let n = &voice(ed.doc.score(), section, "s-voice", 0)[0].notes[0];
            (n.pitch().unwrap().step, n.pitch().unwrap().alter)
        };
        use notare_model::Step;
        let (mut ed, section, _) = sharp();
        if profile != Profile::Dorico {
            // Outside note input the letter also starts it.
            letters(&mut ed, "c");
            assert!(ed.input.active, "{profile:?}");
            assert_eq!(first(&ed, &section), (Step::C, 1), "{profile:?}");
        }
        // The caret on it, in note input.
        let on_it = || {
            let (mut ed, section, _) = sharp();
            let mut caret = ed.input.cursor.caret.clone().unwrap();
            caret.at = Fraction::ZERO;
            ed.input.start(caret);
            (ed, section)
        };
        let (mut ed, section) = on_it();
        assert_eq!(ed.is_on(Cmd::Sharp), next, "{profile:?}");
        letters(&mut ed, "c");
        assert_eq!(first(&ed, &section), (Step::C, 1), "{profile:?}");
        assert!(!ed.is_on(Cmd::Sharp), "the caret moved on");
        // Another letter doesn't take it.
        let (mut ed, section) = on_it();
        letters(&mut ed, "d");
        assert_eq!(first(&ed, &section), (Step::D, 0), "{profile:?}");
        if next {
            // Turned off, or another chosen, it goes.
            let (mut ed, section) = on_it();
            let _ = ed.update(Message::Run(Cmd::Sharp));
            assert!(!ed.is_on(Cmd::Sharp));
            letters(&mut ed, "c");
            assert_eq!(first(&ed, &section), (Step::C, 0), "{profile:?}");
            let (mut ed, section) = on_it();
            let _ = ed.update(Message::Run(Cmd::Flat));
            assert!(ed.is_on(Cmd::Flat) && !ed.is_on(Cmd::Sharp));
            letters(&mut ed, "c");
            assert_eq!(first(&ed, &section), (Step::C, -1), "{profile:?}");
        }
    }
}
