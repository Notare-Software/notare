//! The Phase 2 gate, end to end: a lead sheet and a 4-part choir score are
//! entered through the editor's own messages (keys from both key maps, mouse
//! clicks on the canvas, the side panels), saved, opened again, validated
//! and painted with the CPU renderer.

use iced::keyboard::Modifiers;
use iced::{Point, Size, mouse};
use notare_engine::input::{KeyCode, KeyPress, Mods, PadKey, PadLayout, Popover, Profile};
use notare_engine::templates::{Template, new_score};
use notare_model::{Fraction, Score};
use notare_vello::backend::{Backend, Decision};

use crate::app::{
    Editor, EntryAction, InputMessage, Message, Mode, OverlayMessage, PopoverMessage,
    PreviewMessage, ScoreMessage, SectionMessage, ZoomMessage,
};
use crate::board::BlockKind;
use crate::commands::Cmd;
use crate::keymaps::Keypad;
use crate::painter::BoardPainter;
use crate::prefs::Preferences;
use crate::surface::{Painter, SurfaceEvent};

/// An editor on a blank score, sized like a window.
pub(crate) fn editor(template: Template) -> Editor {
    let mut ed = Editor::new(
        new_score(template, ""),
        None,
        Decision {
            backend: Backend::Cpu,
            reason: "gate test".into(),
        },
        Preferences::default(),
    );
    let _ = ed.update(Message::Surface(SurfaceEvent::Resized(Size::new(
        1600.0, 1200.0,
    ))));
    ed
}

pub(crate) fn send(ed: &mut Editor, key: KeyPress) {
    let _ = ed.update(Message::Key(key));
}

pub(crate) fn plain(ed: &mut Editor, code: KeyCode) {
    send(ed, KeyPress::plain(code));
}

fn cmd(ed: &mut Editor, letter: char) {
    send(
        ed,
        KeyPress::with(
            KeyCode::Letter(letter),
            Mods {
                command: true,
                ..Default::default()
            },
        ),
    );
}

pub(crate) fn shift(ed: &mut Editor, letter: char) {
    keys(ed, KeyCode::Letter(letter), true, false, false);
}

/// Types an entry into the open popover and presses Return.
pub(crate) fn enter_text(ed: &mut Editor, text: &str) {
    assert!(ed.text_entry.is_some(), "{}", ed.status);
    let _ = ed.update(Message::Popover(PopoverMessage::Input(text.into())));
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let error = ed.text_entry.as_ref().and_then(|t| t.error.clone());
    assert_eq!(error, None, "{text}");
}

/// The key that opens lyrics (L), Chord Symbols (K) or a Rehearsal Mark (R).
fn text_key(ed: &mut Editor, letter: char) {
    if ed.input.prefs.profile == Profile::Dorico {
        shift(
            ed,
            match letter {
                'k' => 'q',
                'r' => 'a',
                other => other,
            },
        );
    } else {
        cmd(ed, letter);
    }
}

fn alt(ed: &mut Editor, digit: u8) {
    send(
        ed,
        KeyPress::with(
            KeyCode::Digit(digit),
            Mods {
                alt: true,
                ..Default::default()
            },
        ),
    );
}

pub(crate) fn letters(ed: &mut Editor, s: &str) {
    for c in s.chars().filter(|c| !c.is_whitespace()) {
        plain(ed, KeyCode::Letter(c));
    }
}

fn pad(ed: &mut Editor, d: u8) {
    plain(ed, KeyCode::Pad(PadKey::Digit(d)));
}

/// Picks a duration with the profile's own key: 3 a 16th, 4 an eighth, up to
/// 7 a whole (Finale's numbers; Sibelius's keypad is one lower and Dorico's
/// number row one higher).
fn value(ed: &mut Editor, n: u8) {
    match ed.input.prefs.profile {
        Profile::Sibelius => pad(ed, n - 1),
        Profile::FinaleSimple => pad(ed, n),
        Profile::FinaleLaptop => plain(ed, KeyCode::Digit(n)),
        Profile::Dorico => plain(ed, KeyCode::Digit(n + 1)),
    }
}

/// Starts note input with a duration: N and the Keypad in Sibelius, Shift+N in
/// Dorico, just the duration in Finale.
pub(crate) fn begin(ed: &mut Editor, n: u8) {
    if ed.input.prefs.profile == Profile::Sibelius {
        plain(ed, KeyCode::Letter('n'));
    }
    if ed.input.prefs.profile == Profile::Dorico {
        shift(ed, 'n');
    }
    value(ed, n);
    assert!(ed.input.active, "{}", ed.status);
}

/// Clicks a board position (staff spaces).
pub(crate) fn click_board(ed: &mut Editor, x: f32, y: f32, shift: bool) {
    let (sx, sy) = ed.camera.to_screen(x, y);
    let _ = ed.update(Message::Surface(SurfaceEvent::Pressed {
        at: Point::new(sx, sy),
        button: mouse::Button::Left,
        modifiers: if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::empty()
        },
    }));
    let _ = ed.update(Message::Surface(SurfaceEvent::Released {
        at: Point::new(sx, sy),
        button: mouse::Button::Left,
    }));
}

pub(crate) fn block_of_section(ed: &Editor, section: &str) -> usize {
    ed.board
        .blocks
        .iter()
        .position(|b| b.section == section && b.editable())
        .expect("section on the board")
}

/// Clicks the start of a bar on a staff of a block, away from any note.
pub(crate) fn click_bar(ed: &mut Editor, block: usize, staff: usize, bar: usize) {
    let (x, y) = bar_point(ed, block, staff, bar);
    click_board(ed, x, y, false);
}

/// A board point at the start of a bar on a staff, away from any note.
pub(crate) fn bar_point(ed: &Editor, block: usize, staff: usize, bar: usize) -> (f32, f32) {
    let b = &ed.board.blocks[block];
    let strip = b.strip.as_ref().expect("expanded");
    let (ox, oy) = b.strip_origin();
    let staff_box = &strip.map.staves[staff];
    let bar_box = &strip.map.bars[bar];
    // Above the staff's top line, between the barline and the first note.
    (ox + bar_box.left + 0.3, oy + staff_box.top - 0.5)
}

/// Clicks an event's notehead area in a block.
pub(crate) fn click_event(ed: &mut Editor, block: usize, event: &str) {
    let b = &ed.board.blocks[block];
    let strip = b.strip.as_ref().expect("expanded");
    let (ox, oy) = b.strip_origin();
    let e = strip
        .map
        .events
        .iter()
        .find(|e| e.id == event)
        .unwrap_or_else(|| panic!("event {event} on the board"));
    click_board(
        ed,
        ox + e.x + e.width / 2.0,
        oy + (e.top + e.bottom) / 2.0,
        false,
    );
}

pub(crate) fn voice<'a>(
    score: &'a Score,
    section: &str,
    staff: &str,
    v: usize,
) -> &'a [notare_model::Event] {
    score.sections[section]
        .staves
        .get(staff)
        .and_then(|s| s.voices.get(v))
        .map_or(&[], Vec::as_slice)
}

pub(crate) fn notes(score: &Score, section: &str, staff: &str) -> Vec<String> {
    voice(score, section, staff, 0)
        .iter()
        .filter(|e| !e.notes.is_empty())
        .map(|e| e.id.clone())
        .collect()
}

/// Types text into the open text box: each item is one keystroke burst
/// (a syllable ending with a space or hyphen moves on).
pub(crate) fn type_text(ed: &mut Editor, items: &[&str]) {
    for item in items {
        let current = ed
            .text_entry
            .as_ref()
            .map(|t| t.value.clone())
            .expect("text box open");
        let _ = ed.update(Message::Popover(PopoverMessage::Input(format!(
            "{current}{item}"
        ))));
    }
}

