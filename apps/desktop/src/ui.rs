//! The editor window: menu bar, ribbon, the Arrangement panel on the left,
//! the canvas with the floating Keypad, the Inspector on the right and the
//! status bar, as laid out in `docs/design.md`.

use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::{
    Space, button, checkbox, column, container, mouse_area, opaque, row, scrollable, stack, text,
};
use iced::{Alignment, Element, Length};
use notare_engine::edit::{EntryMode, InfoField, TabView, section_label, tuning_of};
use notare_engine::input::{Popover, key_label, time_text};
use notare_engine::tunings;

use crate::app::{
    DragTarget, Editor, Message, Mode, Panel, PopoverMessage, PreviewMessage, ScoreMessage,
    SectionMessage, WindowMessage,
};
use crate::board::BlockKind;
use crate::commands::Cmd;
use crate::icons::Icon;
use crate::painter::{BoardPainter, DEVICES, Palette};
use crate::ribbon::{KEYS, TIMES, choice, plain_key, plain_time, targets};
use crate::shell::Drag;
use crate::style::{self, Btn, Look, text_size};
use crate::widgets::{self, body, caption, heading, hint, hline, title};
use crate::{cues, diagrams, drums, menus, overlays, ribbon, surface};

/// The id of the popover's field, focused when it opens.
pub const TEXT_ENTRY: &str = "text-entry";
/// The id of the list under it.
pub const POPOVER_LIST: &str = "popover-list";

/// The whole window.
pub fn view(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let mut base = column![
        menus::view(editor),
        hline(look),
        ribbon::view(editor),
        hline(look)
    ];
    let mut body = row![].height(Length::Fill);
    let left_open = editor.prefs.arrangement_panel;
    let right_open = editor.prefs.inspector_panel && editor.mode == Mode::Edit;
    if left_open {
        let side = match editor.mode {
            Mode::Edit => left_panel(editor),
            Mode::Preview => preview_panel(editor),
        };
        body = body.push(side).push(edge(editor, DragTarget::LeftPanel));
    }
    body = body.push(center(editor));
    if right_open {
        body = body
            .push(edge(editor, DragTarget::RightPanel))
            .push(inspector(editor));
    }
    base = base.push(body).push(hline(look)).push(status_bar(editor));
    let mut layers = stack![container(base).style(style::window(look))];
    for overlay in [
        overlays::context_menu(editor),
        overlays::find_bar(editor),
        overlays::list(editor),
        overlays::palette(editor),
        overlays::preferences(editor),
        drums::dialog(editor),
        diagrams::dialog(editor),
        cues::dialog(editor),
        overlays::about(editor),
    ]
    .into_iter()
    .flatten()
    {
        layers = layers.push(overlay);
    }
    let root = mouse_area(layers).on_move(|v| Message::Window(WindowMessage::Pointer(v)));
    if editor.shell.drag.is_some() {
        root.on_release(Message::Window(WindowMessage::DragEnd))
            .into()
    } else {
        root.into()
    }
}

/// A panel edge that can be dragged to resize the panel.
fn edge(editor: &Editor, target: DragTarget) -> Element<'_, Message> {
    let look = editor.look();
    let hot = matches!(
        (editor.shell.drag, target),
        (Some(Drag::LeftPanel { .. }), DragTarget::LeftPanel)
            | (Some(Drag::RightPanel { .. }), DragTarget::RightPanel)
    );
    mouse_area(
        container(
            container(Space::new())
                .width(1)
                .height(Length::Fill)
                .style(style::handle(look, hot)),
        )
        .padding([0, 2])
        .height(Length::Fill),
    )
    .on_press(Message::Window(WindowMessage::DragStart(target)))
    .on_release(Message::Window(WindowMessage::DragEnd))
    .interaction(iced::mouse::Interaction::ResizingHorizontally)
    .into()
}

