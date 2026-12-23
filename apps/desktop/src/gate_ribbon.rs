//! The Phase 2.5 gate: the Phase 2 lead sheet and choir score entered end to
//! end with the new ribbon. Every command comes from a ribbon button or
//! dropdown (each is checked to be on its tab and enabled), notes are placed
//! with the mouse, and text goes into the text box and the side panels. No
//! keyboard shortcut is pressed.

use notare_engine::input::{Popover, Profile};
use notare_engine::templates::Template;
use notare_model::{Pitch, Step};

use crate::app::{
    Editor, InputMessage, Message, Mode, PopoverMessage, PreviewMessage, ScoreMessage,
    SectionMessage, WindowMessage,
};
use crate::board::{self, BlockKind};
use crate::commands::Cmd;
use crate::gate::{
    block_of_section, board_painter, click_bar, click_board, click_event, editor, notes,
    round_trip, type_text, voice,
};
use crate::painter::Palette;
use crate::ribbon::{self, Item, Picker};
use crate::shell::Tab;
use crate::surface::Painter;

/// Clicks a ribbon button: shows its tab, checks it is enabled, runs it.
fn ribbon(ed: &mut Editor, cmd: Cmd) {
    let tab = ribbon::tab_of(cmd).unwrap_or_else(|| panic!("{cmd:?} is on the ribbon"));
    let _ = ed.update(Message::Window(WindowMessage::RibbonTab(tab)));
    assert!(ed.can(cmd), "{cmd:?} is enabled ({})", ed.status);
    let _ = ed.update(Message::Run(cmd));
}

/// Chooses from a ribbon dropdown: checks it is on the tab, sends its message.
fn pick(ed: &mut Editor, tab: Tab, picker: Picker, message: Message) {
    let _ = ed.update(Message::Window(WindowMessage::RibbonTab(tab)));
    assert!(
        ribbon::groups(tab)
            .iter()
            .any(|g| g.items.contains(&Item::Pick(picker))),
        "{picker:?} on {tab:?}"
    );
    let _ = ed.update(message);
}

fn pitch(step: Step, octave: i8) -> Pitch {
    Pitch {
        step,
        alter: 0,
        octave,
    }
}

/// Clicks a pitch on a staff of a block at the caret, as mouse note entry.
fn click_pitch(ed: &mut Editor, block: usize, staff: usize, p: Pitch, shift_on: Option<&str>) {
    let b = &ed.board.blocks[block];
    let strip = b.strip.as_ref().expect("expanded");
    let (ox, oy) = b.strip_origin();
    let staff_box = &strip.map.staves[staff];
    let x = match shift_on {
        Some(id) => {
            let e = strip.map.events.iter().find(|e| e.id == id).expect("event");
            e.x + e.width / 2.0
        }
        None => {
            let caret = ed.input.cursor.caret.as_ref().expect("a caret");
            board::x_of(&strip.map, caret.at).expect("a bar") + 0.2
        }
    };
    let y = staff_box.top + board::y_of(staff_box.clef, p);
    click_board(ed, ox + x, oy + y, shift_on.is_some());
}

/// Places notes with the mouse at the caret, one click each.
fn enter(ed: &mut Editor, section: &str, staff: usize, pitches: &[Pitch]) {
    for p in pitches {
        let b = block_of_section(ed, section);
        click_pitch(ed, b, staff, *p, None);
    }
}

/// Starts note input at the start of a bar with the mouse and the ribbon.
fn start_at(ed: &mut Editor, section: &str, staff: usize, bar: usize) {
    let b = block_of_section(ed, section);
    click_bar(ed, b, staff, bar);
    ribbon(ed, Cmd::NoteInput);
    assert!(ed.input.active, "{}", ed.status);
}

fn stop(ed: &mut Editor) {
    ribbon(ed, Cmd::NoteInput);
    assert!(!ed.input.active);
}