/// Paints with the CPU renderer, keeps a PNG in target/gate for a look,
/// and counts the dark pixels.
pub(crate) fn ink(painter: &dyn Painter, w: u32, h: u32, name: &str) -> usize {
    let image = notare_vello::cpu::render_frame(&painter.frame(w, h, 1.0));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gate");
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join(format!("{name}.png")), image.to_png());
    }
    image
        .rgba
        .chunks_exact(4)
        .filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 200)
        .count()
}

/// Saves, opens again and checks the round trip and validity.
pub(crate) fn round_trip(ed: &mut Editor, name: &str) -> Score {
    let dir = std::env::temp_dir().join(format!("notare-gate-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    ed.save_to(&path);
    assert!(!ed.doc.is_dirty(), "{}", ed.status);
    let opened = crate::files::open(&path).unwrap();
    assert!(!opened.read_only);
    // Saving stamps the generator; everything else comes back as it was.
    let mut saved = ed.doc.score().clone();
    saved.generator = opened.score.generator.clone();
    assert_eq!(opened.score, saved);
    let _ = std::fs::remove_dir_all(&dir);
    let issues = notare_model::validate(&opened.score);
    assert!(issues.is_empty(), "{issues:?}");
    opened.score
}

pub(crate) fn board_painter(ed: &Editor) -> BoardPainter {
    BoardPainter {
        board: ed.board.clone(),
        camera: ed.camera,
        marks: ed.marks(),
        revision: ed.revision(),
        palette: crate::painter::Palette::new(ed.look()),
    }
}

#[test]
fn a_lead_sheet_end_to_end() {
    lead_sheet(Profile::Sibelius);
}

/// The Phase 2.7 gate: the same lead sheet with each of Finale's key sets.
#[test]
fn a_lead_sheet_with_finale_full_keyboard_keys() {
    lead_sheet(Profile::FinaleSimple);
}

#[test]
fn a_lead_sheet_with_finale_laptop_keys() {
    lead_sheet(Profile::FinaleLaptop);
}

/// The Phase 2.8 gate: the same lead sheet with Dorico's keys, and the
/// section's key, tempo and pick-up from popovers.
#[test]
fn a_lead_sheet_with_dorico_keys() {
    lead_sheet(Profile::Dorico);
}

#[expect(clippy::too_many_lines, reason = "one scenario")]
fn lead_sheet(profile: Profile) {
    let sibelius = profile == Profile::Sibelius;
    let dorico = profile == Profile::Dorico;
    let mut ed = editor(Template::LeadSheet);
    ed.input.prefs.profile = profile;
    let _ = ed.update(Message::Score(ScoreMessage::Info(
        notare_engine::edit::InfoField::Title,
        "Harbor Song".into(),
    )));
    let verse = ed.selected_section().unwrap().to_owned();
    let staff = "s-voice";

    // Section settings from the Inspector.
    if dorico {
        for (letter, text) in [('k', "F"), ('t', "Moderato q=92"), ('m', "4/4,1")] {
            shift(&mut ed, letter);
            enter_text(&mut ed, text);
        }
        let s = &ed.doc.score().sections[&verse];
        assert_eq!(s.key.fifths, -1);
        assert_eq!(s.pickup, Some(Fraction::new(1, 4)));
        let tempo = s.tempo.as_ref().unwrap();
        assert_eq!((tempo.text.as_deref(), tempo.bpm), (Some("Moderato"), 92.0));
    } else {
        let _ = ed.update(Message::Section(SectionMessage::Key(-1)));
        let _ = ed.update(Message::Section(SectionMessage::TempoText(
            "Moderato".into(),
        )));
        let _ = ed.update(Message::Section(SectionMessage::TempoBpm("92".into())));
        let _ = ed.update(Message::Section(SectionMessage::SubmitTempo));
        let _ = ed.update(Message::Section(SectionMessage::Pickup(1, 4)));
    }

    // Pick-up: one quarter C at the section's start.
    begin(&mut ed, 5);
    letters(&mut ed, "c");
    // Bar 1: F G A C (quarters).
    letters(&mut ed, "f g a c");
    // Bar 2: D (half), C (half).
    if dorico {
        // Grace notes on, the note, and off again.
        plain(&mut ed, KeyCode::Symbol('/'));
        letters(&mut ed, "e");
        plain(&mut ed, KeyCode::Symbol('/'));
    } else if !sibelius {
        // Finale's Alt+G turns the note just typed into a grace note on the
        // next one; the Sibelius one is added below.
        letters(&mut ed, "e");
        keys(&mut ed, KeyCode::Letter('g'), false, false, true);
    }
    value(&mut ed, 6);
    letters(&mut ed, "d c");
    // Bar 3: B flat, A, G, a dotted... plain quarters with a flat.
    value(&mut ed, 5);
    if sibelius {
        pad(&mut ed, 9); // flat, chosen before the note
        letters(&mut ed, "b");
    } else if dorico {
        plain(&mut ed, KeyCode::Symbol('-'));
        letters(&mut ed, "b");
    } else {
        // Finale sets it after the note: up to a natural and back.
        letters(&mut ed, "b");
        plain(&mut ed, KeyCode::Letter('n'));
        let laptop = profile == Profile::FinaleLaptop;
        keys(&mut ed, KeyCode::Symbol('-'), false, false, laptop);
    }
    letters(&mut ed, "a g");
    // An eighth-note pair.
    value(&mut ed, 4);
    letters(&mut ed, "f e");
    // Bar 4: a whole-note F, tied from nothing; then stop.
    value(&mut ed, 7);
    letters(&mut ed, "f");
    plain(&mut ed, KeyCode::Escape);
    assert!(!ed.input.active);

    let score = ed.doc.score();
    let ids: Vec<String> = voice(score, &verse, staff, 0)
        .iter()
        .filter(|e| !e.notes.is_empty() && e.grace.is_none())
        .map(|e| e.id.clone())
        .collect();
    assert_eq!(ids.len(), 13, "{:?}", voice(score, &verse, staff, 0));
    let flat = voice(score, &verse, staff, 0)
        .iter()
        .find(|e| {
            e.notes
                .first()
                .is_some_and(|n| n.pitch().unwrap().step == notare_model::Step::B)
        })
        .expect("the B flat");
    assert_eq!(flat.notes[0].pitch().unwrap().alter, -1);

    // Chord Symbols: click the first note, Ctrl+K, type, Space moves on.
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[0]);
    assert_eq!(
        ed.input.cursor.selected.as_ref().map(|s| s.1.as_str()),
        Some(ids[0].as_str())
    );
    text_key(&mut ed, 'k');
    assert_eq!(
        ed.text_entry.as_ref().map(|t| t.popover),
        Some(Popover::Chords)
    );
    // Pick-up: none; bar 1 F; bar 2 Bb on D; then C7 and F.
    type_text(
        &mut ed,
        &[
            " ", "F ", " ", " ", " ", "Bb ", "C7 ", "Gm7 ", " ", " ", " ", "F/A",
        ],
    );
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert!(ed.text_entry.is_none());
    let chords = &ed.doc.score().sections[&verse].chord_symbols;
    assert_eq!(chords.len(), 5, "{chords:?}");

    // Lyrics: a hyphen splits a word, a space moves to the next note.
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[0]);
    text_key(&mut ed, 'l');
    type_text(
        &mut ed,
        &[
            "The ", "har-", "bor ", "lights ", "are ", "shin-", "ing ", "on ", "the ", "wa-",
            "ter ",
        ],
    );
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let s = &ed.doc.score().sections[&verse];
    assert_eq!(s.lyrics.len(), 11, "{:?}", s.lyrics);
    let har = s.lyrics.iter().find(|l| l.event == ids[1]).unwrap();
    assert_eq!(har.text, "har");
    assert_eq!(har.syllabic, Some(notare_model::Syllabic::Begin));

    // A Rehearsal Mark at bar 1.
    click_event(&mut ed, block, &ids[1]);
    text_key(&mut ed, 'r');
    assert_eq!(ed.text_entry.as_ref().unwrap().value, "A");
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert_eq!(ed.doc.score().sections[&verse].rehearsal_marks.len(), 1);

    // A grace note before bar 2's D, and a tie on the last two notes' pitch.
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[5]);
    if sibelius {
        plain(&mut ed, KeyCode::Symbol(';'));
    }
    let graces = voice(ed.doc.score(), &verse, staff, 0)
        .iter()
        .filter(|e| e.grace.is_some())
        .count();
    assert_eq!(graces, 1);

    // Mouse entry: a chorus, with notes placed by clicking on the staff.
    let _ = ed.update(Message::Section(SectionMessage::NewName("Chorus".into())));
    let _ = ed.update(Message::Section(SectionMessage::Add));
    let chorus = ed.selected_section().unwrap().to_owned();
    assert_ne!(chorus, verse);
    let cb = block_of_section(&ed, &chorus);
    click_bar(&mut ed, cb, 0, 0);
    begin(&mut ed, 6);
    for k in 0..2 {
        // Click on the middle line at the caret's position: one half note each.
        let b = &ed.board.blocks[cb];
        let strip = b.strip.as_ref().unwrap();
        let (ox, oy) = b.strip_origin();
        let caret = ed.input.cursor.caret.clone().unwrap();
        let x = crate::board::x_of(&strip.map, caret.at).unwrap_or(strip.map.bars[0].left + 1.0);
        let top = strip.map.staves[0].top;
        click_board(
            &mut ed,
            ox + x + 0.2,
            oy + top + 2.0 - k as f32 * 0.5,
            false,
        );
    }
    plain(&mut ed, KeyCode::Escape);
    let chorus_notes = notes(ed.doc.score(), &chorus, staff);
    assert_eq!(
        chorus_notes.len(),
        2,
        "{:?}",
        voice(ed.doc.score(), &chorus, staff, 0)
    );
    // Shift-click adds a pitch to the chord under the pointer.
    {
        plain(&mut ed, KeyCode::Escape);
        begin(&mut ed, 6);
        let b = &ed.board.blocks[cb];
        let strip = b.strip.as_ref().unwrap();
        let (ox, oy) = b.strip_origin();
        let e = strip
            .map
            .events
            .iter()
            .find(|e| e.id == chorus_notes[0])
            .unwrap();
        let (x, y) = (ox + e.x + e.width / 2.0, oy + strip.map.staves[0].top + 1.0);
        click_board(&mut ed, x, y, true);
        plain(&mut ed, KeyCode::Escape);
    }
    let first = &voice(ed.doc.score(), &chorus, staff, 0)
        .iter()
        .find(|e| e.id == chorus_notes[0])
        .unwrap()
        .notes;
    assert_eq!(first.len(), 2, "{first:?}");

    // Arrangement: Verse, 1st ending, the Verse again (a linked repeat with
    // its own lyrics), 2nd ending, Chorus. Adding endings repeats the
    // section they end. Endings come two at a time.
    let _ = ed.update(Message::Section(SectionMessage::SelectEntry(0)));
    let _ = ed.update(Message::Section(SectionMessage::Entry(
        EntryAction::AddEnding,
    )));
    let arrangement: Vec<_> = ed
        .doc
        .score()
        .arrangement
        .iter()
        .map(|e| e.section_id.clone())
        .collect();
    assert_eq!(arrangement.len(), 5, "{arrangement:?}");
    assert_eq!(arrangement[0], verse);
    assert_eq!(arrangement[2], verse);
    assert_eq!(arrangement[4], chorus);
    let endings: Vec<String> = ed
        .doc
        .score()
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(verse.as_str()))
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(endings.len(), 2, "{arrangement:?}");

    // Each ending gets a bar of music.
    for ending in &endings {
        let eb = block_of_section(&ed, ending);
        click_bar(&mut ed, eb, 0, 0);
        begin(&mut ed, 7);
        letters(&mut ed, "f");
        plain(&mut ed, KeyCode::Escape);
        assert_eq!(notes(ed.doc.score(), ending, staff).len(), 1);
    }

    // The linked repeat: expand it, select its first note and type verse 2.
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
    assert!(matches!(
        ed.board.blocks[rb].kind,
        BlockKind::LinkedRepeat {
            expanded: false,
            ..
        }
    ));
    let header = (ed.board.blocks[rb].x + 2.0, ed.board.blocks[rb].y + 1.0);
    click_board(&mut ed, header.0, header.1, false);
    let rb = ed.board.block_of_entry(repeat_entry).unwrap();
    assert!(matches!(
        ed.board.blocks[rb].kind,
        BlockKind::LinkedRepeat { expanded: true, .. }
    ));
    // Typing notes in a linked repeat is refused; its lyrics are its own.
    click_event(&mut ed, rb, &ids[0]);
    letters(&mut ed, "c");
    assert!(ed.status.contains("linked repeat"), "{}", ed.status);
    text_key(&mut ed, 'l');
    type_text(&mut ed, &["When ", "even-", "ing ", "falls "]);
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let own = ed.doc.score().arrangement[repeat_entry]
        .lyrics
        .as_ref()
        .unwrap();
    assert_eq!(own.len(), 4, "{own:?}");

    // Undo and redo the last syllable.
    let before = ed.doc.score().clone();
    let _ = ed.update(Message::Input(InputMessage::Undo));
    assert_ne!(ed.doc.score(), &before);
    let _ = ed.update(Message::Input(InputMessage::Redo));
    assert_eq!(ed.doc.score(), &before);

    // Saved, opened again, valid, and painted with the CPU renderer.
    let score = round_trip(&mut ed, &format!("harbor-song-{profile:?}.notare"));
    assert_eq!(score.info.title.as_deref(), Some("Harbor Song"));
    let _ = ed.update(Message::Zoom(ZoomMessage::FitWidth));
    assert!(
        ink(
            &board_painter(&ed),
            1200,
            900,
            &format!("lead-sheet-board-{profile:?}")
        ) > 3000
    );
    let _ = ed.update(Message::Mode(Mode::Preview));
    let preview = ed
        .preview_painter(crate::painter::Palette::new(ed.look()))
        .expect("Preview laid out");
    assert!(
        ink(
            &preview,
            900,
            900,
            &format!("lead-sheet-preview-{profile:?}")
        ) > 3000
    );
    // The viewer's layout plays through the arrangement: the verse twice.
    let timeline = notare_layout::layout(&score, &notare_layout::Options::default()).timeline;
    assert!(timeline.total_ms > 0.0);
}