/// The canvas with the Keypad, toasts and the open popover over it.
fn center(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let palette = Palette::new(look);
    let canvas: Element<'_, Message> = if editor.shell.start {
        overlays::start(editor)
    } else {
        match editor.mode {
            Mode::Edit => surface::surface(
                editor.renderer.backend,
                Arc::new(BoardPainter {
                    board: Arc::clone(&editor.board),
                    camera: editor.camera,
                    marks: editor.marks(),
                    revision: editor.revision(),
                    palette,
                }),
                editor.scale,
                |e| Some(Message::Surface(e)),
            ),
            Mode::Preview => match editor.preview_painter(palette) {
                Some(painter) => surface::surface(
                    editor.renderer.backend,
                    Arc::new(painter),
                    editor.scale,
                    |e| Some(Message::Surface(e)),
                ),
                None => container(hint(look, "Laying out…"))
                    .center(Length::Fill)
                    .into(),
            },
        }
    };
    let mut layers = stack![canvas];
    if let Some(k) = overlays::keypad(editor) {
        layers = layers.push(k);
    }
    if let Some(t) = overlays::toasts(editor) {
        layers = layers.push(t);
    }
    if let Some(p) = popover(editor) {
        layers = layers.push(p);
    }
    layers.width(Length::Fill).height(Length::Fill).into()
}

fn panel_title<'a>(name: &'a str) -> Element<'a, Message> {
    heading(name).into()
}

