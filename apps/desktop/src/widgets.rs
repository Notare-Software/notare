//! Small building blocks shared by the ribbon, menus, panels and overlays:
//! command buttons with their tooltips, icons, labels and fields.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::text::LineHeight;
use iced::widget::{
    Space, button, column, container, pick_list, row, space, svg, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length, Padding};
use notare_theme::Rgba;

use crate::app::{Editor, Message};
use crate::commands::{Cmd, Face};
use crate::icons::Icon;
use crate::style::{self, Btn, Look, text_size};

/// A label in `type.body`.
pub fn body<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).size(text_size::BODY).font(style::UI)
}

/// A caption in `type.caption`, secondary color.
pub fn caption<'a>(look: Look, s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s)
        .size(text_size::CAPTION)
        .font(style::UI_MEDIUM)
        .color(style::color(look.chrome.text_secondary))
}

/// A heading in `type.heading`.
pub fn heading<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).size(text_size::HEADING).font(style::UI_SEMIBOLD)
}

/// A title in `type.title`.
pub fn title<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).size(text_size::TITLE).font(style::UI_SEMIBOLD)
}

/// A secondary hint in `type.body`.
pub fn hint<'a>(look: Look, s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    body(s).color(style::color(look.chrome.text_secondary))
}

/// An SVG icon tinted with a token.
pub fn icon<'a>(i: Icon, size: f32, tint: Rgba) -> Element<'a, Message> {
    svg(i.handle())
        .width(size)
        .height(size)
        .style(style::icon(tint))
        .into()
}

/// A button face: icon, Bravura glyph or short text, centred in a square.
pub fn face<'a>(f: Face, size: f32, tint: Rgba) -> Element<'a, Message> {
    let inner: Element<'a, Message> = match f {
        Face::Icon(i) => icon(i, size, tint),
        Face::Glyph(g) => glyph(g, size * g.scale(), size, tint),
        Face::Text(t) => text(t)
            .font(style::UI_SEMIBOLD)
            .size((size * 0.62).round())
            .color(style::color(tint))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into(),
    };
    container(inner)
        .width(size)
        .height(size)
        .center_x(size)
        .center_y(size)
        .into()
}

/// A Bravura glyph drawn from its outline and centred by its ink in a
/// `box_size` square. Set as text, a music glyph sits on the font's baseline
/// inside a line box sized by Bravura's tall ascent and descent, so a note
/// with a stem drew high and a rest or tie drew low; centring the outline's
/// own bounds puts every glyph in the middle of its button.
pub fn glyph<'a>(
    g: crate::icons::Glyph,
    px: f32,
    box_size: f32,
    tint: Rgba,
) -> Element<'a, Message> {
    iced::widget::canvas(GlyphArt {
        c: g.0,
        px,
        color: style::color(tint),
    })
    .width(box_size)
    .height(box_size)
    .into()
}

struct GlyphArt {
    c: char,
    px: f32,
    color: iced::Color,
}

thread_local! {
    static OUTLINES: std::cell::RefCell<std::collections::HashMap<char, Option<std::rc::Rc<notare_vello::glyph::Outline>>>> =
        Default::default();
}

fn outline(c: char) -> Option<std::rc::Rc<notare_vello::glyph::Outline>> {
    OUTLINES.with(|m| {
        m.borrow_mut()
            .entry(c)
            .or_insert_with(|| notare_vello::glyph::music_outline(c).map(std::rc::Rc::new))
            .clone()
    })
}