/// The choir score with Finale's Full keyboard set, then with its Laptop Set.
#[test]
fn a_four_part_choir_score_with_finale_full_keyboard_keys() {
    choir_with_finale(Profile::FinaleSimple);
}

#[test]
fn a_four_part_choir_score_with_finale_laptop_keys() {
    choir_with_finale(Profile::FinaleLaptop);
}

fn choir_with_finale(profile: Profile) {
    let mut ed = editor(Template::ChoirSatb);
    // Set directly: the Profile message also saves preferences to disk.
    ed.input.prefs.profile = profile;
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
    // Choose a value (6 = half) and type letters. A duration starts input.
    let parts = [("e g", "c"), ("c d", "c"), ("g b", "e"), ("c g", "c")];
    for (i, (bar1, bar2)) in parts.iter().enumerate() {
        let b = block_of_section(&ed, &verse);
        click_bar(&mut ed, b, i, 0);
        begin(&mut ed, 6);
        letters(&mut ed, bar1);
        value(&mut ed, 7);
        letters(&mut ed, bar2);
        plain(&mut ed, KeyCode::Escape);
        assert_eq!(
            notes(ed.doc.score(), &verse, &staves[i]).len(),
            3,
            "staff {i}"
        );
    }
    // A second voice in the alto: Shift+Alt+2, then two quarters and a half.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 1, 0);
    begin(&mut ed, 5);
    keys(&mut ed, KeyCode::Digit(2), true, false, true);
    letters(&mut ed, "a b");
    value(&mut ed, 6);
    letters(&mut ed, "c");
    plain(&mut ed, KeyCode::Escape);
    let v2 = voice(ed.doc.score(), &verse, &staves[1], 1);
    assert_eq!(
        v2.iter().filter(|e| !e.notes.is_empty()).count(),
        3,
        "{v2:?}"
    );
    // Lyrics under the soprano and the bass.
    for staff in [&staves[0], &staves[3]] {
        let ids = notes(ed.doc.score(), &verse, staff);
        let b = block_of_section(&ed, &verse);
        click_event(&mut ed, b, &ids[0]);
        cmd(&mut ed, 'l');
        type_text(&mut ed, &["Now ", "the ", "day"]);
        let _ = ed.update(Message::Popover(PopoverMessage::Submit));
        let with = ed.doc.score().sections[&verse]
            .lyrics
            .iter()
            .filter(|l| ids.contains(&l.event))
            .count();
        assert_eq!(with, 3);
    }
    // An accent (Alt+A or `, then A) and a key change from Alt+K.
    let ids = notes(ed.doc.score(), &verse, &staves[0]);
    let b = block_of_section(&ed, &verse);
    click_event(&mut ed, b, &ids[2]);
    if profile == Profile::FinaleLaptop {
        plain(&mut ed, KeyCode::Symbol('`'));
    } else {
        keys(&mut ed, KeyCode::Letter('a'), false, false, true);
    }
    letters(&mut ed, "a");
    let e = voice(ed.doc.score(), &verse, &staves[0], 0)
        .iter()
        .find(|e| e.id == ids[2])
        .unwrap();
    assert_eq!(e.articulations, [notare_model::Articulation::Accent]);
    keys(&mut ed, KeyCode::Letter('k'), false, false, true);
    let _ = ed.update(Message::Popover(PopoverMessage::Pick(8)));
    assert_eq!(ed.doc.score().sections[&verse].key_changes.len(), 1);

    // A second section and a linked repeat, so the arrangement reads
    // Verse, Verse (2), Amen.
    let _ = ed.update(Message::Section(SectionMessage::SelectEntry(0)));
    let _ = ed.update(Message::Section(SectionMessage::Entry(
        EntryAction::LinkedRepeat,
    )));
    let _ = ed.update(Message::Section(SectionMessage::SelectEntry(1)));
    let _ = ed.update(Message::Section(SectionMessage::NewName("Amen".into())));
    let _ = ed.update(Message::Section(SectionMessage::Add));
    let amen = ed.selected_section().unwrap().to_owned();
    for (i, pitch) in ["f", "c", "a", "f"].iter().enumerate() {
        let b = block_of_section(&ed, &amen);
        click_bar(&mut ed, b, i, 0);
        begin(&mut ed, 7);
        letters(&mut ed, pitch);
        plain(&mut ed, KeyCode::Escape);
        assert_eq!(notes(ed.doc.score(), &amen, &staves[i]).len(), 1);
    }
    assert_eq!(ed.doc.score().arrangement.len(), 3);

    // A view for the women's voices.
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
    assert_eq!(ed.doc.score().views[0].instruments.len(), 2);

    let score = round_trip(&mut ed, &format!("evening-hymn-{profile:?}.notare.json"));
    assert_eq!(score.instruments.len(), 4);
    let _ = ed.update(Message::Zoom(ZoomMessage::FitWidth));
    assert!(
        ink(
            &board_painter(&ed),
            1200,
            900,
            &format!("choir-board-{profile:?}")
        ) > 3000
    );
    let _ = ed.update(Message::Mode(Mode::Preview));
    let _ = ed.update(Message::Preview(PreviewMessage::Target(Some(view))));
    let preview = ed
        .preview_painter(crate::painter::Palette::new(ed.look()))
        .expect("Preview laid out");
    assert!(ink(&preview, 900, 900, &format!("choir-preview-{profile:?}")) > 2000);
}

