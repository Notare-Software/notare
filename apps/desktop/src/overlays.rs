//! What floats over the window: the Keypad, toasts, the Command palette,
//! context menus, Preferences, About and the Start page.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    Space, button, center, checkbox, column, container, mouse_area, opaque, pin, row, scrollable,
    svg, text,
};
use iced::{Alignment, Element, Length, Padding};
use notare_engine::templates::Template;

use crate::app::{DragTarget, Editor, Message};
use crate::commands::Cmd;
use crate::icons::{Icon, brand};
use crate::shell::ListKind;
use crate::style::{self, Btn, text_size};
use crate::widgets::{self, body, caption, heading, hint, title};
use notare_engine::input::{PadLayout as Layout, Profile};

/// The palette's search field.
pub const PALETTE_INPUT: &str = "command-palette";

/// The Find bar's field.
pub const FIND_INPUT: &str = "find-bar";

/// The commands that match the palette's search, best first.
pub fn palette_matches(editor: &Editor) -> Vec<Cmd> {
    let query = editor
        .shell
        .palette
        .as_ref()
        .map(|p| p.query.trim().to_lowercase())
        .unwrap_or_default();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut scored: Vec<(u8, usize, Cmd)> = Cmd::all()
        .into_iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let name = c.name().to_lowercase();
            if words.iter().all(|w| name.contains(w)) {
                let rank = if query.is_empty() || name.starts_with(&query) {
                    0
                } else if name.contains(&query) {
                    1
                } else {
                    2
                };
                // Commands that cannot run now sort last.
                let rank = rank + if editor.can(c) { 0 } else { 3 };
                Some((rank, i, c))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by_key(|(rank, i, _)| (*rank, *i));
    scored.into_iter().map(|(_, _, c)| c).collect()
}

/// The Command palette: search every command by name and see its shortcut.
pub fn palette(editor: &Editor) -> Option<Element<'_, Message>> {
    let p = editor.shell.palette.as_ref()?;
    let look = editor.look();
    let matches = palette_matches(editor);
    let mut list = column![].spacing(1);
    for (i, cmd) in matches.iter().take(60).enumerate() {
        let enabled = editor.can(*cmd);
        let mut r = row![
            widgets::face(cmd.face(), 18.0, widgets::tint(look, enabled, false)),
            body(cmd.name())
                .color(style::color(if enabled {
                    look.chrome.text
                } else {
                    look.chrome.text_disabled
                }))
                .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        // Where the command lives on the ribbon, so it can be found again.
        if let Some(tab) = crate::ribbon::tab_of(*cmd) {
            r = r.push(caption(look, tab.name()));
        }
        if let Some(why) = cmd.later() {
            r = r.push(caption(look, why));
        } else if let Some(key) = cmd.shortcut(editor.input.profile) {
            r = r.push(
                text(key)
                    .size(text_size::MONO)
                    .color(style::color(look.chrome.text_secondary)),
            );
        }
        list = list.push(
            button(r)
                .width(Length::Fill)
                .padding([6, 10])
                .style(style::button(
                    look,
                    if i == p.selected {
                        Btn::RowActive
                    } else {
                        Btn::Row
                    },
                ))
                .on_press(Message::PalettePick(*cmd)),
        );
    }
    if matches.is_empty() {
        list = list.push(container(hint(look, "No command matches")).padding(10));
    }
    let field = widgets::field(look, "Search commands", &p.query)
        .id(PALETTE_INPUT)
        .on_input(Message::PaletteQuery)
        .on_submit(Message::PaletteSubmit)
        .size(15)
        .padding([8, 12]);
    let card = container(
        column![
            field,
            scrollable(list)
                .style(style::scrollbars(look))
                .height(Length::Shrink),
            caption(look, "↑ ↓ to choose · Enter to run · Esc to close"),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(560)
    .max_height(460)
    .style(style::card(look));
    Some(modal(editor, card, Vertical::Top))
}

/// A gallery (clefs, lines, keys, time signatures, instruments) or the
/// undo history: a short list to pick from with the arrows and Enter.
pub fn list(editor: &Editor) -> Option<Element<'_, Message>> {
    let l = editor.shell.list.as_ref()?;
    let look = editor.look();
    let title_text = match l.kind {
        ListKind::Gallery(g) => g.title(),
        ListKind::Undo => "Undo history",
        ListKind::Redo => "Redo history",
        ListKind::LastEnding(_) => "Endings come in twos",
    };
    let mut rows = column![].spacing(1);
    for (i, item) in l.items.iter().enumerate() {
        rows = rows.push(
            button(body(item.clone()).width(Length::Fill))
                .width(Length::Fill)
                .padding([6, 10])
                .style(style::button(
                    look,
                    if i == l.selected {
                        Btn::RowActive
                    } else {
                        Btn::Row
                    },
                ))
                .on_press(Message::ListPick(i)),
        );
    }
    let hint_text = match l.kind {
        ListKind::Gallery(_) => "↑ ↓ to choose · Enter to add · Esc to close",
        ListKind::Undo => "Newest first · choosing an edit undoes back to it",
        ListKind::Redo => "Next first · choosing an edit redoes up to it",
        ListKind::LastEnding(_) => "One ending would be left · Esc to keep both",
    };
    let card = container(
        column![
            heading(title_text),
            scrollable(rows)
                .style(style::scrollbars(look))
                .height(Length::Shrink),
            caption(look, hint_text),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(360)
    .max_height(460)
    .style(style::card(look));
    Some(modal(editor, card, Vertical::Top))
}

/// The Find bar (or the Go to bar box), under the ribbon.
pub fn find_bar(editor: &Editor) -> Option<Element<'_, Message>> {
    let f = editor.shell.find.as_ref()?;
    let look = editor.look();
    let (placeholder, tip_text) = if f.tuplet {
        (
            "Ratio, such as 5:4",
            "Enter to make the tuplet · Esc to close",
        )
    } else if f.endings {
        ("How many endings", "Enter to make them · Esc to close")
    } else if f.goto {
        ("Bar number", "Enter to go · Esc to close")
    } else {
        (
            "Find section names, Rehearsal Marks, text, lyrics, Chord Symbols",
            "Enter for the next match · Esc to close",
        )
    };
    let field = widgets::field(look, placeholder, &f.query)
        .id(FIND_INPUT)
        .on_input(Message::FindQuery)
        .on_submit(Message::FindSubmit)
        .width(Length::Fill);
    let close = button(widgets::icon(Icon::X, 14.0, look.chrome.text_secondary))
        .padding(4)
        .style(style::button(look, Btn::Ghost))
        .on_press(Message::Dismiss);
    let bar = container(
        row![
            widgets::icon(Icon::Search, 16.0, look.chrome.text_secondary),
            field,
            caption(look, tip_text),
            close
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .width(560)
    .style(style::floating(look));
    Some(
        container(opaque(bar))
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .padding(Padding {
                top: 96.0,
                ..Padding::ZERO
            })
            .into(),
    )
}

/// A card over a scrim; a click outside closes it.
fn modal<'a>(
    editor: &Editor,
    card: impl Into<Element<'a, Message>>,
    align: Vertical,
) -> Element<'a, Message> {
    let look = editor.look();
    let placed = container(opaque(card))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(align)
        .padding(Padding {
            top: 96.0,
            ..Padding::ZERO
        });
    opaque(mouse_area(container(placed).style(style::scrim(look))).on_press(Message::Dismiss))
}

/// The right-click menu at the pointer.
pub fn context_menu(editor: &Editor) -> Option<Element<'_, Message>> {
    let (at, items) = editor.shell.context.as_ref()?;
    // Rows are about 28 px and separators 9; the menu opens up or left
    // when it would run off the window, so its last items stay in reach.
    let rows = items.iter().filter(|i| i.is_some()).count() as f32;
    let seps = items.len() as f32 - rows;
    let (w, h) = (248.0, rows * 28.0 + seps * 9.0 + 8.0);
    let at = *at;
    Some(
        iced::widget::stack![
            mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                .on_press(Message::Dismiss)
                .on_right_press(Message::Dismiss),
            iced::widget::responsive(move |size| {
                let x = if at.x + w > size.width {
                    (at.x - w).max(0.0)
                } else {
                    at.x
                };
                let y = if at.y + h > size.height {
                    (size.height - h).max(0.0)
                } else {
                    at.y
                };
                pin(opaque(context_items(editor, items))).x(x).y(y).into()
            })
        ]
        .into(),
    )
}

/// The context menu's card.
fn context_items<'a>(editor: &'a Editor, items: &'a [Option<Cmd>]) -> Element<'a, Message> {
    let look = editor.look();
    let mut col = column![].spacing(1).width(240);
    for item in items {
        match item {
            Some(cmd) => {
                let enabled = editor.can(*cmd);
                let mut r = row![
                    widgets::face(cmd.face(), 16.0, widgets::tint(look, enabled, false)),
                    body(cmd.name()).width(Length::Fill)
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if let Some(key) = cmd.shortcut(editor.input.profile) {
                    r = r.push(
                        text(key)
                            .size(text_size::CAPTION)
                            .color(style::color(look.chrome.text_secondary)),
                    );
                }
                col = col.push(
                    button(r)
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(style::button(look, Btn::Row))
                        .on_press_maybe(enabled.then_some(Message::Run(*cmd))),
                );
            }
            None => col = col.push(container(widgets::hline(look)).padding([4, 4])),
        }
    }
    container(col)
        .padding(4)
        .style(style::floating(look))
        .into()
}

/// Toasts above the status bar, newest last.
pub fn toasts(editor: &Editor) -> Option<Element<'_, Message>> {
    if editor.shell.toasts.is_empty() {
        return None;
    }
    let look = editor.look();
    let mut col = column![].spacing(6).align_x(Alignment::Center);
    for t in &editor.shell.toasts {
        let mut r = row![
            widgets::icon(
                if t.error { Icon::Info } else { Icon::Check },
                16.0,
                if t.error {
                    look.chrome.error
                } else {
                    look.chrome.accent
                }
            ),
            body(t.text.clone()),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        if t.undo {
            r = r.push(
                button(body("Undo").font(style::UI_SEMIBOLD))
                    .padding([2, 8])
                    .style(style::button(look, Btn::Active))
                    .on_press(Message::ToastUndo(t.id)),
            );
        }
        r = r.push(
            button(widgets::icon(Icon::X, 14.0, look.chrome.text_secondary))
                .padding(2)
                .style(style::button(look, Btn::Ghost))
                .on_press(Message::CloseToast(t.id)),
        );
        col = col.push(opaque(
            container(r)
                .padding([8, 12])
                .max_width(560)
                .style(style::floating(look)),
        ));
    }
    Some(
        container(col)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Bottom)
            .padding(16)
            .into(),
    )
}

/// The Keypad's grid for a layout: a picture of the numeric keypad, rows
/// top to bottom (Num Lock, / * -; 7 8 9 +; 4 5 6; 1 2 3 Enter; 0 .).
/// On a Mac the top row is Clear, = / *, and the marks follow the keys.
pub(crate) fn keypad_grid(layout: Layout) -> [[Option<Cmd>; 4]; 5] {
    use Cmd::*;
    let next = Some(NextPadLayout);
    match layout {
        Layout::Notes => [
            [Some(NoteInput), Some(Accent), Some(Staccato), Some(Tenuto)],
            [Some(Natural), Some(Sharp), Some(Flat), next],
            [
                Some(Duration(2)),
                Some(Duration(1)),
                Some(Duration(0)),
                None,
            ],
            [
                Some(Duration(5)),
                Some(Duration(4)),
                Some(Duration(3)),
                Some(Tie),
            ],
            [Some(Rest), None, Some(Dot), None],
        ],
        Layout::More => [
            [Some(NoteInput), None, None, None],
            [Some(Grace), Some(Appoggiatura), None, next],
            [None, None, Some(Duration(7)), None],
            [Some(Duration(6)), None, None, Some(Tie)],
            [Some(BarRest), None, Some(DoubleDot), None],
        ],
        Layout::Articulations => [
            [Some(NoteInput), None, None, None],
            [Some(Staccato), Some(Staccatissimo), Some(Tenuto), next],
            [Some(Accent), Some(Marcato), Some(Fermata), None],
            [Some(BreathMark), Some(Caesura), None, Some(Tie)],
            [None, None, None, None],
        ],
    }
}

/// Finale's keypad: durations 64th to double whole on 1 to 8, as in its Full
/// keyboard set. In the Laptop Set the same buttons work with the mouse.
fn finale_grid() -> [[Option<Cmd>; 4]; 5] {
    use Cmd::*;
    let d = |n| Some(Duration(n));
    [
        [None, Some(Tie), None, Some(HalfStepDown)],
        [d(0), d(7), Some(Triplet), Some(HalfStepUp)],
        [d(3), d(2), d(1), None],
        [d(6), d(5), d(4), Some(NoteInput)],
        [Some(Rest), None, Some(Dot), None],
    ]
}

/// Lays the Keypad out like a numeric keypad: 0 is two keys wide, and +
/// and Enter are two keys tall. Every key has an outline, empty or not.
fn keypad_keys<'a>(
    editor: &Editor,
    grid: [[Option<Cmd>; 4]; 5],
    cell: f32,
    gap: f32,
) -> Element<'a, Message> {
    let look = editor.look();
    let key = |cmd: Option<Cmd>, w: f32, h: f32| -> Element<'a, Message> {
        let inner: Element<'a, Message> = match cmd {
            Some(cmd) => widgets::key(editor, cmd, w, h),
            None => Space::new().width(w).height(h).into(),
        };
        container(inner)
            .width(w)
            .height(h)
            .style(style::key_outline(look))
            .into()
    };
    let double = 2.0 * cell + gap;
    let mut left = column![].spacing(gap);
    for (r, keys) in grid.iter().enumerate() {
        let mut line = row![].spacing(gap);
        if r == 4 {
            line = line
                .push(key(keys[0], double, cell))
                .push(key(keys[2], cell, cell));
        } else {
            for &k in &keys[..3] {
                line = line.push(key(k, cell, cell));
            }
        }
        left = left.push(line);
    }
    let right = column![
        key(grid[0][3], cell, cell),
        key(grid[1][3], cell, double),
        key(grid[3][3], cell, double),
    ]
    .spacing(gap);
    row![left, right].spacing(gap).into()
}