impl<M> iced::widget::canvas::Program<M> for GlyphArt {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        use iced::Point;
        use notare_vello::glyph::Segment;
        let mut frame = iced::widget::canvas::Frame::new(renderer, bounds.size());
        if let Some(o) = outline(self.c) {
            let [l, t, r, b] = o.bounds;
            // A tall glyph (a 32nd or 64th note) shrinks to fit its box.
            let fit = (bounds.height * 0.96 / (b - t))
                .min(bounds.width * 0.96 / (r - l))
                .min(self.px);
            let px = fit;
            let ox = bounds.width / 2.0 - px * (l + r) / 2.0;
            let oy = bounds.height / 2.0 - px * (t + b) / 2.0;
            let p = |x: f32, y: f32| Point::new(ox + x * px, oy + y * px);
            let path = iced::widget::canvas::Path::new(|path| {
                for s in &o.segments {
                    match *s {
                        Segment::MoveTo(x, y) => path.move_to(p(x, y)),
                        Segment::LineTo(x, y) => path.line_to(p(x, y)),
                        Segment::QuadTo(a, b, x, y) => path.quadratic_curve_to(p(a, b), p(x, y)),
                        Segment::CurveTo(a, b, c, d, x, y) => {
                            path.bezier_curve_to(p(a, b), p(c, d), p(x, y));
                        }
                        Segment::Close => path.close(),
                    }
                }
            });
            frame.fill(&path, self.color);
        }
        vec![frame.into_geometry()]
    }
}

/// The tint a command's face takes: accent when on, muted when disabled.
pub fn tint(look: Look, enabled: bool, on: bool) -> Rgba {
    if !enabled {
        // Icons are tinted with an opaque color.
        look.chrome.text_disabled.over(look.chrome.window)
    } else if on {
        look.chrome.accent
    } else {
        look.chrome.text
    }
}

/// The tooltip for a command: name, shortcut, and why it is disabled.
pub fn tip<'a>(
    editor: &Editor,
    cmd: Cmd,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let look = editor.look();
    let mut name = cmd.name();
    if cmd == Cmd::Undo
        && let Some(l) = editor.doc.undo_label()
    {
        name = format!("Undo {l}");
    }
    if cmd == Cmd::Redo
        && let Some(l) = editor.doc.redo_label()
    {
        name = format!("Redo {l}");
    }
    let mut first = row![body(name)].spacing(12).align_y(Alignment::Center);
    if let Some(key) = cmd.shortcut(editor.input.prefs.profile) {
        first = first.push(
            text(key)
                .size(text_size::MONO)
                .color(style::color(look.chrome.text_secondary)),
        );
    }
    let mut col = column![first].spacing(2);
    if let Some(why) = cmd.later() {
        col = col.push(caption(look, why));
    }
    tooltip(
        content,
        container(col).padding([6, 10]).style(style::floating(look)),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .delay(std::time::Duration::from_millis(450))
    .into()
}

/// A large ribbon button: a 32 px icon over its name.
pub fn large<'a>(editor: &Editor, cmd: Cmd) -> Element<'a, Message> {
    let look = editor.look();
    let (enabled, on) = (editor.can(cmd), editor.is_on(cmd));
    let label = text(cmd.label())
        .wrapping(text::Wrapping::None)
        .size(text_size::CAPTION)
        .font(style::UI_MEDIUM)
        .align_x(Horizontal::Center)
        .line_height(LineHeight::Absolute(14.0.into()));
    let content = column![
        face(
            cmd.face(),
            look.density.large_icon(),
            tint(look, enabled, on)
        ),
        label,
        // At least the large button's width.
        Space::new().width(52).height(0),
    ]
    .spacing(4)
    .align_x(Alignment::Center);
    let b = button(content)
        .width(Length::Shrink)
        .height(look.density.large_button().min(64.0))
        .padding(Padding::from([6, 6]))
        .style(style::button(
            look,
            if on { Btn::Active } else { Btn::Ghost },
        ))
        .on_press_maybe(enabled.then_some(Message::Run(cmd)));
    tip(editor, cmd, b)
}