pub(crate) fn keys(ed: &mut Editor, code: KeyCode, shift: bool, command: bool, alt: bool) {
    send(
        ed,
        KeyPress::with(
            code,
            Mods {
                shift,
                command,
                alt,
            },
        ),
    );
}

/// The Phase 2.6 gate's second half: the choir score with Sibelius's
/// default keys only (the lead sheet above already uses them).
#[test]
fn a_four_part_choir_score_with_sibelius_keys() {
    let mut ed = editor(Template::ChoirSatb);
    assert_eq!(ed.input.prefs.profile, Profile::Sibelius);
    let verse = ed.selected_section().unwrap().to_owned();
    let staves: Vec<String> = ed
        .doc
        .score()
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .collect();
    // Soprano: N, half notes E G, a whole C; a slur over the first bar
    // (S starts it, it grows with each note).
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    pad(&mut ed, 5);
    letters(&mut ed, "e");
    plain(&mut ed, KeyCode::Letter('s'));
    letters(&mut ed, "g");
    keys(&mut ed, KeyCode::Letter('s'), true, false, false);
    pad(&mut ed, 6);
    letters(&mut ed, "c");
    plain(&mut ed, KeyCode::Escape);
    plain(&mut ed, KeyCode::Escape);
    assert_eq!(notes(ed.doc.score(), &verse, &staves[0]).len(), 3);
    assert_eq!(ed.doc.score().sections[&verse].lines.len(), 1);
    // Alto: the same rhythm typed once, then R repeats the whole note.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 1, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    pad(&mut ed, 5);
    letters(&mut ed, "c d");
    pad(&mut ed, 6);
    letters(&mut ed, "c");
    plain(&mut ed, KeyCode::Letter('r'));
    plain(&mut ed, KeyCode::Escape);
    assert_eq!(notes(ed.doc.score(), &verse, &staves[1]).len(), 4);
    // Ctrl+Backspace takes the repeated bar away again.
    keys(&mut ed, KeyCode::Backspace, false, true, false);
    assert_eq!(notes(ed.doc.score(), &verse, &staves[1]).len(), 3);
    // Tenor and bass, with a flat from the Keypad and an octave down.
    for (i, (bar1, bar2)) in [(2, ("g b", "e")), (3, ("c g", "c"))] {
        let b = block_of_section(&ed, &verse);
        click_bar(&mut ed, b, i, 0);
        plain(&mut ed, KeyCode::Letter('n'));
        pad(&mut ed, 5);
        letters(&mut ed, bar1);
        pad(&mut ed, 6);
        letters(&mut ed, bar2);
        plain(&mut ed, KeyCode::Escape);
        assert_eq!(
            notes(ed.doc.score(), &verse, &staves[i]).len(),
            3,
            "staff {i}"
        );
    }
    // A second voice in the alto: Alt+2, two quarters and a half.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 1, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    alt(&mut ed, 2);
    pad(&mut ed, 4);
    letters(&mut ed, "a b");
    pad(&mut ed, 5);
    letters(&mut ed, "c");
    plain(&mut ed, KeyCode::Escape);
    let v2 = voice(ed.doc.score(), &verse, &staves[1], 1);
    assert_eq!(
        v2.iter().filter(|e| !e.notes.is_empty()).count(),
        3,
        "{v2:?}"
    );
    // Lyrics under the soprano and the bass.
    for staff in [&staves[0], &staves[3]] {
        let ids = notes(ed.doc.score(), &verse, staff);
        let b = block_of_section(&ed, &verse);
        click_event(&mut ed, b, &ids[0]);
        cmd(&mut ed, 'l');
        type_text(&mut ed, &["Now ", "the ", "day"]);
        let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    }
    assert_eq!(ed.doc.score().sections[&verse].lyrics.len(), 6);
    // A Rehearsal Mark, a key change from the K popover's list and an
    // articulation from the F10 layout.
    let ids = notes(ed.doc.score(), &verse, &staves[0]);
    let b = block_of_section(&ed, &verse);
    click_event(&mut ed, b, &ids[2]);
    plain(&mut ed, KeyCode::Letter('k'));
    assert_eq!(
        ed.text_entry.as_ref().map(|t| t.popover),
        Some(Popover::Key)
    );
    let _ = ed.update(Message::Popover(PopoverMessage::Pick(8)));
    assert_eq!(ed.doc.score().sections[&verse].key_changes.len(), 1);
    plain(&mut ed, KeyCode::F(10));
    pad(&mut ed, 6);
    plain(&mut ed, KeyCode::F(7));
    assert_eq!(
        voice(ed.doc.score(), &verse, &staves[0], 0)
            .iter()
            .find(|e| e.id == ids[2])
            .unwrap()
            .articulations,
        [notare_model::Articulation::Fermata]
    );
    let score = round_trip(&mut ed, "evening-hymn-sibelius.notare.json");
    assert_eq!(score.instruments.len(), 4);
    let _ = ed.update(Message::Zoom(ZoomMessage::FitWidth));
    assert!(ink(&board_painter(&ed), 1200, 900, "choir-sibelius-board") > 3000);
}