/// The Keypad layouts the selection uses, so their tabs can light.
fn layouts_in_use(editor: &Editor) -> Vec<Layout> {
    let Some((section, event)) = &editor.input.selected else {
        return Vec::new();
    };
    let Some(s) = editor.doc.score().sections.get(section) else {
        return Vec::new();
    };
    let Some((staff, v, i)) = notare_engine::edit::find_event(s, event) else {
        return Vec::new();
    };
    let e = &s.staves[&staff].voices[v][i];
    let mut out = Vec::new();
    let dur = e.dur;
    let dur = dur.reduced();
    // Grace notes, 64ths, breves and double-dotted values (7/4 of a plain one).
    let more = e.grace.is_some()
        || dur == notare_model::Fraction::new(1, 64)
        || dur >= notare_model::Fraction::new(2, 1)
        || dur.num() % 7 == 0;
    if more {
        out.push(Layout::More);
    }
    use notare_model::Articulation::*;
    if e.articulations
        .iter()
        .any(|a| matches!(a, Marcato | Staccatissimo | Fermata | BreathMark | Caesura))
    {
        out.push(Layout::Articulations);
    }
    out
}

/// The floating Keypad, docked to the canvas's lower right corner.
pub fn keypad(editor: &Editor) -> Option<Element<'_, Message>> {
    if !editor.prefs.keypad || editor.mode != crate::app::Mode::Edit || editor.shell.start {
        return None;
    }
    let look = editor.look();
    let cell = 40.0;
    let gap = 4.0;
    let finale = editor.input.profile.is_finale();
    let grid = if finale {
        finale_grid()
    } else {
        keypad_grid(editor.input.layout)
    };
    let grid = keypad_keys(editor, grid, cell, gap);
    let mut tabs = row![].spacing(2);
    let used = layouts_in_use(editor);
    for layout in Layout::ALL {
        let on = editor.input.layout == layout;
        // A tab lights when the selection uses its layout.
        let lit = on || used.contains(&layout);
        // Icon tabs; the tooltip names the layout and its key.
        let g = match layout {
            Layout::Notes => crate::icons::Glyph::QUARTER,
            Layout::More => crate::icons::Glyph::GRACE,
            Layout::Articulations => crate::icons::Glyph::FERMATA,
        };
        let tint = if lit {
            look.chrome.accent
        } else {
            look.chrome.text_secondary
        };
        let tab = button(
            container(widgets::face(crate::commands::Face::Glyph(g), 18.0, tint))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(32)
        .height(26)
        .padding(0)
        .style(style::button(
            look,
            if on { Btn::Active } else { Btn::Ghost },
        ))
        .on_press(Message::KeypadLayout(layout));
        tabs = tabs.push(
            iced::widget::tooltip(
                tab,
                container(
                    row![
                        widgets::body(layout.name()),
                        text(format!("F{}", layout.key()))
                            .size(text_size::MONO)
                            .color(style::color(look.chrome.text_secondary)),
                    ]
                    .spacing(12),
                )
                .padding([6, 10])
                .style(style::floating(look)),
                iced::widget::tooltip::Position::Bottom,
            )
            .gap(6),
        );
    }
    // Finale has one layout; name its key set where the tabs would be.
    let tabs: Element<'_, Message> = if finale {
        caption(
            look,
            if editor.input.profile == Profile::FinaleLaptop {
                "Finale, Laptop Set"
            } else {
                "Finale, Full keyboard"
            },
        )
        .into()
    } else {
        tabs.into()
    };
    let grip = mouse_area(
        row![
            widgets::icon(Icon::GripHorizontal, 16.0, look.chrome.text_secondary),
            heading("Keypad"),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DragStart(DragTarget::Keypad))
    .on_release(Message::DragEnd)
    .interaction(iced::mouse::Interaction::Grab);
    let close = button(widgets::icon(Icon::X, 14.0, look.chrome.text_secondary))
        .padding(2)
        .style(style::button(look, Btn::Ghost))
        .on_press(Message::Run(Cmd::Keypad));
    let width = 4.0 * cell + 3.0 * gap;
    let panel = container(
        column![
            row![grip, widgets::fill(), close]
                .align_y(Alignment::Center)
                .width(width),
            tabs,
            grid
        ]
        .spacing(8)
        .width(width),
    )
    .padding(10)
    .style(style::floating(look));
    let at = editor.shell.keypad_at;
    Some(
        container(opaque(panel))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Right)
            .align_y(Vertical::Bottom)
            .padding(Padding {
                right: (16.0 + at.x).max(0.0),
                bottom: (16.0 + at.y).max(0.0),
                ..Padding::ZERO
            })
            .into(),
    )
}