/// A small ribbon button: a 20 px icon and its label in one 24 px row.
pub fn small<'a>(editor: &Editor, cmd: Cmd) -> Element<'a, Message> {
    let look = editor.look();
    let enabled = editor.can(cmd);
    let on = editor.is_on(cmd);
    let content = row![
        face(cmd.face(), 18.0, tint(look, enabled, on)),
        body(cmd.label())
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let b = button(content)
        .height(small_height(look))
        .padding([2, 6])
        .style(style::button(
            look,
            if on { Btn::Active } else { Btn::Ghost },
        ))
        .on_press_maybe(enabled.then_some(Message::Run(cmd)));
    tip(editor, cmd, b)
}

/// A small button's height: 24 px, or a third of the Compact ribbon.
pub fn small_height(look: Look) -> f32 {
    notare_theme::tokens::size::RIBBON_SMALL_BUTTON
        .min(((look.density.ribbon_body() - 20.0) / 3.0).floor())
}

/// A square button with only its face: glyph rows in the ribbon and Keypad.
pub fn square<'a>(editor: &Editor, cmd: Cmd, size: f32) -> Element<'a, Message> {
    key(editor, cmd, size, size)
}

/// A command button `w` by `h`, such as a tall or wide Keypad key. The face
/// is sized by the shorter side and centred.
pub fn key<'a>(editor: &Editor, cmd: Cmd, w: f32, h: f32) -> Element<'a, Message> {
    let size = w.min(h);
    let look = editor.look();
    let enabled = editor.can(cmd);
    let on = editor.is_on(cmd);
    let glyph_px = match cmd.face() {
        Face::Glyph(_) => size * 0.62,
        _ => size * 0.58,
    };
    // A button puts its content at the top left; centre the face in it.
    let tint = tint(look, enabled, on);
    // A music glyph gets the whole button to draw in, so a tall one (a 32nd
    // note) is not cut off by a box the size of its font.
    let content = match cmd.face() {
        Face::Glyph(g) => glyph(g, glyph_px.round() * g.scale(), size, tint),
        f => face(f, glyph_px.round(), tint),
    };
    let b = button(
        container(content)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(w)
    .height(h)
    .padding(0)
    .style(style::button(
        look,
        if on { Btn::Active } else { Btn::Ghost },
    ))
    .on_press_maybe(enabled.then_some(Message::Run(cmd)));
    tip(editor, cmd, container(b).center_x(w).center_y(h))
}

/// A field at the density's control height.
pub fn field<'a>(look: Look, placeholder: &str, value: &str) -> text_input::TextInput<'a, Message> {
    let pad = ((look.density.control() - 18.0) / 2.0).max(2.0);
    text_input(placeholder, value)
        .size(text_size::BODY)
        .font(style::UI)
        .padding([pad, 8.0])
        .style(style::field(look))
}

/// A dropdown at the density's control height.
pub fn dropdown<'a, T, L, V>(
    look: Look,
    options: L,
    selected: Option<V>,
    on_select: impl Fn(T) -> Message + 'a,
) -> pick_list::PickList<'a, T, L, V, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    let pad = ((look.density.control() - 18.0) / 2.0).max(2.0);
    pick_list(options, selected, on_select)
        .text_size(text_size::BODY)
        .font(style::UI)
        .padding([pad, 8.0])
        .style(style::dropdown(look))
        .menu_style(style::dropdown_menu(look))
}

/// A text button in panels.
pub fn action<'a>(look: Look, label: &str, message: Option<Message>) -> Element<'a, Message> {
    let pad = ((look.density.control() - 18.0) / 2.0).max(2.0);
    button(body(label.to_owned()))
        .padding([pad, 10.0])
        .style(style::button(look, Btn::Outline))
        .on_press_maybe(message)
        .into()
}

/// A text button with an icon in panels.
pub fn icon_action<'a>(
    look: Look,
    i: Icon,
    label: &str,
    message: Option<Message>,
) -> Element<'a, Message> {
    let pad = ((look.density.control() - 18.0) / 2.0).max(2.0);
    let enabled = message.is_some();
    button(
        row![
            icon(i, 16.0, tint(look, enabled, false)),
            body(label.to_owned())
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([pad, 8.0])
    .style(style::button(look, Btn::Outline))
    .on_press_maybe(message)
    .into()
}

/// A 1 px divider, horizontal.
pub fn hline<'a>(look: Look) -> Element<'a, Message> {
    container(Space::new())
        .width(Length::Fill)
        .height(1)
        .style(style::divider(look))
        .into()
}

/// A 1 px divider, vertical.
pub fn vline<'a>(look: Look) -> Element<'a, Message> {
    container(Space::new())
        .width(1)
        .height(Length::Fill)
        .style(style::divider(look))
        .into()
}

/// Flexible space.
pub fn fill<'a>() -> Element<'a, Message> {
    space().width(Length::Fill).into()
}