/// Sibelius's window keys, and the keys that no longer do what they did.
#[test]
fn sibelius_window_keys() {
    let mut ed = editor(Template::LeadSheet);
    ed.prefs.arrangement_panel = true;
    // Comma opens the Command palette; Ctrl+Shift+K no longer does.
    keys(&mut ed, KeyCode::Letter('k'), true, true, false);
    assert!(ed.shell.palette.is_none());
    plain(&mut ed, KeyCode::Escape);
    plain(&mut ed, KeyCode::Symbol(','));
    assert!(ed.shell.palette.is_some());
    plain(&mut ed, KeyCode::Escape);
    // F9 is a Keypad layout; Ctrl+Alt+N is the Arrangement panel.
    let before = ed.prefs.arrangement_panel;
    plain(&mut ed, KeyCode::F(9));
    assert_eq!(ed.prefs.arrangement_panel, before);
    keys(&mut ed, KeyCode::Letter('n'), false, true, true);
    assert_eq!(ed.prefs.arrangement_panel, !before);
    keys(&mut ed, KeyCode::Letter('n'), false, true, true);
    // Ctrl+Shift+P has no meaning here.
    keys(&mut ed, KeyCode::Letter('p'), true, true, false);
    assert_eq!(ed.mode, Mode::Edit);
    // Type three notes; Ctrl+Shift+Z lists them, newest first.
    plain(&mut ed, KeyCode::Letter('n'));
    letters(&mut ed, "c d e");
    plain(&mut ed, KeyCode::Escape);
    keys(&mut ed, KeyCode::Letter('z'), true, true, false);
    let list = ed.shell.list.clone().expect("undo history");
    assert_eq!(list.items.len(), 3);
    // Choosing the second undoes back to it.
    let _ = ed.update(Message::Overlay(OverlayMessage::ListMove(1)));
    let _ = ed.update(Message::Overlay(OverlayMessage::ListSubmit));
    let verse = ed.selected_section().unwrap().to_owned();
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), 1);
    // Ctrl+Y still redoes.
    cmd(&mut ed, 'y');
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), 2);
    // Ctrl+F finds a section by name; Ctrl+G finds the next.
    cmd(&mut ed, 'f');
    assert!(ed.shell.find.is_some());
    let _ = ed.update(Message::Overlay(OverlayMessage::FindQuery("verse".into())));
    let _ = ed.update(Message::Overlay(OverlayMessage::FindSubmit));
    assert!(ed.status.contains("Section"), "{}", ed.status);
    plain(&mut ed, KeyCode::Escape);
    assert!(ed.shell.find.is_none());
    cmd(&mut ed, 'g');
    assert!(ed.status.contains("1 of 1"), "{}", ed.status);
    // Ctrl+1 is 100%; Ctrl+0 fits the section.
    keys(&mut ed, KeyCode::Digit(1), false, true, false);
    assert!((ed.camera.zoom - 1.0).abs() < 1e-6);
    keys(&mut ed, KeyCode::Digit(0), false, true, false);
    assert!((ed.camera.zoom - 1.0).abs() > 1e-6);
    // Ctrl+A selects the section as a passage.
    cmd(&mut ed, 'a');
    assert!(ed.input.cursor.range.is_some());
    assert!(!ed.marks().ranges.is_empty());
}

/// Finale's window keys, prompts and options.
#[test]
fn finale_window_keys() {
    let mut ed = editor(Template::LeadSheet);
    let _ = ed.update(Message::Run(Cmd::KeyMap(Profile::FinaleLaptop)));
    assert_eq!(ed.prefs.keyboard, "finale-laptop");
    let _ = ed.update(Message::Run(Cmd::KeyMap(Profile::FinaleSimple)));
    assert_eq!(ed.prefs.keyboard, "finale");
    assert!(ed.status.contains("Laptop"), "{}", ed.status);
    // F9 is the Arrangement panel; Ctrl+Shift+K the palette.
    let before = ed.prefs.arrangement_panel;
    plain(&mut ed, KeyCode::F(9));
    assert_eq!(ed.prefs.arrangement_panel, !before);
    keys(&mut ed, KeyCode::Letter('k'), true, true, false);
    assert!(ed.shell.palette.is_some());
    plain(&mut ed, KeyCode::Escape);
    // Alt+E respells rather than making endings.
    let verse = ed.selected_section().unwrap().to_owned();
    begin(&mut ed, 5);
    letters(&mut ed, "c");
    plain(&mut ed, KeyCode::Symbol('='));
    keys(&mut ed, KeyCode::Letter('e'), false, false, true);
    let first = |ed: &Editor| voice(ed.doc.score(), &verse, "s-voice", 0)[0].clone();
    assert_eq!(
        first(&ed).notes[0].pitch().unwrap().step,
        notare_model::Step::D
    );
    assert!(ed.shell.find.is_none());
    // Alt+C opens the clefs.
    keys(&mut ed, KeyCode::Letter('c'), false, false, true);
    assert_eq!(
        ed.text_entry.as_ref().map(|t| t.popover),
        Some(Popover::Clef)
    );
    plain(&mut ed, KeyCode::Escape);
    assert!(ed.input.active, "the caret stays");
    // Alt+9 asks for a ratio and starts the tuplet on the note just typed.
    keys(&mut ed, KeyCode::Digit(9), false, false, true);
    let _ = ed.update(Message::Popover(PopoverMessage::Input("nonsense".into())));
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    assert!(ed.text_entry.is_some(), "it asks again");
    enter_text(&mut ed, "5:4");
    let tuplets = &ed.doc.score().sections[&verse].staves["s-voice"].tuplets;
    assert_eq!(tuplets[0].ratio, [5, 4]);
    // Undo after Alt+G brings the note back and forgets the grace note.
    letters(&mut ed, "e f g a");
    letters(&mut ed, "c");
    let count = notes(ed.doc.score(), &verse, "s-voice").len();
    keys(&mut ed, KeyCode::Letter('g'), false, false, true);
    cmd(&mut ed, 'z');
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), count);
    letters(&mut ed, "d");
    let v = voice(ed.doc.score(), &verse, "s-voice", 0);
    assert!(v.iter().all(|e| e.grace.is_none()));
    // Ctrl+Shift+Z lists the edits; Ctrl+F is free until ties can flip.
    keys(&mut ed, KeyCode::Letter('z'), true, true, false);
    assert!(ed.shell.list.is_some());
    plain(&mut ed, KeyCode::Escape);
    cmd(&mut ed, 'f');
    assert!(ed.shell.find.is_none());
    // The ribbon's 128th works in every key map.
    let _ = ed.update(Message::Run(Cmd::Duration(8)));
    assert_eq!(ed.input.next.duration, Fraction::new(1, 128));
    // Duration keys can enter notes.
    let _ = ed.update(Message::Run(Cmd::DurationCommits));
    let count = notes(ed.doc.score(), &verse, "s-voice").len();
    value(&mut ed, 5);
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), count + 1);
}