/// Paints with the CPU renderer, keeps a PNG in target/gate, and counts the
/// pixels that differ clearly from the page.
fn painted(painter: &dyn Painter, w: u32, h: u32, name: &str, paper: [u8; 3]) -> usize {
    let image = notare_vello::cpu::render_frame(&painter.frame(w, h, 1.0));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gate");
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join(format!("{name}.png")), image.to_png());
    }
    image
        .rgba
        .chunks_exact(4)
        .filter(|p| {
            (0..3)
                .map(|i| i32::from(p[i]) - i32::from(paper[i]))
                .map(i32::abs)
                .sum::<i32>()
                > 300
        })
        .count()
}

fn paper(ed: &Editor) -> [u8; 3] {
    let p = ed.look().page.paper;
    [p.r, p.g, p.b]
}

/// The board and Preview in light, then dark, chrome and page.
fn paint_both(ed: &mut Editor, name: &str, min: usize) {
    for (theme, page, suffix) in [
        (Cmd::ThemeLight, Cmd::PageWhite, "light"),
        (Cmd::ThemeDark, Cmd::PageDark, "dark"),
    ] {
        ribbon(ed, Cmd::EditMode);
        ribbon(ed, theme);
        ribbon(ed, page);
        ribbon(ed, Cmd::Fit);
        let ink = painted(
            &board_painter(ed),
            1200,
            900,
            &format!("ribbon-{name}-board-{suffix}"),
            paper(ed),
        );
        assert!(ink > min, "{name} board {suffix}: {ink}");
        ribbon(ed, Cmd::PreviewMode);
        let preview = ed
            .preview_painter(Palette::new(ed.look()))
            .expect("Preview laid out");
        let ink = painted(
            &preview,
            900,
            900,
            &format!("ribbon-{name}-preview-{suffix}"),
            paper(ed),
        );
        assert!(ink > min, "{name} preview {suffix}: {ink}");
    }
    ribbon(ed, Cmd::EditMode);
}

