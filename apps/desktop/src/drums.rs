//! What drum staves add to the window: the list of drums beside the canvas
//! and the Drum map dialog.

use iced::widget::{Space, button, column, container, row, scrollable};
use iced::{Alignment, Element, Length, alignment::Vertical};
use notare_engine::edit::DRUM_POSITIONS;
use notare_engine::input::written_drums;
use notare_engine::percussion::{HEADS, SOUNDS, position_name};
use notare_model::{Drum, Notehead, StemDirection};

use crate::app::{DrumMapDraft, DrumMessage, Editor, Message};
use crate::commands::Cmd;
use crate::icons::{Glyph, Icon};
use crate::overlays;
use crate::ribbon::{Choice, choice};
use crate::style::{self, Btn, Look};
use crate::widgets::{self, body, caption, heading, hint, title};

/// The notehead a drum is written with, as a quarter note has it.
fn head_glyph(head: Option<Notehead>) -> Glyph {
    Glyph(match head {
        Some(Notehead::Cross) => '\u{E0A9}',
        Some(Notehead::CircleCross) => '\u{E0B3}',
        Some(Notehead::Diamond) => '\u{E0DB}',
        Some(Notehead::TriangleUp) => '\u{E0BE}',
        Some(Notehead::TriangleDown) => '\u{E0C7}',
        Some(Notehead::Square) => '\u{E0B9}',
        Some(Notehead::Slash) => '\u{E101}',
        _ => '\u{E0A4}',
    })
}