/// Every value from a double whole to a 128th, as notes and rests, beamed
/// and alone, is drawn with its own glyph.
#[test]
fn every_duration_is_drawn() {
    let mut ed = editor(Template::LeadSheet);
    ed.input.prefs.profile = Profile::FinaleLaptop;
    let _ = ed.update(Message::Section(SectionMessage::Time(4, 2)));
    let verse = ed.selected_section().unwrap().to_owned();
    for n in (0..=8).rev() {
        plain(&mut ed, KeyCode::Digit(n));
        letters(&mut ed, "c");
        plain(&mut ed, KeyCode::Tab);
    }
    for n in [2, 1, 0] {
        plain(&mut ed, KeyCode::Digit(n));
        letters(&mut ed, "d e f g");
    }
    let score = round_trip(&mut ed, "durations.notare.json");
    let v = voice(&score, &verse, "s-voice", 0);
    assert_eq!(v[0].dur, Fraction::new(2, 1));
    assert!(v.iter().any(|e| e.dur == Fraction::new(1, 128)));
    let list = notare_layout::layout(&score, &notare_layout::Options::default()).display_list;
    let glyphs = format!("{:?}", list.items);
    // A double whole note, then 64th and 128th rests and flags. (A rest that
    // fills the bar is a whole rest, whatever its length.)
    let drawn = |code: u32| glyphs.contains(&code.to_string());
    for code in [0xE0A0, 0xE4E9, 0xE4EA] {
        assert!(drawn(code), "{code:X} is not drawn");
    }
    for flag in [0xE246, 0xE248] {
        assert!(drawn(flag) || drawn(flag + 1), "{flag:X} is not drawn");
    }
    let _ = ed.update(Message::Zoom(ZoomMessage::FitWidth));
    assert!(ink(&board_painter(&ed), 1600, 700, "durations") > 1000);
}

#[test]
fn fast_typing_in_the_lyrics_box_keeps_syllables_apart() {
    let mut ed = editor(Template::LeadSheet);
    let verse = ed.selected_section().unwrap().to_owned();
    plain(&mut ed, KeyCode::Letter('n'));
    letters(&mut ed, "c d e");
    plain(&mut ed, KeyCode::Escape);
    let ids = notes(ed.doc.score(), &verse, "s-voice");
    let block = block_of_section(&ed, &verse);
    click_event(&mut ed, block, &ids[0]);
    cmd(&mut ed, 'l');
    // Keys typed before the box is drawn again arrive on top of the
    // syllable that already moved on.
    for value in ["l", "la", "la-", "la-l", "la-la", "la-la ", "la-la t"] {
        let _ = ed.update(Message::Popover(PopoverMessage::Input(value.into())));
    }
    let _ = ed.update(Message::Popover(PopoverMessage::Submit));
    let lyrics: Vec<_> = ed.doc.score().sections[&verse]
        .lyrics
        .iter()
        .map(|l| (l.text.as_str(), l.syllabic))
        .collect();
    use notare_model::Syllabic::*;
    assert_eq!(
        lyrics,
        [("la", Some(Begin)), ("la", Some(End)), ("t", Some(Single))]
    );
}

/// The entry fixes from trying Phase 2.6 with Sibelius keys: new sections
/// have four bars and take the caret, N starts in the selected section, a
/// pick-up moves the caret to it, the last bar stays full, and bars can be
/// selected, copied, pasted and cleared.
#[test]
fn sections_bars_and_the_clipboard() {
    use notare_engine::bars::section_bars;
    let mut ed = editor(Template::LeadSheet);
    let verse = ed.selected_section().unwrap().to_owned();
    assert_eq!(section_bars(&ed.doc.score().sections[&verse]).len(), 4);

    // Type into the verse, then add a chorus: it has four bars, and N
    // starts there rather than where the verse left off.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    letters(&mut ed, "c d");
    plain(&mut ed, KeyCode::Escape);
    plain(&mut ed, KeyCode::Escape);
    let _ = ed.update(Message::Section(SectionMessage::NewName("Chorus".into())));
    let _ = ed.update(Message::Section(SectionMessage::Add));
    let chorus = ed.selected_section().unwrap().to_owned();
    assert_ne!(chorus, verse);
    assert_eq!(section_bars(&ed.doc.score().sections[&chorus]).len(), 4);
    plain(&mut ed, KeyCode::Letter('n'));
    assert!(ed.input.active);
    assert_eq!(ed.input.cursor.caret.as_ref().unwrap().loc.section, chorus);
    plain(&mut ed, KeyCode::Escape);

    // Selecting the verse again: N starts in the verse.
    let b = block_of_section(&ed, &verse);
    let _ = ed.update(Message::Section(SectionMessage::SelectBlock(b)));
    plain(&mut ed, KeyCode::Escape);
    plain(&mut ed, KeyCode::Letter('n'));
    assert_eq!(ed.input.cursor.caret.as_ref().unwrap().loc.section, verse);
    plain(&mut ed, KeyCode::Escape);

    // An eighth-note pick-up in the chorus moves the caret to its start.
    let b = block_of_section(&ed, &chorus);
    let _ = ed.update(Message::Section(SectionMessage::SelectBlock(b)));
    let _ = ed.update(Message::Section(SectionMessage::Pickup(1, 8)));
    let s = &ed.doc.score().sections[&chorus];
    assert_eq!(s.pickup, Some(Fraction::new(1, 8)));
    let bars = section_bars(s);
    assert_eq!(bars.len(), 5, "the pick-up and four full bars");
    let caret = ed.input.cursor.caret.clone().unwrap();
    assert_eq!(
        (caret.loc.section.as_str(), caret.at),
        (chorus.as_str(), Fraction::ZERO)
    );

    // The last bar stays full: a quarter typed into bar 4 leaves rests.
    let b = block_of_section(&ed, &chorus);
    click_bar(&mut ed, b, 0, 4);
    plain(&mut ed, KeyCode::Letter('n'));
    pad(&mut ed, 4);
    letters(&mut ed, "e");
    plain(&mut ed, KeyCode::Escape);
    plain(&mut ed, KeyCode::Escape);
    let bars = section_bars(&ed.doc.score().sections[&chorus]);
    assert_eq!(bars.len(), 5);
    assert!(!bars[4].is_short(), "{bars:?}");

    // Click bar 1 of the verse to select it; copy it into bar 3; Delete
    // clears bar 3 again.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 0);
    let range = ed.input.cursor.range.clone().expect("the bar is selected");
    assert_eq!(
        (range.from, range.to),
        (Fraction::ZERO, Fraction::new(1, 1))
    );
    cmd(&mut ed, 'c');
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 2);
    cmd(&mut ed, 'v');
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), 4);
    let range = ed
        .input
        .cursor
        .range
        .clone()
        .expect("the pasted bar is selected");
    assert_eq!(range.from, Fraction::new(2, 1));
    plain(&mut ed, KeyCode::Delete);
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), 2);
    assert_eq!(section_bars(&ed.doc.score().sections[&verse]).len(), 4);
    assert!(notare_model::validate(ed.doc.score()).is_empty());
}