/// A segmented control: the left panel's tabs.
fn segments<'a, T: Copy + PartialEq + 'a>(
    look: Look,
    options: &[(T, &'static str, u16)],
    now: T,
    on: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message> {
    let mut r = row![].spacing(2);
    for (value, label, portion) in options {
        let active = *value == now;
        r = r.push(
            button(
                text(*label)
                    .size(text_size::BODY)
                    .font(if active {
                        style::UI_SEMIBOLD
                    } else {
                        style::UI_MEDIUM
                    })
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Length::FillPortion(*portion))
            .padding([4, 4])
            .style(style::button(
                look,
                if active { Btn::Active } else { Btn::Ghost },
            ))
            .on_press(on(*value)),
        );
    }
    container(r).padding(2).style(style::card(look)).into()
}

fn left_panel(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let tabs = segments(
        look,
        &[
            (Panel::Arrangement, "Arrangement", 5),
            (Panel::Views, "Views", 3),
            (Panel::Score, "Score", 3),
        ],
        editor.panel,
        |v| Message::Window(WindowMessage::Panel(v)),
    );
    let body = match editor.panel {
        Panel::Arrangement => arrangement(editor),
        Panel::Views => views(editor),
        Panel::Score => score_panel(editor),
    };
    container(
        column![
            tabs,
            scrollable(container(body).padding([0, 2]))
                // The scrollbar, when there is one, stands beside the panel's
                // contents rather than over them.
                .spacing(4)
                .style(style::scrollbars(look))
                .height(Length::Fill)
        ]
        .spacing(12),
    )
    .padding(12)
    .width(editor.prefs.arrangement_width)
    .height(Length::Fill)
    .style(style::window(look))
    .into()
}

fn arrangement(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let score = editor.doc.score();
    let selected = editor.block().and_then(|b| b.entry);
    let mut list = column![].spacing(1);
    for (i, entry) in score.arrangement.iter().enumerate() {
        let Some(section) = score.sections.get(&entry.section_id) else {
            continue;
        };
        let repeat = score.arrangement[..i]
            .iter()
            .any(|e| e.section_id == entry.section_id);
        let (icon, note) = if repeat {
            (
                Icon::LinkedRepeat,
                Some(format!(
                    "linked to {}",
                    section_label(score, &entry.section_id)
                )),
            )
        } else if section.ending_of.is_some() {
            (Icon::AlternateEnding, Some("ending".to_owned()))
        } else {
            (Icon::Section, None)
        };
        let on = selected == Some(i);
        let tint = if on {
            look.chrome.accent
        } else {
            look.chrome.text_secondary
        };
        let mut label = column![body(section_label(score, &entry.section_id))];
        if let Some(note) = note {
            label = label.push(caption(look, note));
        }
        list = list.push(
            button(
                row![
                    text(format!("{}", i + 1))
                        .size(text_size::MONO)
                        .width(18)
                        .color(style::color(look.chrome.text_secondary)),
                    widgets::icon(icon, 16.0, tint),
                    label
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 6])
            .style(style::button(
                look,
                if on { Btn::RowActive } else { Btn::Row },
            ))
            .on_press(Message::Section(SectionMessage::SelectEntry(i))),
        );
    }
    let mut actions = row![].spacing(2);
    for cmd in [
        Cmd::SectionUp,
        Cmd::SectionDown,
        Cmd::LinkedRepeat,
        Cmd::Duplicate,
        Cmd::AlternateEnding,
        Cmd::MakeIndependent,
        Cmd::DeleteSection,
    ] {
        actions = actions.push(widgets::square(editor, cmd, 28.0));
    }
    let add = row![
        widgets::field(look, "New section name", &editor.forms.new_section)
            .on_input(|v| Message::Section(SectionMessage::NewName(v)))
            .on_submit(Message::Section(SectionMessage::Add)),
        widgets::icon_action(
            look,
            Icon::Plus,
            "Add",
            Some(Message::Section(SectionMessage::Add))
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    column![list, actions, add].spacing(12).into()
}

fn views(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let score = editor.doc.score();
    let mut col = column![hint(
        look,
        "A view is a named set of instruments: a part, a lead sheet, a rehearsal score."
    )]
    .spacing(10);
    for view in &score.views {
        let id = view.id.clone();
        let mut boxes = column![].spacing(4);
        for inst in &score.instruments {
            let (vid, iid) = (view.id.clone(), inst.id.clone());
            boxes = boxes.push(
                checkbox(view.instruments.contains(&inst.id))
                    .label(inst.name.clone())
                    .on_toggle(move |_| {
                        Message::Score(ScoreMessage::ToggleViewInstrument(vid.clone(), iid.clone()))
                    })
                    .text_size(text_size::BODY)
                    .style(style::check(look)),
            );
        }
        col = col.push(
            container(
                column![
                    widgets::field(look, "View name", &view.name)
                        .on_input(move |s| Message::Score(ScoreMessage::RenameView(id.clone(), s))),
                    boxes,
                    widgets::icon_action(
                        look,
                        Icon::Trash2,
                        "Delete view",
                        Some(Message::Score(ScoreMessage::RemoveView(view.id.clone())))
                    ),
                ]
                .spacing(8),
            )
            .padding(10)
            .style(style::card(look)),
        );
    }
    col.push(
        row![
            widgets::field(look, "New view name", &editor.forms.new_view)
                .on_input(|v| Message::Score(ScoreMessage::NewViewName(v)))
                .on_submit(Message::Score(ScoreMessage::AddView)),
            widgets::icon_action(
                look,
                Icon::Plus,
                "Add",
                Some(Message::Score(ScoreMessage::AddView))
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .into()
}

fn score_panel(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let info = &editor.doc.score().info;
    let field = |label: &'static str, value: &Option<String>, f: InfoField| {
        column![
            caption(look, label),
            widgets::field(look, label, value.as_deref().unwrap_or(""))
                .on_input(move |s| Message::Score(ScoreMessage::Info(f, s))),
        ]
        .spacing(4)
    };
    let mut col = column![
        field("Title", &info.title, InfoField::Title),
        field("Subtitle", &info.subtitle, InfoField::Subtitle),
        field("Composer", &info.composer, InfoField::Composer),
        field("Lyricist", &info.lyricist, InfoField::Lyricist),
        field("Arranger", &info.arranger, InfoField::Arranger),
        field("Copyright", &info.copyright, InfoField::Copyright),
        Space::new().height(4),
        panel_title("Instruments"),
    ]
    .spacing(8);
    for inst in &editor.doc.score().instruments {
        col = col.push(
            row![
                body(inst.name.clone()).width(Length::Fill),
                button(widgets::icon(
                    Icon::Trash2,
                    16.0,
                    look.chrome.text_secondary
                ))
                .padding(4)
                .style(style::button(look, Btn::Ghost))
                .on_press(Message::Score(ScoreMessage::RemoveInstrument(
                    inst.id.clone()
                ))),
            ]
            .align_y(Alignment::Center),
        );
        if let Some(settings) = strings_settings(editor, inst) {
            col = col.push(settings);
        }
    }
    col.push(
        widgets::dropdown(
            look,
            notare_engine::templates::INSTRUMENTS.to_vec(),
            None::<&'static str>,
            |n| Message::Score(ScoreMessage::AddInstrument(n.to_owned())),
        )
        .placeholder("Add instrument…")
        .width(Length::Fill),
    )
    .into()
}

/// Staves, tuning and capo of an instrument with strings.
fn strings_settings<'a>(
    editor: &'a Editor,
    inst: &'a notare_model::Instrument,
) -> Option<Element<'a, Message>> {
    let look = editor.look();
    let view = TabView::of(inst)?;
    let tuning = tuning_of(editor.doc.score(), &inst.staves.first()?.id)?;
    let send = |make: fn(String, String) -> ScoreMessage| {
        let id = inst.id.clone();
        move |s: String| Message::Score(make(id.clone(), s))
    };

    let views = [
        (TabView::Notation, "Notation"),
        (TabView::Both, "Notation and tab"),
        (TabView::Tab, "Tab"),
    ];
    let views: Vec<_> = views.map(|(v, name)| choice(v, name)).to_vec();
    let view_now = views.iter().find(|c| c.value == view).cloned();
    let id = inst.id.clone();
    let staves = widgets::dropdown(look, views, view_now, move |c| {
        Message::Score(ScoreMessage::Staves(id.clone(), c.value))
    });

    let strings = tunings::text(tuning);
    let common = tunings::common(inst);
    let names: Vec<_> = common.iter().map(|t| choice(t.strings, t.name)).collect();
    let name_now = names.iter().find(|c| c.value == strings).cloned();
    let tune = send(ScoreMessage::Tuning);
    let named = widgets::dropdown(look, names, name_now, {
        let tune = tune.clone();
        move |c| tune(c.value.to_owned())
    })
    .placeholder("Custom");

    let draft = editor.forms.tuning.as_ref().filter(|t| t.0 == inst.id);
    let text = draft.map_or(strings, |t| t.1.clone());
    let typed = widgets::field(look, "E2 A2 D3 G3 B3 E4", &text)
        .on_input(send(ScoreMessage::TuningText))
        .on_submit(tune(text));

    let capos: Vec<_> = (0..=12)
        .map(|fret: u8| match fret {
            0 => choice(fret, "No capo"),
            _ => choice(fret, format!("Capo {fret}")),
        })
        .collect();
    let capo_now = capos.iter().find(|c| c.value == tuning.capo).cloned();
    let id = inst.id.clone();
    let capo = widgets::dropdown(look, capos, capo_now, move |c| {
        Message::Score(ScoreMessage::Capo(id.clone(), c.value))
    });

    let id = inst.id.clone();
    let diagrams = checkbox(inst.show_chord_diagrams)
        .label("Chord Diagrams")
        .on_toggle(move |on| Message::Score(ScoreMessage::Diagrams(id.clone(), on)))
        .text_size(text_size::BODY)
        .style(style::check(look));

    let mut col = column![caption(look, "Staves"), staves.width(Length::Fill)].spacing(4);
    if !common.is_empty() {
        col = col
            .push(caption(look, "Tuning"))
            .push(named.width(Length::Fill));
    }
    let col = col
        .push(caption(look, "Strings, from the lowest"))
        .push(typed)
        .push(capo.width(Length::Fill))
        .push(diagrams);
    Some(container(col).padding(10).style(style::card(look)).into())
}

fn inspector(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let width = editor.prefs.inspector_width;
    let score = editor.doc.score();
    let shell = |content: Element<'static, Message>| -> Element<'static, Message> {
        // On a drum staff its drums come first, and on a Chord Symbol its
        // diagram.
        let first = [drums::list(editor), diagrams::card(editor)];
        let all = first.into_iter().flatten().chain([content]);
        let content = column(all).spacing(16);
        container(
            scrollable(content)
                .spacing(8)
                .style(style::scrollbars(look)),
        )
        .padding(12)
        .width(width)
        .height(Length::Fill)
        .style(style::window(look))
        .into()
    };
    let Some(block) = editor.block() else {
        return shell(
            column![
                title("Inspector"),
                hint(look, "Select a section to see its settings.")
            ]
            .spacing(8)
            .into(),
        );
    };
    let Some(section) = score.sections.get(&block.section) else {
        return shell(Space::new().into());
    };
    let kind = match block.kind {
        BlockKind::Source => "Section",
        BlockKind::Ending => "Alternate ending",
        BlockKind::LinkedRepeat { .. } => "Linked repeat: shares the source's music",
        BlockKind::Shelf => "On the Shelf, not in the arrangement",
    };
    let keys: Vec<_> = KEYS.iter().map(|(f, l)| choice(*f, *l)).collect();
    let key_now = plain_key(section).and_then(|now| keys.iter().find(|k| k.value == now).cloned());
    let times: Vec<_> = TIMES
        .iter()
        .map(|(b, t)| choice((*b, *t), format!("{b}/{t}")))
        .collect();
    let time_now =
        plain_time(section).and_then(|now| times.iter().find(|t| t.value == now).cloned());
    let pickups = pickup_buttons(look, section);
    let label = |s: &'static str| caption(look, s);
    let group = |items: Vec<Element<'static, Message>>| column(items).spacing(6);
    let mut instruments = column![].spacing(6);
    for inst in &score.instruments {
        let id = inst.id.clone();
        instruments = instruments.push(
            checkbox(!section.hidden_instruments.contains(&inst.id))
                .label(inst.name.clone())
                .on_toggle(move |_| Message::Section(SectionMessage::ToggleHidden(id.clone())))
                .text_size(text_size::BODY)
                .style(style::check(look)),
        );
    }
    let col = column![
        column![
            title(section_label(score, &block.section)),
            hint(look, kind)
        ]
        .spacing(2),
        group(vec![
            label("Name").into(),
            widgets::field(look, "Section name", &editor.forms.name)
                .on_input(|v| Message::Section(SectionMessage::Name(v)))
                .on_submit(Message::Section(SectionMessage::SubmitName))
                .into(),
        ]),
        row![
            column![
                label("Key"),
                widgets::dropdown(look, keys, key_now, |c| Message::Section(
                    SectionMessage::Key(c.value)
                ))
                .placeholder(key_label(&section.key))
                .width(Length::Fill)
            ]
            .spacing(6)
            .width(Length::FillPortion(3)),
            column![
                label("Time"),
                widgets::dropdown(look, times, time_now, |c| Message::Section(
                    SectionMessage::Time(c.value.0, c.value.1)
                ))
                .placeholder(time_text(*section.time))
                .width(Length::Fill)
            ]
            .spacing(6)
            .width(Length::FillPortion(2)),
        ]
        .spacing(8),
        group(vec![label("Pick-up").into(), pickups]),
        column![
            label("Tempo"),
            row![
                widgets::field(look, "bpm", &editor.forms.bpm)
                    .on_input(|v| Message::Section(SectionMessage::TempoBpm(v)))
                    .on_submit(Message::Section(SectionMessage::SubmitTempo))
                    .width(64),
                widgets::field(look, "Text (Moderato)", &editor.forms.tempo_text)
                    .on_input(|v| Message::Section(SectionMessage::TempoText(v)))
                    .on_submit(Message::Section(SectionMessage::SubmitTempo)),
            ]
            .spacing(6),
            widgets::action(
                look,
                "Set tempo",
                Some(Message::Section(SectionMessage::SubmitTempo))
            ),
        ]
        .spacing(6),
        column![
            label("Transpose section"),
            row![
                widgets::small(editor, Cmd::TransposeDown),
                widgets::small(editor, Cmd::TransposeUp)
            ]
            .spacing(4),
        ]
        .spacing(6),
        column![heading("Instruments in this section"), instruments].spacing(8),
        widgets::small(editor, Cmd::Collapse),
    ]
    .spacing(16);
    shell(col.into())
}

fn preview_panel(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let targets = targets(editor);
    let target_now = targets
        .iter()
        .find(|t| t.value == editor.preview.target)
        .cloned();
    let mut devices = row![].spacing(4);
    for (i, _) in DEVICES.iter().enumerate() {
        devices = devices.push(widgets::small(editor, Cmd::Device(i as u8)));
    }
    let t = editor.preview.transpose;
    let col = column![
        column![
            title("Preview"),
            hint(
                look,
                "What a reader sees in the Notare viewer on this device."
            )
        ]
        .spacing(4),
        column![
            caption(look, "Show"),
            widgets::dropdown(look, targets, target_now, |c| Message::Preview(
                PreviewMessage::Target(c.value)
            ))
            .width(Length::Fill)
        ]
        .spacing(6),
        column![caption(look, "Device"), column![devices].spacing(4)].spacing(6),
        column![
            caption(look, "Orientation"),
            row![
                widgets::small(editor, Cmd::Wrapped),
                widgets::small(editor, Cmd::Panorama)
            ]
            .spacing(4)
        ]
        .spacing(6),
        column![
            caption(look, "Parts"),
            widgets::small(editor, Cmd::MultiBarRests)
        ]
        .spacing(6),
        column![
            caption(
                look,
                format!(
                    "Transpose: {}{t} half step{}",
                    if t > 0 { "+" } else { "" },
                    if t.abs() == 1 { "" } else { "s" }
                )
            ),
            row![
                widgets::icon_action(
                    look,
                    Icon::ArrowDown,
                    "Down",
                    Some(Message::Preview(PreviewMessage::Transpose(-1)))
                ),
                widgets::icon_action(
                    look,
                    Icon::ArrowUp,
                    "Up",
                    Some(Message::Preview(PreviewMessage::Transpose(1)))
                ),
            ]
            .spacing(6),
        ]
        .spacing(6),
        hint(look, "Scroll inside the device to page through."),
    ]
    .spacing(16);
    container(scrollable(col).style(style::scrollbars(look)))
        .padding(12)
        .width(editor.prefs.arrangement_width)
        .height(Length::Fill)
        .style(style::window(look))
        .into()
}

/// The open popover, at the caret or the selection: under the staff, or over
/// it for what goes under the staff and where there is no room.
fn popover(editor: &Editor) -> Option<Element<'_, Message>> {
    const WIDTH: f32 = 320.0;
    const LIST: f32 = 200.0;
    let entry = editor.text_entry.as_ref()?;
    let look = editor.look();
    let choices = editor.input.choices(editor.doc.score(), entry.popover);
    let mut card = column![
        row![
            heading(entry.popover.title()).color(style::color(look.chrome.accent)),
            widgets::fill(),
            button(widgets::icon(Icon::X, 14.0, look.chrome.text_secondary))
                .padding(2)
                .style(style::button(look, Btn::Ghost))
                .on_press(Message::Popover(PopoverMessage::Cancel)),
        ]
        .align_y(Alignment::Center),
        row![
            widgets::field(look, "", &entry.value)
                .id(TEXT_ENTRY)
                .on_input(|v| Message::Popover(PopoverMessage::Input(v)))
                .on_submit(Message::Popover(PopoverMessage::Submit))
                .size(14),
            button(body("Done").font(style::UI_SEMIBOLD))
                .padding([5, 12])
                .style(style::button(look, Btn::Primary))
                .on_press(Message::Popover(PopoverMessage::Submit)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(6);
    card = card.push(match &entry.error {
        Some(why) => caption(look, why.clone()).color(style::color(look.chrome.error)),
        None => caption(look, entry.popover.hint()),
    });
    if !choices.is_empty() {
        let mut list = column![].spacing(1);
        for (i, (typed, name)) in choices.iter().enumerate() {
            let on = entry.choice == Some(i);
            let mut r = row![body(name.clone()).width(Length::Fill)].spacing(8);
            if typed != name {
                r = r.push(caption(look, typed.clone()));
            }
            list = list.push(
                button(r.align_y(Alignment::Center))
                    .width(Length::Fill)
                    .padding([4, 8])
                    .style(style::button(
                        look,
                        if on { Btn::RowActive } else { Btn::Row },
                    ))
                    .on_press(Message::Popover(PopoverMessage::Pick(i))),
            );
        }
        card = card.push(
            container(
                scrollable(list)
                    .style(style::scrollbars(look))
                    .id(POPOVER_LIST),
            )
            .max_height(LIST),
        );
    }
    let card = opaque(
        container(card)
            .padding(10)
            .width(WIDTH)
            .style(style::floating(look)),
    );
    let size = editor.size;
    let at = editor.popover_anchor().unwrap_or(crate::popovers::Anchor {
        x: 16.0,
        top: 80.0,
        bottom: 80.0,
    });
    let height = 84.0 + (choices.len() as f32 * 27.0).min(LIST) + 24.0;
    let gap = 28.0;
    let fits_under = at.bottom + gap + height <= size.height;
    let fits_over = at.top - gap - height >= 0.0;
    let over = matches!(entry.popover, Popover::Lyrics | Popover::Dynamics);
    let under = if over {
        !fits_over
    } else {
        fits_under || !fits_over
    };
    let left = at.x.min(size.width - WIDTH - 8.0).max(8.0);
    let placed = if under {
        let top = (at.bottom + gap).min(size.height - height).max(8.0);
        container(card)
            .align_y(Vertical::Top)
            .height(Length::Fill)
            .padding(iced::Padding {
                top,
                left,
                ..iced::Padding::ZERO
            })
    } else {
        container(card)
            .align_y(Vertical::Bottom)
            .height(at.top - gap)
            .padding(iced::Padding {
                left,
                ..iced::Padding::ZERO
            })
    };
    Some(placed.width(Length::Fill).into())
}

/// What the status bar says about note input: the voice, the value and the
/// ways of typing that are on.
pub(crate) fn input_state(editor: &Editor) -> String {
    let input = &editor.input;
    let value = (0..=8)
        .map(crate::commands::duration)
        .find(|d| d.0 == input.next.duration)
        .map(|d| d.1.trim_end_matches(" note").to_owned())
        .unwrap_or_else(|| input.next.duration.to_string());
    let dots = ".".repeat(usize::from(input.next.dots));
    let mut parts = vec![
        "Note input".to_owned(),
        format!(
            "Voice {}",
            input.cursor.caret.as_ref().map_or(1, |c| c.loc.voice + 1)
        ),
        format!("{value}{dots}"),
    ];
    if input.mode == EntryMode::Insert {
        use notare_engine::edit::InsertScope;
        let scope = match input.dorico.insert_scope {
            _ if !input.prefs.profile.scopes_insert() => "Insert",
            InsertScope::Voice => "Insert (voice)",
            InsertScope::Staff => "Insert (staff)",
            InsertScope::All => "Insert (all staves)",
        };
        parts.push(scope.into());
    } else {
        parts.push("Overwrite".into());
    }
    for (on, name) in [
        (input.dorico.rest_mode, "Rests"),
        (input.dorico.chord_mode, "Chord"),
        (input.dorico.pitch_first, "Pitch before duration"),
        (input.reinput, "Lock duration"),
        (input.next.grace.is_some(), "Grace notes"),
        (editor.doc.force_duration, "Force Duration"),
    ] {
        if on {
            parts.push(name.into());
        }
    }
    if !input.dorico.waiting.is_empty() {
        let names: Vec<String> = input
            .dorico
            .waiting
            .iter()
            .map(|p| {
                let sign = match p.alter {
                    0 => "",
                    1 => "♯",
                    2 => "𝄪",
                    -1 => "♭",
                    _ => "𝄫",
                };
                format!("{:?}{sign}{}", p.step, p.octave)
            })
            .collect();
        parts.push(format!("{} waiting for a duration", names.join(" ")));
    }
    if input.prefs.profile.latches() {
        parts.push(format!("Grid {}", input.dorico.grid));
    }
    parts.join(" · ")
}

/// The status bar: the input mode with its light, messages, the section,
/// zoom and the file.
fn status_bar(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let input = &editor.input;
    let on = input.active;
    let light = container(Space::new())
        .width(8)
        .height(8)
        .style(style::dot(if on {
            look.chrome.accent
        } else {
            look.chrome.control_border
        }));
    let mode = if on {
        input_state(editor)
    } else if editor.read_only {
        "Read-only".to_owned()
    } else if editor.mode == Mode::Preview {
        "Preview".to_owned()
    } else {
        "Note input off".to_owned()
    };
    let mode_text = text(mode)
        .size(text_size::CAPTION)
        .font(style::UI_MEDIUM)
        .color(style::color(if on {
            look.chrome.accent
        } else {
            look.chrome.text_secondary
        }));
    let small = |s: String| {
        text(s)
            .size(text_size::CAPTION)
            .font(style::UI_MEDIUM)
            .color(style::color(look.chrome.text_secondary))
    };
    let mut right = row![].spacing(16).align_y(Alignment::Center);
    if let Some(block) = editor.block() {
        right = right.push(small(block.title.clone()));
    }
    if !input.prefs.instrument_pitch {
        right = right.push(small("Concert pitch".into()));
    }
    if editor.mode == Mode::Edit {
        right = right.push(small(format!("{:.0}%", editor.camera.zoom * 100.0)));
    }
    let file = match (&editor.path, editor.doc.is_dirty()) {
        (_, true) => "Edited".to_owned(),
        (Some(p), false) => p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        (None, false) => "Not saved yet".to_owned(),
    };
    right = right.push(small(file));
    container(
        row![
            light,
            mode_text,
            small(editor.status.clone()).width(Length::Fill),
            right
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([0, 12])
    .height(notare_theme::tokens::size::STATUSBAR)
    .align_y(Vertical::Center)
    .width(Length::Fill)
    .style(style::window(look))
    .into()
}

/// The plain pick-up values: the denominator of the note and its name.
pub const PICKUPS: [(i64, &str); 4] = [(16, "16th"), (8, "8th"), (4, "Quarter"), (2, "Half")];

/// Splits a pick-up into its plain note value and whether it is dotted, when
/// it is one of the offered values.
pub fn pickup_parts(p: notare_model::Fraction) -> Option<(i64, bool)> {
    use notare_model::Fraction;
    PICKUPS.iter().find_map(|&(den, _)| {
        if p == Fraction::new(1, den) {
            Some((den, false))
        } else if p == Fraction::new(3, den * 2) {
            Some((den, true))
        } else {
            None
        }
    })
}

/// The pick-up as a row of note buttons: none, each plain value shorter than
/// a bar, then a dot that adds half the value. A pick-up of another length
/// (from a file) shows as text.
fn pickup_buttons(look: Look, section: &notare_model::Section) -> Element<'static, Message> {
    use notare_model::Fraction;
    let size = widgets::small_height(look) + 4.0;
    let now = section.pickup.filter(|p| !p.is_zero());
    let parts = now.and_then(pickup_parts);
    let bar = section.time.bar_length();
    let pick = |face: Element<'static, Message>,
                on: bool,
                tip: String,
                msg: Option<Message>|
     -> Element<'static, Message> {
        let b = button(container(face).center_x(size).center_y(size))
            .width(size)
            .height(size)
            .padding(0)
            .style(style::button(
                look,
                if on { Btn::Active } else { Btn::Ghost },
            ))
            .on_press_maybe(msg);
        iced::widget::tooltip(
            b,
            container(body(tip))
                .padding([6, 10])
                .style(style::floating(look)),
            iced::widget::tooltip::Position::Bottom,
        )
        .gap(6)
        .into()
    };
    let tint = |on: bool, enabled: bool| widgets::tint(look, enabled, on);
    let mut out = row![pick(
        widgets::face(
            crate::commands::Face::Text("–"),
            size * 0.7,
            tint(now.is_none(), true)
        ),
        now.is_none(),
        "No pick-up".into(),
        Some(Message::Section(SectionMessage::Pickup(0, 1))),
    )]
    .spacing(2)
    .align_y(Alignment::Center);
    let dotted = parts.is_some_and(|(_, d)| d);
    let fits = |den: i64, dot: bool| {
        if dot {
            Fraction::new(3, den * 2) < bar
        } else {
            Fraction::new(1, den) < bar
        }
    };
    for (den, name) in PICKUPS {
        if !fits(den, false) {
            continue;
        }
        let on = parts.is_some_and(|(d, _)| d == den);
        // A new value keeps the dot when the dotted value still fits.
        let msg = if dotted && fits(den, true) {
            Message::Section(SectionMessage::Pickup(3, den * 2))
        } else {
            Message::Section(SectionMessage::Pickup(1, den))
        };
        out = out.push(pick(
            note_value(den, false, size, tint(on, true)),
            on,
            format!("{name} pick-up"),
            Some(msg),
        ));
    }
    let dot_msg = parts.and_then(|(den, d)| {
        if d {
            Some(Message::Section(SectionMessage::Pickup(1, den)))
        } else if fits(den, true) {
            Some(Message::Section(SectionMessage::Pickup(3, den * 2)))
        } else {
            None
        }
    });
    let enabled = dot_msg.is_some();
    out = out.push(pick(
        widgets::face(
            crate::commands::Face::Glyph(crate::icons::Glyph::DOT),
            size * 0.3,
            tint(dotted, enabled),
        ),
        dotted,
        "Dotted pick-up".into(),
        dot_msg,
    ));
    if let Some(p) = now.filter(|_| parts.is_none()) {
        out = out.push(caption(look, format!("{p} of a whole note")));
    }
    out.into()
}

/// A note value drawn with Bravura: `den` is 2 for a half note, 4 for a
/// quarter and so on.
fn note_value(
    den: i64,
    dotted: bool,
    size: f32,
    tint: notare_theme::Rgba,
) -> Element<'static, Message> {
    use crate::icons::Glyph;
    let glyph = match den {
        2 => Glyph::HALF,
        4 => Glyph::QUARTER,
        8 => Glyph::EIGHTH,
        _ => Glyph::SIXTEENTH,
    };
    let note = widgets::face(crate::commands::Face::Glyph(glyph), size * 0.62, tint);
    if !dotted {
        return note;
    }
    row![
        note,
        widgets::face(crate::commands::Face::Glyph(Glyph::DOT), size * 0.3, tint)
    ]
    .align_y(Alignment::Center)
    .into()
}