#[test]
#[expect(clippy::too_many_lines, reason = "one scenario")]
fn a_lead_sheet_with_the_ribbon() {
    use Step::*;
    let mut ed = editor(Template::LeadSheet);
    // The title in the Score panel (Home › Score info opens it).
    ribbon(&mut ed, Cmd::ScoreInfo);
    let _ = ed.update(Message::Score(ScoreMessage::Info(
        notare_engine::edit::InfoField::Title,
        "Harbor Song".into(),
    )));
    let verse = ed.selected_section().unwrap().to_owned();
    let staff = "s-voice";

    // Key from Notations › Key signature; tempo and pick-up in the Inspector.
    pick(
        &mut ed,
        Tab::Notations,
        Picker::Key,
        Message::Section(SectionMessage::Key(-1)),
    );
    assert_eq!(ed.doc.score().sections[&verse].key.fifths, -1);
    ribbon(&mut ed, Cmd::Tempo);
    let _ = ed.update(Message::Section(SectionMessage::TempoText(
        "Moderato".into(),
    )));
    let _ = ed.update(Message::Section(SectionMessage::TempoBpm("92".into())));
    let _ = ed.update(Message::Section(SectionMessage::SubmitTempo));
    let _ = ed.update(Message::Section(SectionMessage::Pickup(1, 4)));

    // Pick-up: a quarter C, then F G A C, D C (halves), B flat A G, F E
    // (eighths), and a whole F.
    start_at(&mut ed, &verse, 0, 0);
    ribbon(&mut ed, Cmd::Duration(2));
    enter(&mut ed, &verse, 0, &[pitch(C, 5)]);
    enter(
        &mut ed,
        &verse,
        0,
        &[pitch(F, 4), pitch(G, 4), pitch(A, 4), pitch(C, 5)],
    );
    ribbon(&mut ed, Cmd::Duration(1));
    enter(&mut ed, &verse, 0, &[pitch(D, 5), pitch(C, 5)]);
    ribbon(&mut ed, Cmd::Duration(2));
    ribbon(&mut ed, Cmd::Flat);
    assert_eq!(ed.input.next.accidental, Some(-1));
    enter(&mut ed, &verse, 0, &[pitch(B, 4)]);
    assert_eq!(
        ed.input.next.accidental, None,
        "the accidental is used once"
    );
    enter(&mut ed, &verse, 0, &[pitch(A, 4), pitch(G, 4)]);
    ribbon(&mut ed, Cmd::Duration(3));
    enter(&mut ed, &verse, 0, &[pitch(F, 4), pitch(E, 4)]);
    ribbon(&mut ed, Cmd::Duration(0));
    enter(&mut ed, &verse, 0, &[pitch(F, 4)]);
    stop(&mut ed);

    let score = ed.doc.score();
    let ids = notes(score, &verse, staff);
    assert_eq!(ids.len(), 13, "{:?}", voice(score, &verse, staff, 0));
    let played: Vec<_> = voice(score, &verse, staff, 0)
        .iter()
        .filter_map(|e| e.notes.first())
        .map(|n| (n.pitch().unwrap().step, n.pitch().unwrap().alter))
        .collect();
    assert_eq!(
        played,
        [
            (C, 0),
            (F, 0),
            (G, 0),
            (A, 0),
            (C, 0),
            (D, 0),
            (C, 0),
            (B, -1),
            (A, 0),
            (G, 0),
            (F, 0),
            (E, 0),
            (F, 0)
        ]
    );

    // Chord Symbols from Text › Chord Symbols; Space moves on.
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[0]);
    ribbon(&mut ed, Cmd::ChordSymbol);
    assert_eq!(
        ed.text_entry.as_ref().map(|t| t.popover),
        Some(Popover::Chords)
    );
    type_text(
        &mut ed,
        &[
            " ", "F ", " ", " ", " ", "Bb ", "C7 ", "Gm7 ", " ", " ", " ", "F/A",
        ],
    );
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert_eq!(ed.doc.score().sections[&verse].chord_symbols.len(), 5);

    // Lyrics from Text › Lyrics.
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[0]);
    ribbon(&mut ed, Cmd::Lyrics);
    type_text(
        &mut ed,
        &[
            "The ", "har-", "bor ", "lights ", "are ", "shin-", "ing ", "on ", "the ", "wa-",
            "ter ",
        ],
    );
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert_eq!(ed.doc.score().sections[&verse].lyrics.len(), 11);

    // A Rehearsal Mark at bar 1.
    click_event(&mut ed, block, &ids[1]);
    ribbon(&mut ed, Cmd::RehearsalMark);
    assert_eq!(ed.text_entry.as_ref().unwrap().value, "A");
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert_eq!(ed.doc.score().sections[&verse].rehearsal_marks.len(), 1);

    // A grace note before bar 2's D, and an accent on the last note.
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[5]);
    ribbon(&mut ed, Cmd::Grace);
    let graces = voice(ed.doc.score(), &verse, staff, 0)
        .iter()
        .filter(|e| e.grace.is_some())
        .count();
    assert_eq!(graces, 1);
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[12]);
    ribbon(&mut ed, Cmd::Accent);
    let last = voice(ed.doc.score(), &verse, staff, 0)
        .iter()
        .find(|e| e.id == ids[12])
        .unwrap();
    assert!(!last.articulations.is_empty(), "{last:?}");

    // A chorus from Sections › New section, named in the Arrangement panel.
    let _ = ed.update(Message::Section(SectionMessage::NewName("Chorus".into())));
    ribbon(&mut ed, Cmd::NewSection);
    let chorus = ed.selected_section().unwrap().to_owned();
    assert_ne!(chorus, verse);
    start_at(&mut ed, &chorus, 0, 0);
    ribbon(&mut ed, Cmd::Duration(1));
    enter(&mut ed, &chorus, 0, &[pitch(B, 4), pitch(C, 5)]);
    stop(&mut ed);
    let chorus_notes = notes(ed.doc.score(), &chorus, staff);
    assert_eq!(chorus_notes.len(), 2);
    // Shift-click adds a pitch to the chord.
    ribbon(&mut ed, Cmd::NoteInput);
    let cb = block_of_section(&ed, &chorus);
    click_pitch(&mut ed, cb, 0, pitch(D, 5), Some(&chorus_notes[0]));
    stop(&mut ed);
    let first = &voice(ed.doc.score(), &chorus, staff, 0)
        .iter()
        .find(|e| e.id == chorus_notes[0])
        .unwrap()
        .notes;
    assert_eq!(first.len(), 2, "{first:?}");
    // Both take the key's B flat.
    assert_eq!(first[0].pitch().unwrap().alter, -1, "{first:?}");

    // Two endings on the verse from Sections › Alternate ending: endings
    // come two at a time.
    let _ = ed.update(Message::Section(SectionMessage::SelectEntry(0)));
    ribbon(&mut ed, Cmd::AlternateEnding);
    let arrangement: Vec<_> = ed
        .doc
        .score()
        .arrangement
        .iter()
        .map(|e| e.section_id.clone())
        .collect();
    assert_eq!(arrangement.len(), 5, "{arrangement:?}");
    assert_eq!((&arrangement[0], &arrangement[2]), (&verse, &verse));
    let endings: Vec<String> = ed
        .doc
        .score()
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(verse.as_str()))
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(endings.len(), 2);
    for ending in &endings {
        start_at(&mut ed, ending, 0, 0);
        ribbon(&mut ed, Cmd::Duration(0));
        enter(&mut ed, ending, 0, &[pitch(F, 4)]);
        stop(&mut ed);
        assert_eq!(notes(ed.doc.score(), ending, staff).len(), 1);
    }

    // The linked repeat's own lyrics.
    let repeat_entry = ed
        .doc
        .score()
        .arrangement
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, e)| e.section_id == verse)
        .map(|(i, _)| i)
        .unwrap();
    let rb = ed.board.block_of_entry(repeat_entry).unwrap();
    let header = (ed.board.blocks[rb].x + 2.0, ed.board.blocks[rb].y + 1.0);
    click_board(&mut ed, header.0, header.1, false);
    let rb = ed.board.block_of_entry(repeat_entry).unwrap();
    assert!(matches!(
        ed.board.blocks[rb].kind,
        BlockKind::LinkedRepeat { expanded: true, .. }
    ));
    click_event(&mut ed, rb, &ids[0]);
    ribbon(&mut ed, Cmd::Lyrics);
    type_text(&mut ed, &["When ", "even-", "ing ", "falls "]);
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let own = ed.doc.score().arrangement[repeat_entry]
        .lyrics
        .as_ref()
        .unwrap();
    assert_eq!(own.len(), 4, "{own:?}");

    // Home › Undo and Redo.
    let before = ed.doc.score().clone();
    ribbon(&mut ed, Cmd::Undo);
    assert_ne!(ed.doc.score(), &before);
    ribbon(&mut ed, Cmd::Redo);
    assert_eq!(ed.doc.score(), &before);

    let score = round_trip(&mut ed, "harbor-song-ribbon.notare");
    assert_eq!(score.info.title.as_deref(), Some("Harbor Song"));
    paint_both(&mut ed, "lead-sheet", 3000);
}