/// Select the last two bars, press Alt+E, ask for two endings: the bars
/// become two alternate endings that each start with a copy of them.
#[test]
fn last_bars_become_alternate_endings() {
    let mut ed = editor(Template::LeadSheet);
    let verse = ed.selected_section().unwrap().to_owned();
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    pad(&mut ed, 6);
    letters(&mut ed, "c d e f");
    plain(&mut ed, KeyCode::Escape);
    plain(&mut ed, KeyCode::Escape);
    // Bars 3 and 4: a click, then a Shift-click.
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 2);
    let (x, y) = bar_point(&ed, b, 0, 3);
    click_board(&mut ed, x, y, true);
    let range = ed.input.cursor.range.clone().expect("two bars");
    assert_eq!(
        (range.from, range.to),
        (Fraction::new(2, 1), Fraction::new(4, 1))
    );
    // A right-click on one of them keeps both selected.
    let (x, y) = bar_point(&ed, b, 0, 2);
    let (sx, sy) = ed.camera.to_screen(x, y);
    let _ = ed.update(Message::Surface(SurfaceEvent::Pressed {
        at: Point::new(sx, sy),
        button: mouse::Button::Right,
        modifiers: Modifiers::empty(),
    }));
    assert_eq!(ed.input.cursor.range, Some(range));
    let _ = ed.update(Message::Overlay(OverlayMessage::Dismiss));
    assert!(ed.can(crate::commands::Cmd::MakeEndings));
    keys(&mut ed, KeyCode::Letter('e'), false, false, true);
    assert!(ed.shell.find.as_ref().is_some_and(|f| f.endings));
    let _ = ed.update(Message::Overlay(OverlayMessage::FindQuery("2".into())));
    let _ = ed.update(Message::Overlay(OverlayMessage::FindSubmit));
    let score = ed.doc.score();
    let endings: Vec<_> = score
        .sections
        .values()
        .filter(|s| s.ending_of.as_deref() == Some(verse.as_str()))
        .collect();
    assert_eq!(endings.len(), 2);
    for e in endings {
        let v = &e.staves["s-voice"].voices[0];
        assert_eq!(v.iter().filter(|e| !e.notes.is_empty()).count(), 2);
    }
    assert_eq!(notes(score, &verse, "s-voice").len(), 2);
    assert_eq!(score.arrangement.len(), 4);
    assert!(notare_model::validate(score).is_empty());
    // The first ending is selected, with the caret at its start.
    let first = ed.selected_section().unwrap();
    assert_eq!(score.sections[first].ending_number, Some(1));
    // Duplicate on an ending adds a third ending to the verse.
    let _ = ed.run(crate::commands::Cmd::Duplicate);
    let score = ed.doc.score();
    let endings = score
        .sections
        .values()
        .filter(|s| s.ending_of.as_deref() == Some(verse.as_str()))
        .count();
    assert_eq!(endings, 3);
    assert_eq!(score.arrangement.len(), 6);
    // The menu for a section's empty space offers Delete section.
    assert!(
        ed.context_commands(false, false)
            .contains(&Some(crate::commands::Cmd::DeleteSection))
    );
    let endings_of = |ed: &Editor| {
        ed.doc
            .score()
            .sections
            .values()
            .filter(|s| s.ending_of.as_deref() == Some(verse.as_str()))
            .count()
    };
    // Deleting one of three endings just deletes it.
    let _ = ed.run(crate::commands::Cmd::DeleteSection);
    assert_eq!(endings_of(&ed), 2);
    // Deleting one of two asks; merging leaves the verse with its four
    // bars again and no endings.
    let ending = ed
        .doc
        .score()
        .sections
        .iter()
        .find(|(_, s)| s.ending_of.as_deref() == Some(verse.as_str()))
        .map(|(id, _)| id.clone())
        .unwrap();
    let b = block_of_section(&ed, &ending);
    let _ = ed.update(Message::Section(SectionMessage::SelectBlock(b)));
    let _ = ed.run(crate::commands::Cmd::DeleteSection);
    assert!(
        ed.shell.list.is_some(),
        "asks what to do with the other ending"
    );
    assert_eq!(endings_of(&ed), 2);
    let _ = ed.update(Message::Overlay(OverlayMessage::ListPick(0)));
    assert_eq!(endings_of(&ed), 0);
    assert_eq!(ed.doc.score().arrangement.len(), 1);
    assert_eq!(notes(ed.doc.score(), &verse, "s-voice").len(), 4);
    assert!(notare_model::validate(ed.doc.score()).is_empty());
}

/// A triplet made with Ctrl+3 after a slur fills its three places, typed
/// or clicked.
#[test]
fn a_triplet_after_a_slur() {
    triplet_after_a_slur(false);
    triplet_after_a_slur(true);
}

fn triplet_after_a_slur(mouse_entry: bool) {
    let mut ed = editor(Template::LeadSheet);
    let verse = ed.selected_section().unwrap().to_owned();
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    pad(&mut ed, 4);
    letters(&mut ed, "c");
    plain(&mut ed, KeyCode::Letter('s'));
    pad(&mut ed, 3);
    letters(&mut ed, "d");
    keys(&mut ed, KeyCode::Digit(3), false, true, false);
    if mouse_entry {
        // Two clicks at the caret, as mouse entry places notes.
        for _ in 0..2 {
            let b = block_of_section(&ed, &verse);
            let blk = &ed.board.blocks[b];
            let strip = blk.strip.as_ref().unwrap();
            let (ox, oy) = blk.strip_origin();
            let at = ed.input.cursor.caret.as_ref().unwrap().at;
            let x = crate::board::x_of(&strip.map, at).unwrap() + 0.2;
            let y = strip.map.staves[0].top + 1.0;
            click_board(&mut ed, ox + x, oy + y, false);
        }
    } else {
        letters(&mut ed, "e");
        letters(&mut ed, "f");
    }
    let got: Vec<_> = voice(ed.doc.score(), &verse, "s-voice", 0)
        .iter()
        .map(|e| (e.at, e.dur, e.notes.len()))
        .collect();
    assert_eq!(
        got[..4],
        [
            (Fraction::new(0, 1), Fraction::new(1, 4), 1),
            (Fraction::new(1, 4), Fraction::new(1, 12), 1),
            (Fraction::new(1, 3), Fraction::new(1, 12), 1),
            (Fraction::new(5, 12), Fraction::new(1, 12), 1),
        ],
        "mouse: {mouse_entry} {got:?}"
    );
}