/// Preferences: keyboard profile, theme, page, density, rendering.
pub fn preferences(editor: &Editor) -> Option<Element<'_, Message>> {
    if !editor.shell.preferences {
        return None;
    }
    let look = editor.look();
    let toggles = |cmds: &[Cmd]| {
        row(cmds.iter().map(|c| {
            let on = editor.is_on(*c);
            button(body(c.label()))
                .padding([5, 12])
                .style(style::button(
                    look,
                    if on { Btn::Active } else { Btn::Outline },
                ))
                .on_press(Message::Run(*c))
                .into()
        }))
        .spacing(6)
    };
    let section = |name: &'static str, content: Element<'static, Message>| {
        column![heading(name), content].spacing(6)
    };
    let card = container(
        column![
            row![title("Preferences"), widgets::fill(), close_button(editor)]
                .align_y(Alignment::Center),
            section(
                "Keyboard",
                column![
                    toggles(&[Cmd::Sibelius, Cmd::Finale, Cmd::FinaleLaptop]),
                    keyboard_option(editor),
                    checkbox(editor.prefs.short_last_bars)
                        .label(
                            "Allow a short last bar: when off, the rest of a \
                             section's last bar fills with rests"
                        )
                        .on_toggle(|_| Message::Run(Cmd::ShortLastBars))
                        .text_size(text_size::BODY)
                        .style(style::check(look)),
                ]
                .spacing(8)
                .into()
            ),
            section(
                "Theme",
                toggles(&[Cmd::ThemeSystem, Cmd::ThemeLight, Cmd::ThemeDark]).into()
            ),
            section(
                "Page",
                toggles(&[Cmd::PageWhite, Cmd::PageDark, Cmd::PageSepia]).into()
            ),
            section(
                "Density",
                checkbox(editor.prefs.compact)
                    .label("Compact: smaller controls and ribbon for small screens")
                    .on_toggle(|_| Message::Run(Cmd::Compact))
                    .text_size(text_size::BODY)
                    .style(style::check(look))
                    .into()
            ),
            section(
                "Rendering",
                checkbox(editor.prefs.force_cpu_rendering)
                    .label("Force CPU rendering (takes effect at the next start)")
                    .on_toggle(Message::ForceCpu)
                    .text_size(text_size::BODY)
                    .style(style::check(look))
                    .into()
            ),
        ]
        .spacing(18),
    )
    .padding(20)
    .width(480)
    .style(style::floating(look));
    Some(modal(editor, card, Vertical::Top))
}

