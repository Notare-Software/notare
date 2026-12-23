//! The Add Cue Notes dialog: the players who get the selected music as cue
//! notes.

use iced::widget::{button, checkbox, column, container, row, scrollable};
use iced::{Alignment, Element, Length, alignment::Vertical};

use crate::app::{CueMessage, Editor, Message};
use crate::overlays;
use crate::style::{self, Btn, text_size};
use crate::widgets::{self, body, hint, title};

/// The dialog, when it is open.
pub fn dialog(editor: &Editor) -> Option<Element<'_, Message>> {
    let draft = editor.shell.cues.as_ref()?;
    let look = editor.look();
    let mut rows = column![].spacing(8);
    for (i, (reader, ticked)) in draft.readers.iter().enumerate() {
        let label = if reader.rests {
            reader.name.clone()
        } else {
            format!("{} (plays here)", reader.name)
        };
        let tick = move |on| Message::Cues(CueMessage::Tick(i, on));
        rows = rows.push(
            checkbox(*ticked)
                .label(label)
                .on_toggle_maybe(reader.rests.then_some(tick))
                .text_size(text_size::BODY)
                .style(style::check(look)),
        );
    }
    let any = draft.readers.iter().any(|r| r.1);
    let save = button(body("Add"))
        .padding([5, 14])
        .style(style::button(look, Btn::Primary))
        .on_press_maybe(any.then_some(Message::Cues(CueMessage::Save)));
    let cancel = Some(Message::Cues(CueMessage::Cancel));
    let col = column![
        title("Add cue notes"),
        hint(
            look,
            "The selected music is shown small in the parts of the players you tick, \
             while they rest."
        ),
        scrollable(container(rows).padding([0, 12]).width(Length::Fill))
            .height(Length::Shrink)
            .style(style::scrollbars(look)),
        row![
            widgets::fill(),
            widgets::action(look, "Cancel", cancel),
            save
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(14);
    let card = container(col)
        .padding(20)
        .width(420)
        .max_height(560)
        .style(style::floating(look));
    Some(overlays::modal_that_stays(editor, card, Vertical::Top))
}