/// Undo and redo take the caret with them, and selecting a section takes
/// the caret there.
#[test]
fn the_caret_follows_undo_redo_and_the_selected_section() {
    let mut ed = editor(Template::LeadSheet);
    let verse = ed.selected_section().unwrap().to_owned();
    let b = block_of_section(&ed, &verse);
    click_bar(&mut ed, b, 0, 0);
    plain(&mut ed, KeyCode::Letter('n'));
    letters(&mut ed, "c d e");
    cmd(&mut ed, 'z');
    assert_eq!(
        ed.input.cursor.caret.as_ref().unwrap().at,
        Fraction::new(1, 2)
    );
    cmd(&mut ed, 'y');
    assert_eq!(
        ed.input.cursor.caret.as_ref().unwrap().at,
        Fraction::new(3, 4)
    );
    cmd(&mut ed, 'z');
    // The corrected third note goes straight after the second.
    letters(&mut ed, "f");
    let got: Vec<_> = voice(ed.doc.score(), &verse, "s-voice", 0)
        .iter()
        .filter(|e| !e.notes.is_empty())
        .map(|e| e.at)
        .collect();
    assert_eq!(
        got,
        [
            Fraction::new(0, 1),
            Fraction::new(1, 4),
            Fraction::new(1, 2)
        ]
    );
    // A new chorus, then the verse again: the caret goes with the section,
    // even in note input.
    plain(&mut ed, KeyCode::Escape);
    let _ = ed.update(Message::Section(SectionMessage::NewName("Chorus".into())));
    let _ = ed.update(Message::Section(SectionMessage::Add));
    let chorus = ed.selected_section().unwrap().to_owned();
    plain(&mut ed, KeyCode::Letter('n'));
    assert!(ed.input.active);
    let b = block_of_section(&ed, &verse);
    let _ = ed.update(Message::Section(SectionMessage::SelectBlock(b)));
    let caret = ed.input.cursor.caret.clone().unwrap();
    assert_eq!(
        (caret.loc.section.as_str(), caret.at),
        (verse.as_str(), Fraction::ZERO)
    );
    assert!(ed.input.active);
    let b = block_of_section(&ed, &chorus);
    let _ = ed.update(Message::Section(SectionMessage::SelectBlock(b)));
    assert_eq!(ed.input.cursor.caret.as_ref().unwrap().loc.section, chorus);
}

/// A triplet after a pick-up and a slur keeps its three notes as one
/// triplet.
#[test]
fn a_triplet_after_a_pickup_and_a_slur() {
    let mut ed = editor(Template::LeadSheet);
    let verse = ed.selected_section().unwrap().to_owned();
    let _ = ed.update(Message::Section(SectionMessage::Pickup(1, 8)));
    plain(&mut ed, KeyCode::Letter('n'));
    pad(&mut ed, 3);
    letters(&mut ed, "c");
    pad(&mut ed, 4);
    letters(&mut ed, "d");
    pad(&mut ed, 3);
    plain(&mut ed, KeyCode::Letter('s'));
    letters(&mut ed, "e");
    keys(&mut ed, KeyCode::Digit(3), false, true, false);
    letters(&mut ed, "f");
    letters(&mut ed, "g");
    plain(&mut ed, KeyCode::Escape);
    let s = &ed.doc.score().sections[&verse];
    let staff = &s.staves["s-voice"];
    assert_eq!(staff.tuplets.len(), 1, "one triplet");
    let t = &staff.tuplets[0];
    let v = &staff.voices[0];
    let start = v.iter().position(|e| e.id == t.from).unwrap();
    let end = v.iter().position(|e| e.id == t.to).unwrap();
    assert_eq!(end - start, 2, "three notes in the triplet");
    assert!(
        v[start..=end]
            .iter()
            .all(|e| e.dur == Fraction::new(1, 12) && !e.notes.is_empty())
    );
    assert_eq!(s.lines.len(), 1, "the slur stays");
    ink(&board_painter(&ed), 1200, 600, "triplet-pickup-slur");
}

/// The pick-up offers plain values with a dot, and the Keypad leaves the
/// keys under its wide 0 and tall + and Enter empty.
#[test]
fn pickup_parts_and_keypad_spans() {
    use crate::ui::pickup_parts;
    assert_eq!(pickup_parts(Fraction::new(1, 4)), Some((4, false)));
    assert_eq!(pickup_parts(Fraction::new(3, 8)), Some((4, true)));
    assert_eq!(pickup_parts(Fraction::new(3, 32)), Some((16, true)));
    assert_eq!(pickup_parts(Fraction::new(5, 8)), None);
    for profile in Profile::ALL {
        let grids = match &crate::keymaps::of(profile).keypad {
            Keypad::Layouts(grid) => PadLayout::ALL.map(grid).to_vec(),
            Keypad::Single(_, grid) => vec![grid()],
        };
        for g in grids {
            assert!(g[2][3].is_none() && g[4][3].is_none() && g[4][1].is_none());
        }
    }
}

/// Buttons do what they say whichever Keypad layout is up, and in the way of
/// the chosen key map.
#[test]
fn buttons_do_not_depend_on_the_keypad_layout() {
    for profile in Profile::ALL {
        for layout in PadLayout::ALL {
            for mac in [false, true] {
                let mut ed = editor(Template::LeadSheet);
                let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
                ed.input.prefs.mac_keypad = mac;
                let _ = ed.update(Message::Input(InputMessage::Toggle));
                ed.input.layout = layout;
                let _ = ed.update(Message::Run(Cmd::Duration(2)));
                assert_eq!(ed.input.next.duration, Fraction::new(1, 4));
                let _ = ed.update(Message::Key(KeyPress::plain(KeyCode::Letter('c'))));
                let _ = ed.update(Message::Run(Cmd::Accent));
                if profile.latches() {
                    // Dorico chooses it for the notes to come.
                    assert!(ed.is_on(Cmd::Accent));
                    letters(&mut ed, "d");
                }
                let (section, event) = ed.input.cursor.selected.clone().expect("a note");
                let e = {
                    let s = &ed.doc.score().sections[&section];
                    let (staff, v, i) = notare_engine::edit::find_event(s, &event).unwrap();
                    s.staves[&staff].voices[v][i].clone()
                };
                assert_eq!(
                    e.articulations,
                    [notare_model::Articulation::Accent],
                    "{profile:?} {layout:?}"
                );
                assert_eq!(ed.input.layout, layout);
            }
        }
    }
}

/// A read-only file refuses Tab where it types a rest (Finale) and allows it
/// where it only moves the selection (Sibelius).
#[test]
fn a_read_only_file_refuses_every_editing_key() {
    for profile in Profile::ALL {
        let mut ed = editor(Template::LeadSheet);
        let _ = ed.update(Message::Input(InputMessage::Profile(profile)));
        let _ = ed.update(Message::Input(InputMessage::Toggle));
        for c in ['c', 'd'] {
            let _ = ed.update(Message::Key(KeyPress::plain(KeyCode::Letter(c))));
        }
        ed.input.stop();
        ed.read_only = true;
        let before = ed.doc.revision();
        for code in [
            KeyCode::Tab,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Delete,
            KeyCode::Letter('c'),
            KeyCode::Enter,
        ] {
            let _ = ed.update(Message::Key(KeyPress::plain(code)));
            assert_eq!(ed.doc.revision(), before, "{code:?} in {profile:?}");
        }
    }
}
