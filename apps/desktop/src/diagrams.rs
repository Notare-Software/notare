//! The Chord Diagram dialog: shapes to pick from, and a fretboard to click
//! one on.

use iced::widget::{Space, button, canvas, checkbox, column, container, row};
use iced::{Alignment, Element, Length, Point, Rectangle, Size, alignment::Vertical, mouse};
use notare_engine::diagrams::{Shape, shape_for};
use notare_engine::edit::chord_text;

use crate::app::{DiagramDraft, DiagramMessage, Editor, FRETS, Message};
use crate::commands::Cmd;
use crate::icons::Icon;
use crate::overlays;
use crate::ribbon::choice;
use crate::style::{self, Btn, Look, text_size};
use crate::widgets::{self, body, caption, heading, hint, title};

/// The most shapes the dialog offers: one row of them.
const OFFERED: usize = 6;

/// A fretboard with a shape on it, the lowest string on the left.
struct Fretboard {
    shape: Shape,
    /// The first and last fret shown.
    frets: (u8, u8),
    ink: iced::Color,
    lines: iced::Color,
    /// Whether clicks put fingers on it.
    clicks: bool,
}

impl Fretboard {
    /// The left and top of the grid, and the room between strings and frets.
    /// Above it are the open and muted strings.
    fn grid(&self, size: Size) -> (f32, f32, f32, f32) {
        let strings = self.shape.frets.len().max(2) as f32;
        let rows = f32::from(self.frets.1 - self.frets.0 + 1);
        let fret = size.height / (rows + 1.2);
        let string = size.width / strings;
        (string / 2.0, fret, string, fret)
    }

    /// What a click at a place in the widget means.
    fn click(&self, at: Point, size: Size) -> Option<DiagramMessage> {
        let (_, top, string, fret) = self.grid(size);
        let strings = self.shape.frets.len();
        let from_left = (at.x / string).floor() as usize;
        let string = strings.checked_sub(from_left + 1)?;
        if at.y < top {
            return Some(DiagramMessage::Nut(string));
        }
        let row = ((at.y - top) / fret).floor() as u8;
        let fret = self.frets.0 + row;
        (fret <= self.frets.1).then_some(DiagramMessage::Fret(string, fret))
    }
}

impl canvas::Program<Message> for Fretboard {
    type State = ();

    fn update(
        &self,
        _state: &mut (),
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else {
            return None;
        };
        let at = cursor.position_in(bounds).filter(|_| self.clicks)?;
        let message = self.click(at, bounds.size())?;
        Some(canvas::Action::publish(Message::Diagram(message)).and_capture())
    }

    fn mouse_interaction(
        &self,
        _state: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.clicks && cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use canvas::{Path, Stroke};
        let size = bounds.size();
        let (left, top, string, fret) = self.grid(size);
        let strings = self.shape.frets.len();
        let (first, last) = self.frets;
        let right = left + string * strings.saturating_sub(1) as f32;
        let rows = last - first + 1;
        let bottom = top + f32::from(rows) * fret;
        let thin = (fret / 14.0).max(1.0);
        let dot = string.min(fret) * 0.36;
        let x = |s: usize| right - s as f32 * string;
        let y = |f: u8| top + (f32::from(f - first) + 0.5) * fret;
        let mut frame = canvas::Frame::new(renderer, size);
        let mut line = |a: Point, b: Point, width: f32, color| {
            let stroke = Stroke::default().with_width(width).with_color(color);
            frame.stroke(&Path::line(a, b), stroke);
        };
        for s in 0..strings {
            line(
                Point::new(x(s), top),
                Point::new(x(s), bottom),
                thin,
                self.lines,
            );
        }
        for r in 0..=rows {
            let y = top + f32::from(r) * fret;
            let nut = r == 0 && first == 1;
            let (width, color) = if nut {
                (thin * 3.0, self.ink)
            } else {
                (thin, self.lines)
            };
            line(Point::new(left, y), Point::new(right, y), width, color);
        }
        let shown = |f: u8| (first..=last).contains(&f);
        for barre in self.shape.barres.iter().filter(|b| shown(b.fret)) {
            let y = y(barre.fret);
            let end = |s: u8| Point::new(x(usize::from(s) - 1), y);
            line(end(barre.to), end(barre.from), dot * 1.5, self.ink);
        }
        for (s, f) in self.shape.frets.iter().enumerate() {
            let sign = Point::new(x(s), top * 0.5);
            let r = dot * 0.6;
            let width = thin * 1.5;
            match f {
                None => {
                    for way in [-1.0, 1.0] {
                        let a = Point::new(sign.x - r, sign.y - r * way);
                        let b = Point::new(sign.x + r, sign.y + r * way);
                        let stroke = Stroke::default().with_width(width).with_color(self.ink);
                        frame.stroke(&Path::line(a, b), stroke);
                    }
                }
                Some(0) => {
                    let stroke = Stroke::default().with_width(width).with_color(self.ink);
                    frame.stroke(&Path::circle(sign, r), stroke);
                }
                Some(f) if shown(*f) => {
                    frame.fill(&Path::circle(Point::new(x(s), y(*f)), dot), self.ink);
                }
                Some(_) => {}
            }
        }
        vec![frame.into_geometry()]
    }
}