/// What the chosen key map adds to Preferences: Sibelius's laptop keys, or
/// a line on Finale's key set and its Speedy Entry option.
fn keyboard_option(editor: &Editor) -> Element<'static, Message> {
    let look = editor.look();
    let option = |on: bool, label: &'static str, cmd: Cmd| {
        checkbox(on)
            .label(label)
            .on_toggle(move |_| Message::Run(cmd))
            .text_size(text_size::BODY)
            .style(style::check(look))
    };
    let set = match editor.input.profile {
        Profile::Sibelius => {
            return option(
                editor.prefs.laptop_keys,
                "Laptop keys (Sibelius): the number row is the Keypad, \
                 Shift+1 to 9 add intervals",
                Cmd::LaptopKeys,
            )
            .into();
        }
        Profile::FinaleSimple => {
            "Full keyboard: the numeric keypad picks durations and the number row adds \
             intervals. Without a numeric keypad, choose Finale Laptop."
        }
        Profile::FinaleLaptop => {
            "Laptop Set: 0 to 8 pick durations and F2 to F8 add intervals. With a numeric \
             keypad, choose Finale."
        }
    };
    column![
        hint(look, set),
        option(
            editor.prefs.duration_commits,
            "Duration keys enter notes: a duration writes a note at the caret's height, \
             as in Speedy Entry",
            Cmd::DurationCommits,
        ),
    ]
    .spacing(8)
    .into()
}