#[test]
fn a_four_part_choir_score_with_the_ribbon() {
    use Step::*;
    let mut ed = editor(Template::ChoirSatb);
    pick(
        &mut ed,
        Tab::NoteInput,
        Picker::Profile,
        Message::Input(InputMessage::Profile(Profile::FinaleSimple)),
    );
    assert_eq!(ed.input.prefs.profile, Profile::FinaleSimple);
    ribbon(&mut ed, Cmd::ScoreInfo);
    let _ = ed.update(Message::Score(ScoreMessage::Info(
        notare_engine::edit::InfoField::Title,
        "Evening Hymn".into(),
    )));
    let verse = ed.selected_section().unwrap().to_owned();
    let staves: Vec<String> = ed
        .doc
        .score()
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .collect();
    assert_eq!(staves.len(), 4);

    // Two halves and a whole in each part, placed with the mouse.
    let parts = [
        [pitch(E, 5), pitch(G, 5), pitch(C, 5)],
        [pitch(C, 5), pitch(D, 5), pitch(C, 5)],
        [pitch(G, 3), pitch(B, 3), pitch(E, 4)],
        [pitch(C, 3), pitch(G, 2), pitch(C, 3)],
    ];
    for (i, part) in parts.iter().enumerate() {
        start_at(&mut ed, &verse, i, 0);
        ribbon(&mut ed, Cmd::Duration(1));
        enter(&mut ed, &verse, i, &part[..2]);
        ribbon(&mut ed, Cmd::Duration(0));
        enter(&mut ed, &verse, i, &part[2..]);
        stop(&mut ed);
        let placed: Vec<_> = voice(ed.doc.score(), &verse, &staves[i], 0)
            .iter()
            .filter_map(|e| e.notes.first())
            .map(|n| n.pitch().unwrap())
            .collect();
        assert_eq!(placed, part, "staff {i}");
    }

    // A second voice in the alto from Note Input › Voice.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 1, 0);
    ribbon(&mut ed, Cmd::Voice(1));
    assert!(ed.is_on(Cmd::Voice(1)));
    ribbon(&mut ed, Cmd::NoteInput);
    ribbon(&mut ed, Cmd::Duration(2));
    enter(&mut ed, &verse, 1, &[pitch(A, 4), pitch(B, 4)]);
    ribbon(&mut ed, Cmd::Duration(1));
    enter(&mut ed, &verse, 1, &[pitch(C, 5)]);
    stop(&mut ed);
    let v2 = voice(ed.doc.score(), &verse, &staves[1], 1);
    assert_eq!(
        v2.iter().filter(|e| !e.notes.is_empty()).count(),
        3,
        "{v2:?}"
    );
    ribbon(&mut ed, Cmd::Voice(0));

    // Lyrics under the soprano and the bass.
    for staff in [&staves[0], &staves[3]] {
        let ids = notes(ed.doc.score(), &verse, staff);
        let b = block_of_section(&ed, &verse);
        click_event(&mut ed, b, &ids[0]);
        ribbon(&mut ed, Cmd::Lyrics);
        type_text(&mut ed, &["Now ", "the ", "day"]);
        let _ = ed.update(Message::Popover(PopoverMessage::Submit));
        let with = ed.doc.score().sections[&verse]
            .lyrics
            .iter()
            .filter(|l| ids.contains(&l.event))
            .count();
        assert_eq!(with, 3);
    }

    // Verse, Verse (linked repeat), Amen.
    let _ = ed.update(Message::Section(SectionMessage::SelectEntry(0)));
    ribbon(&mut ed, Cmd::LinkedRepeat);
    let _ = ed.update(Message::Section(SectionMessage::SelectEntry(1)));
    let _ = ed.update(Message::Section(SectionMessage::NewName("Amen".into())));
    ribbon(&mut ed, Cmd::NewSection);
    let amen = ed.selected_section().unwrap().to_owned();
    for (i, p) in [pitch(F, 5), pitch(C, 5), pitch(A, 3), pitch(F, 3)]
        .into_iter()
        .enumerate()
    {
        start_at(&mut ed, &amen, i, 0);
        ribbon(&mut ed, Cmd::Duration(0));
        enter(&mut ed, &amen, i, &[p]);
        stop(&mut ed);
        assert_eq!(notes(ed.doc.score(), &amen, &staves[i]).len(), 1);
    }
    assert_eq!(ed.doc.score().arrangement.len(), 3);

    // A view for the women's voices, made in the Score panel.
    let _ = ed.update(Message::Score(ScoreMessage::NewViewName("Women".into())));
    let _ = ed.update(Message::Score(ScoreMessage::AddView));
    let view = ed.doc.score().views[0].id.clone();
    let tenor = ed.doc.score().instruments[2].id.clone();
    let bass = ed.doc.score().instruments[3].id.clone();
    let _ = ed.update(Message::Score(ScoreMessage::ToggleViewInstrument(
        view.clone(),
        tenor,
    )));
    let _ = ed.update(Message::Score(ScoreMessage::ToggleViewInstrument(
        view.clone(),
        bass,
    )));

    let score = round_trip(&mut ed, "evening-hymn-ribbon.notare.json");
    assert_eq!(score.instruments.len(), 4);
    paint_both(&mut ed, "choir", 2000);
    // View › Target shows the women's view.
    ribbon(&mut ed, Cmd::PreviewMode);
    pick(
        &mut ed,
        Tab::View,
        Picker::Target,
        Message::Preview(PreviewMessage::Target(Some(view))),
    );
    assert_eq!(ed.mode, Mode::Preview);
    let preview = ed
        .preview_painter(Palette::new(ed.look()))
        .expect("Preview laid out");
    assert!(painted(&preview, 900, 900, "ribbon-choir-women", paper(&ed)) > 1000);
}