/// A small picture of a shape, with its fret number below when it is up the
/// neck.
fn picture<'a>(look: Look, shape: &Shape, ink: iced::Color) -> Element<'a, Message> {
    let window = shape.window();
    let board = canvas(Fretboard {
        shape: shape.clone(),
        frets: window,
        ink,
        lines: style::color(look.chrome.text_secondary),
        clicks: false,
    })
    .width(11.0 * shape.frets.len() as f32)
    .height(70);
    let number = match window.0 {
        1 => String::new(),
        first => format!("{first}fr"),
    };
    column![board, caption(look, number)]
        .align_x(Alignment::Center)
        .into()
}

/// The selected Chord Symbol's diagram, for the Inspector, with a button to
/// change it.
pub fn card(editor: &Editor) -> Option<Element<'static, Message>> {
    if editor.selected_mark.is_none() || !editor.can(Cmd::ChordDiagram) {
        return None;
    }
    let look = editor.look();
    let (_, chord) = editor.current_chord()?;
    let mut shapes = row![].spacing(16);
    for (instrument, _) in editor.diagram_instruments() {
        let shape = shape_for(editor.doc.score(), instrument, chord);
        let ink = style::color(look.chrome.text);
        let picture = match shape {
            Some(shape) => picture(look, &shape, ink),
            None => hint(look, "No shape yet").into(),
        };
        shapes = shapes.push(column![caption(look, instrument.name.clone()), picture].spacing(6));
    }
    Some(
        column![
            heading(format!("Chord Diagram: {}", chord_text(chord))),
            shapes.wrap(),
            widgets::action(
                look,
                "Change Chord Diagram…",
                Some(Message::Run(Cmd::ChordDiagram))
            ),
        ]
        .spacing(8)
        .into(),
    )
}