fn close_button(editor: &Editor) -> Element<'static, Message> {
    let look = editor.look();
    button(widgets::icon(Icon::X, 18.0, look.chrome.text_secondary))
        .padding(4)
        .style(style::button(look, Btn::Ghost))
        .on_press(Message::Dismiss)
        .into()
}

/// About: the logo, the version and the renderer in use.
pub fn about(editor: &Editor) -> Option<Element<'_, Message>> {
    if !editor.about {
        return None;
    }
    let look = editor.look();
    let dark = look.mode == notare_theme::Mode::Dark;
    let card = container(
        column![
            row![widgets::fill(), close_button(editor)],
            container(svg(brand::logo(dark)).width(220)).center_x(Length::Fill),
            container(body(format!("Version {}", env!("CARGO_PKG_VERSION")))).center_x(Length::Fill),
            container(hint(
                look,
                format!(
                    "Renderer: {} ({})",
                    editor.renderer.backend.name(),
                    editor.renderer.reason
                )
            ))
            .center_x(Length::Fill),
            container(
                checkbox(editor.prefs.force_cpu_rendering)
                    .label("Force CPU rendering (next start)")
                    .on_toggle(Message::ForceCpu)
                    .text_size(text_size::BODY)
                    .style(style::check(look))
            )
            .center_x(Length::Fill),
            container(caption(
                look,
                "Apache-2.0 · Bravura and Inter under the SIL Open Font License · Lucide icons under ISC"
            ))
            .center_x(Length::Fill),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(480)
    .style(style::floating(look));
    Some(modal(editor, card, Vertical::Top))
}

/// The Start page, shown on the canvas when Notare opens without a file.
pub fn start(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let dark = look.mode == notare_theme::Mode::Dark;
    let template = |t: Template, blurb: &'static str| {
        button(
            column![
                widgets::icon(Icon::FilePlus, 28.0, look.chrome.accent),
                heading(t.name()),
                hint(look, blurb),
            ]
            .spacing(6)
            .width(150),
        )
        .padding(14)
        .style(style::button(look, Btn::Outline))
        .on_press(Message::New(t))
    };
    let mut templates = row![].spacing(12);
    for t in Template::ALL {
        let blurb = match t.name() {
            n if n.contains("Lead") => "Melody, chords and lyrics",
            n if n.contains("choir") || n.contains("SATB") || n.contains("Choir") => {
                "Four voices with lyrics"
            }
            n if n.contains("piano") || n.contains("Piano") => "Voice over a grand staff",
            _ => "One staff to start from",
        };
        templates = templates.push(template(t, blurb));
    }
    let mut recent = column![heading("Recent")].spacing(4);
    if editor.prefs.recent.is_empty() {
        recent = recent.push(hint(look, "Scores you open or save appear here."));
    }
    for path in editor.prefs.recent.iter().take(6) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        recent = recent.push(
            button(
                row![
                    widgets::icon(Icon::FileText, 18.0, look.chrome.text_secondary),
                    column![body(name), caption(look, folder)].spacing(1)
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .style(style::button(look, Btn::Row))
            .on_press(Message::OpenRecent(path.clone())),
        );
    }
    let shortcut = Cmd::Palette
        .shortcut(editor.input.profile)
        .unwrap_or_default();
    let page = column![
        svg(brand::logo(dark)).width(200),
        title("Start a score"),
        templates,
        row![
            widgets::icon_action(look, Icon::FolderOpen, "Open…", Some(Message::Open)),
            button(body("Continue with an empty lead sheet"))
                .padding([6, 12])
                .style(style::button(look, Btn::Ghost))
                .on_press(Message::Dismiss),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        widgets::hline(look),
        recent,
        hint(
            look,
            format!("Tip: press {shortcut} to find any command by name and learn its shortcut.")
        ),
    ]
    .spacing(18)
    .max_width(720);
    container(scrollable(center(container(page).padding(32))).style(style::scrollbars(look)))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_: &iced::Theme| iced::widget::container::Style {
            background: Some(style::color(look.chrome.canvas).into()),
            text_color: Some(style::color(look.chrome.text)),
            ..Default::default()
        })
        .into()
}