/// The drums of the staff the caret or selection is on, from the highest. A
/// click enters one at the caret.
pub fn list(editor: &Editor) -> Option<Element<'static, Message>> {
    let look = editor.look();
    let score = editor.doc.score();
    let staff = editor.input.kit(score)?;
    let now = editor.input.drum(score);
    let mut col = column![heading("Drums")].spacing(6);
    let mut rows = column![];
    for (id, drum) in written_drums(staff).into_iter().rev() {
        let on = now.as_deref() == Some(id);
        let kind = if on { Btn::RowActive } else { Btn::Row };
        let tint = widgets::tint(look, true, on);
        rows = rows.push(
            button(
                row![
                    widgets::glyph(head_glyph(drum.head), 22.0, 18.0, tint),
                    body(drum.name.clone()),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([3, 8])
            .style(style::button(look, kind))
            .on_press(Message::Drums(DrumMessage::Enter(id.to_owned()))),
        );
    }
    col = col.push(rows);
    let edit = editor
        .can(Cmd::DrumMap)
        .then_some(Message::Run(Cmd::DrumMap));
    Some(
        col.push(hint(look, "Click a drum to enter it at the caret."))
            .push(widgets::action(look, "Edit drum map…", edit))
            .into(),
    )
}

/// The widths of the dialog's columns: line, notehead, stem and sound. The
/// name takes the rest.
const COLUMNS: [f32; 4] = [172.0, 136.0, 112.0, 176.0];

/// The Drum map dialog.
pub fn dialog(editor: &Editor) -> Option<Element<'_, Message>> {
    let draft = editor.shell.drum_map.as_ref()?;
    let look = editor.look();
    let send = |m: DrumMessage| Message::Drums(m);
    let mut rows = column![].spacing(6);
    for (i, (id, drum)) in draft.drums.iter().enumerate() {
        let used = id.as_ref().is_some_and(|id| draft.used.contains(id));
        rows = rows.push(drum_row(look, draft, i, drum, used));
    }
    let [line, head, stem, sound] = COLUMNS;
    let names = row![
        caption(look, "Name").width(Length::Fill),
        caption(look, "Line or space").width(line),
        caption(look, "Notehead").width(head),
        caption(look, "Stem").width(stem),
        caption(look, "Sound").width(sound),
        Space::new().width(24),
    ]
    .spacing(6)
    // Beside the scrollbar, as the rows are.
    .padding([0, 12]);
    let mut col = column![
        title(format!("Drum map: {}", draft.instrument)),
        names,
        scrollable(container(rows).padding([0, 12]))
            .height(Length::Shrink)
            .style(style::scrollbars(look)),
        widgets::action(look, "Add drum", Some(send(DrumMessage::Add))),
    ]
    .spacing(10);
    if draft.used.is_empty() {
        col = col.push(hint(look, "Drums with their stems down go into voice 2."));
    } else {
        col = col.push(hint(
            look,
            "Drums with their stems down go into voice 2. Drums that the music uses \
             can't be removed.",
        ));
    }
    if let Some(error) = &draft.error {
        col = col.push(body(error.clone()).color(style::color(look.chrome.error)));
    }
    let save = button(body("Save"))
        .padding([5, 14])
        .style(style::button(look, Btn::Primary))
        .on_press(send(DrumMessage::Save));
    let col = col.push(
        row![
            widgets::fill(),
            widgets::action(look, "Cancel", Some(send(DrumMessage::Cancel))),
            save
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );
    let card = container(col)
        .padding(20)
        .width(900)
        .max_height(620)
        .style(style::floating(look));
    // A click beside it would lose the changes.
    Some(overlays::modal_that_stays(editor, card, Vertical::Top))
}

/// One drum of the dialog.
fn drum_row<'a>(
    look: Look,
    draft: &'a DrumMapDraft,
    i: usize,
    drum: &'a Drum,
    used: bool,
) -> Element<'a, Message> {
    let send = |m: DrumMessage| Message::Drums(m);
    let pick = |options: &[Choice<i32>], now: i32| {
        let found = options.iter().find(|c| c.value == now);
        found.cloned()
    };
    // Highest first, as on the staff.
    let lines: Vec<_> = DRUM_POSITIONS
        .rev()
        .map(|p| choice(i32::from(p), position_name(p, draft.lines)))
        .collect();
    let line_now = pick(&lines, drum.position.into());
    let heads: Vec<_> = (0..)
        .zip(HEADS)
        .map(|(n, (_, name))| choice(n, *name))
        .collect();
    let head = drum.head.unwrap_or(Notehead::Normal);
    let head_now = (0..).zip(HEADS).find(|(_, h)| h.0 == head).map(|h| h.0);
    let head_now = head_now.and_then(|n| pick(&heads, n));
    let stems = vec![choice(0, "Automatic"), choice(1, "Up"), choice(-1, "Down")];
    let stem_now = pick(
        &stems,
        match drum.stem {
            Some(StemDirection::Up) => 1,
            Some(StemDirection::Down) => -1,
            _ => 0,
        },
    );
    let mut sounds = vec![choice(-1, "None")];
    sounds.extend(SOUNDS.iter().map(|(n, name)| choice(i32::from(*n), *name)));
    let midi = drum.midi.map_or(-1, i32::from);
    // A sound that General MIDI has no name for.
    if midi >= 0 && !sounds.iter().any(|c| c.value == midi) {
        sounds.push(choice(midi, format!("Note {midi}")));
    }
    let sound_now = pick(&sounds, midi);
    let [line, notehead, stem, sound] = COLUMNS;
    let tint = widgets::tint(look, !used, false);
    row![
        widgets::field(look, "Name", &drum.name)
            .on_input(move |v| send(DrumMessage::Name(i, v)))
            .on_submit(send(DrumMessage::Save))
            .width(Length::Fill),
        widgets::dropdown(look, lines, line_now, move |c| {
            send(DrumMessage::Position(i, c.value as i8))
        })
        .width(line),
        widgets::dropdown(look, heads, head_now, move |c| {
            let head = HEADS[c.value as usize].0;
            let head = (head != Notehead::Normal).then_some(head);
            send(DrumMessage::Head(i, head))
        })
        .width(notehead),
        widgets::dropdown(look, stems, stem_now, move |c| {
            let stem = match c.value {
                1 => Some(StemDirection::Up),
                -1 => Some(StemDirection::Down),
                _ => None,
            };
            send(DrumMessage::Stem(i, stem))
        })
        .width(stem),
        widgets::dropdown(look, sounds, sound_now, move |c| {
            send(DrumMessage::Sound(i, u8::try_from(c.value).ok()))
        })
        .width(sound),
        button(widgets::icon(Icon::Trash2, 16.0, tint))
            .padding(4)
            .style(style::button(look, Btn::Ghost))
            .on_press_maybe((!used).then_some(send(DrumMessage::Remove(i)))),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}