/// The Chord Diagram dialog.
pub fn dialog(editor: &Editor) -> Option<Element<'_, Message>> {
    let draft = editor.shell.diagram.as_ref()?;
    let look = editor.look();
    let name = chord_text(&draft.chord);
    let mut col = column![title(format!("Chord Diagram: {name}"))].spacing(14);

    let instruments = editor.diagram_instruments();
    if instruments.len() > 1 {
        let all: Vec<_> = instruments
            .iter()
            .map(|(i, _)| choice(i.id.clone(), i.name.clone()))
            .collect();
        let now = all.iter().find(|c| c.value == draft.instrument).cloned();
        col = col.push(widgets::dropdown(look, all, now, |c| {
            Message::Diagram(DiagramMessage::Instrument(c.value))
        }));
    }
    if draft.shapes.is_empty() {
        col = col.push(hint(
            look,
            "Notare has no shape for this chord on this instrument. Click one below.",
        ));
    } else {
        let mut offered = row![].spacing(6);
        for (i, shape) in draft.shapes.iter().take(OFFERED).enumerate() {
            let on = *shape == draft.shape;
            let ink = style::color(widgets::tint(look, true, on));
            offered = offered.push(
                button(picture(look, shape, ink))
                    .padding(8)
                    .style(style::button(
                        look,
                        if on { Btn::Active } else { Btn::Outline },
                    ))
                    .on_press(Message::Diagram(DiagramMessage::Pick(i))),
            );
        }
        col = col.push(column![caption(look, "Pick a shape"), offered].spacing(6));
    }
    col = col.push(fretboard(look, draft));

    let scope = |on: bool, label: String| {
        button(body(label))
            .padding([5, 12])
            .style(style::button(
                look,
                if draft.everywhere == on {
                    Btn::Active
                } else {
                    Btn::Outline
                },
            ))
            .on_press(Message::Diagram(DiagramMessage::Everywhere(on)))
    };
    col = col.push(
        column![
            caption(look, "Use it for"),
            row![
                scope(true, format!("Every {name}")),
                scope(false, format!("Only this {name}"))
            ]
            .spacing(6)
        ]
        .spacing(6),
    );
    if let Some(error) = &draft.error {
        col = col.push(body(error.clone()).color(style::color(look.chrome.error)));
    }
    let save = button(body("Save"))
        .padding([5, 14])
        .style(style::button(look, Btn::Primary))
        .on_press(Message::Diagram(DiagramMessage::Save));
    let cancel = Some(Message::Diagram(DiagramMessage::Cancel));
    col = col.push(
        row![
            widgets::fill(),
            widgets::action(look, "Cancel", cancel),
            save
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );
    let card = container(col)
        .padding(20)
        .width(620)
        .style(style::floating(look));
    // A click beside it would lose the shape.
    Some(overlays::modal_that_stays(editor, card, Vertical::Top))
}

/// The fretboard to click on, with what goes with it.
fn fretboard<'a>(look: Look, draft: &'a DiagramDraft) -> Element<'a, Message> {
    let last = draft.first + FRETS - 1;
    let board = canvas(Fretboard {
        shape: draft.shape.clone(),
        frets: (draft.first, last),
        ink: style::color(look.chrome.text),
        lines: style::color(look.chrome.text_secondary),
        clicks: true,
    })
    .width(34.0 * draft.shape.frets.len() as f32)
    .height(210);
    let neck = |by: i8, icon: Icon| {
        button(widgets::icon(icon, 16.0, look.chrome.text_secondary))
            .padding(4)
            .style(style::button(look, Btn::Outline))
            .on_press(Message::Diagram(DiagramMessage::Neck(by)))
    };
    let frets = row![
        neck(-1, Icon::ChevronUp),
        neck(1, Icon::ChevronDown),
        body(format!("Frets {} to {last}", draft.first)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let can_barre = draft.possible_barre().is_some();
    let barre = checkbox(!draft.shape.barres.is_empty())
        .label("Barre at the lowest fret")
        .on_toggle_maybe(can_barre.then_some(|on| Message::Diagram(DiagramMessage::Barre(on))))
        .text_size(text_size::BODY)
        .style(style::check(look));
    let mut side = column![
        frets,
        barre,
        hint(
            look,
            "Click a fret to put a finger there, and again to take it off."
        ),
        hint(
            look,
            "Click above the nut for an open string or one that is not played."
        ),
    ]
    .spacing(10)
    .width(Length::Fill);
    if draft.capo > 0 {
        side = side.push(hint(
            look,
            format!("Frets are counted from the capo on fret {}.", draft.capo),
        ));
    }
    row![board, Space::new().width(8), side].spacing(8).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_find_the_string_and_the_fret() {
        let board = Fretboard {
            shape: Shape {
                frets: vec![Some(0); 6],
                ..Default::default()
            },
            frets: (3, 7),
            ink: iced::Color::BLACK,
            lines: iced::Color::BLACK,
            clicks: true,
        };
        let size = Size::new(60.0, 62.0);
        let click = |x, y| format!("{:?}", board.click(Point::new(x, y), size));
        // Each fret is 10 high, below 10 for the open strings.
        assert_eq!(click(5.0, 5.0), "Some(Nut(5))");
        assert_eq!(click(55.0, 5.0), "Some(Nut(0))");
        assert_eq!(click(5.0, 12.0), "Some(Fret(5, 3))");
        assert_eq!(click(52.0, 55.0), "Some(Fret(0, 7))");
        assert_eq!(click(52.0, 61.5), "None");
    }
}
