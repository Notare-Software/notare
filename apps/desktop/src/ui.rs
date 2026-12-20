//! The editor window's widgets.

use std::fmt;
use std::sync::Arc;

use iced::widget::{
    button, checkbox, column, container, pick_list, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};
use notare_engine::edit::{EntryMode, InfoField};
use notare_engine::input::{KeyCode, KeyPress, Mods, PadKey, Profile, TextRequest};
use notare_engine::templates::{self, Template};
use notare_model::Fraction;

use crate::app::{Editor, EntryAction, Message, Mode, Panel};
use crate::board::BlockKind;
use crate::painter::{BoardPainter, DEVICES};
use crate::surface;

const SMALL: u32 = 12;
const SIDE_WIDTH: f32 = 250.0;
/// The id of the lyrics and Chord Symbol box, focused when it opens.
pub const TEXT_ENTRY: &str = "text-entry";

/// The whole window.
pub fn view(editor: &Editor) -> Element<'_, Message> {
    let canvas: Element<'_, Message> = match editor.mode {
        Mode::Edit => surface::surface(
            editor.renderer.backend,
            Arc::new(BoardPainter {
                board: Arc::clone(&editor.board),
                camera: editor.camera,
                marks: editor.marks(),
                revision: editor.revision(),
            }),
            editor.scale,
            |e| Some(Message::Surface(e)),
        ),
        Mode::Preview => match editor.preview_painter() {
            Some(painter) => surface::surface(
                editor.renderer.backend,
                Arc::new(painter),
                editor.scale,
                |e| Some(Message::Surface(e)),
            ),
            None => container(text("Laying out…")).center(Length::Fill).into(),
        },
    };
    let mut middle = column![canvas].height(Length::Fill);
    if let Some(entry) = text_entry(editor) {
        middle = middle.push(entry);
    }
    let side = match editor.mode {
        Mode::Edit => left_panel(editor),
        Mode::Preview => preview_panel(editor),
    };
    let mut body = row![side, rule::vertical(1), middle].height(Length::Fill);
    if editor.mode == Mode::Edit {
        body = body.push(rule::vertical(1)).push(inspector(editor));
    }
    let mut page = column![toolbar(editor), rule::horizontal(1)];
    if editor.mode == Mode::Edit {
        page = page.push(keypad(editor)).push(rule::horizontal(1));
    }
    if editor.about {
        page = page.push(about(editor)).push(rule::horizontal(1));
    }
    page.push(body)
        .push(rule::horizontal(1))
        .push(status_bar(editor))
        .into()
}

fn small(label: impl text::IntoFragment<'static>) -> iced::widget::Text<'static> {
    text(label).size(SMALL)
}

fn tool(label: &str, message: Option<Message>) -> Element<'static, Message> {
    button(small(label.to_owned()))
        .padding([3, 8])
        .style(button::secondary)
        .on_press_maybe(message)
        .into()
}

fn toggle(label: &str, on: bool, message: Message) -> Element<'static, Message> {
    button(small(label.to_owned()))
        .padding([3, 8])
        .style(if on {
            button::primary
        } else {
            button::secondary
        })
        .on_press(message)
        .into()
}

/// A labelled value for pick lists.
#[derive(Debug, Clone, PartialEq)]
struct Choice<T> {
    value: T,
    label: String,
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn choice<T>(value: T, label: impl Into<String>) -> Choice<T> {
    Choice {
        value,
        label: label.into(),
    }
}

fn toolbar(editor: &Editor) -> Element<'_, Message> {
    let templates: Vec<Choice<Template>> = Template::ALL
        .iter()
        .map(|t| choice(*t, format!("New {}", t.name())))
        .collect();
    let new = pick_list(templates, None::<Choice<Template>>, |c| {
        Message::New(c.value)
    })
    .placeholder("New…")
    .text_size(SMALL)
    .padding([3, 8]);
    let undo = editor.doc.undo_label().map(|l| format!("Undo {l}"));
    let redo = editor.doc.redo_label().map(|l| format!("Redo {l}"));
    let profiles = vec![
        choice(Profile::Sibelius, "Sibelius keys"),
        choice(Profile::FinaleSimple, "Finale Simple keys"),
    ];
    let current = profiles
        .iter()
        .find(|p| p.value == editor.input.profile)
        .cloned();
    let profile = pick_list(profiles, current, |c| Message::Profile(c.value))
        .text_size(SMALL)
        .padding([3, 8]);
    row![
        new,
        tool("Open", Some(Message::Open)),
        tool("Save", Some(Message::Save)),
        tool("Save As", Some(Message::SaveAs)),
        rule::vertical(1),
        tool(
            undo.as_deref().unwrap_or("Undo"),
            undo.is_some().then_some(Message::Undo)
        ),
        tool(
            redo.as_deref().unwrap_or("Redo"),
            redo.is_some().then_some(Message::Redo)
        ),
        rule::vertical(1),
        toggle("Edit", editor.mode == Mode::Edit, Message::Mode(Mode::Edit)),
        toggle(
            "Preview",
            editor.mode == Mode::Preview,
            Message::Mode(Mode::Preview)
        ),
        rule::vertical(1),
        tool("−", Some(Message::Zoom(0.8))),
        small(format!("{:.0}%", editor.camera.zoom * 100.0)),
        tool("+", Some(Message::Zoom(1.25))),
        tool("Fit", Some(Message::FitWidth)),
        rule::vertical(1),
        checkbox(editor.input.mode == EntryMode::Insert)
            .label("Insert")
            .on_toggle(Message::InsertMode)
            .text_size(SMALL),
        checkbox(!editor.input.instrument_pitch)
            .label("Concert pitch")
            .on_toggle(|c| Message::InstrumentPitch(!c))
            .text_size(SMALL),
        space().width(Length::Fill),
        profile,
        toggle("About", editor.about, Message::About(!editor.about)),
    ]
    .spacing(6)
    .padding([6, 8])
    .height(38)
    .align_y(Alignment::Center)
    .into()
}

/// The key a Keypad button stands for in the current key map.
fn pad_key(editor: &Editor, action: Pad) -> KeyPress {
    let sib = editor.input.profile == Profile::Sibelius;
    let code = match action {
        Pad::Rest if sib => KeyCode::Pad(PadKey::Digit(0)),
        Pad::Rest => KeyCode::Digit(0),
        Pad::Dot if sib => KeyCode::Pad(PadKey::Dot),
        Pad::Dot => KeyCode::Symbol('.'),
        Pad::Tie if sib => KeyCode::Pad(PadKey::Enter),
        Pad::Tie => KeyCode::Letter('t'),
        Pad::Natural if sib => KeyCode::Pad(PadKey::Digit(7)),
        Pad::Natural => KeyCode::Letter('n'),
        Pad::Sharp if sib => KeyCode::Pad(PadKey::Digit(8)),
        Pad::Sharp => KeyCode::Symbol('+'),
        Pad::Flat if sib => KeyCode::Pad(PadKey::Digit(9)),
        Pad::Flat => KeyCode::Symbol('-'),
        Pad::Triplet if sib => {
            return KeyPress::with(
                KeyCode::Digit(3),
                Mods {
                    command: true,
                    ..Default::default()
                },
            );
        }
        Pad::Triplet => KeyCode::Digit(9),
        Pad::Text(kind) => {
            let letter = match kind {
                TextRequest::Lyric => 'l',
                TextRequest::ChordSymbol => 'k',
                TextRequest::Expression => 'e',
                TextRequest::Technique => 't',
                TextRequest::RehearsalMark => 'r',
            };
            return KeyPress::with(
                KeyCode::Letter(letter),
                Mods {
                    command: true,
                    ..Default::default()
                },
            );
        }
        Pad::Grace => {
            return KeyPress::with(
                KeyCode::Letter('g'),
                Mods {
                    command: true,
                    ..Default::default()
                },
            );
        }
    };
    KeyPress::plain(code)
}

#[derive(Debug, Clone, Copy)]
enum Pad {
    Rest,
    Dot,
    Tie,
    Natural,
    Sharp,
    Flat,
    Triplet,
    Grace,
    Text(TextRequest),
}

fn keypad(editor: &Editor) -> Element<'_, Message> {
    let input = &editor.input;
    let durations = [
        (Fraction::new(1, 1), "Whole"),
        (Fraction::new(1, 2), "Half"),
        (Fraction::new(1, 4), "Quarter"),
        (Fraction::new(1, 8), "8th"),
        (Fraction::new(1, 16), "16th"),
        (Fraction::new(1, 32), "32nd"),
    ];
    let mut values = row![].spacing(3);
    for (dur, label) in durations {
        values = values.push(toggle(
            label,
            input.duration == dur,
            Message::Keypad(editor.duration_key(dur)),
        ));
    }
    let k = |p| Message::Keypad(pad_key(editor, p));
    let voice = input.caret.as_ref().map_or(0, |c| c.loc.voice);
    let mut voices = row![small("Voice")].spacing(3).align_y(Alignment::Center);
    for v in 0..4 {
        voices = voices.push(toggle(&(v + 1).to_string(), voice == v, Message::Voice(v)));
    }
    row![
        toggle(
            if input.active {
                "Note input: on"
            } else {
                "Note input: off"
            },
            input.active,
            Message::ToggleInput
        ),
        values,
        toggle("Dot", input.dots > 0, k(Pad::Dot)),
        tool("Rest", Some(k(Pad::Rest))),
        tool("Tie", Some(k(Pad::Tie))),
        tool("Triplet", Some(k(Pad::Triplet))),
        tool("Grace", Some(k(Pad::Grace))),
        rule::vertical(1),
        toggle("Natural", input.accidental == Some(0), k(Pad::Natural)),
        toggle("Sharp", input.accidental == Some(1), k(Pad::Sharp)),
        toggle("Flat", input.accidental == Some(-1), k(Pad::Flat)),
        rule::vertical(1),
        voices,
        rule::vertical(1),
        tool("Lyrics", Some(k(Pad::Text(TextRequest::Lyric)))),
        tool("Chord", Some(k(Pad::Text(TextRequest::ChordSymbol)))),
        tool("Text", Some(k(Pad::Text(TextRequest::Expression)))),
        tool("Mark", Some(k(Pad::Text(TextRequest::RehearsalMark)))),
    ]
    .spacing(6)
    .padding([5, 8])
    .height(34)
    .align_y(Alignment::Center)
    .into()
}

fn left_panel(editor: &Editor) -> Element<'_, Message> {
    let tabs = row![
        toggle(
            "Arrangement",
            editor.panel == Panel::Arrangement,
            Message::Panel(Panel::Arrangement)
        ),
        toggle(
            "Views",
            editor.panel == Panel::Views,
            Message::Panel(Panel::Views)
        ),
        toggle(
            "Score",
            editor.panel == Panel::Score,
            Message::Panel(Panel::Score)
        ),
    ]
    .spacing(3);
    let body = match editor.panel {
        Panel::Arrangement => arrangement(editor),
        Panel::Views => views(editor),
        Panel::Score => score_panel(editor),
    };
    container(column![tabs, scrollable(body).height(Length::Fill)].spacing(8))
        .padding(8)
        .width(SIDE_WIDTH)
        .height(Length::Fill)
        .into()
}

fn arrangement(editor: &Editor) -> Element<'_, Message> {
    let score = editor.doc.score();
    let selected = editor.block().and_then(|b| b.entry);
    let mut list = column![].spacing(2);
    for (i, entry) in score.arrangement.iter().enumerate() {
        let Some(section) = score.sections.get(&entry.section_id) else {
            continue;
        };
        let source = score.arrangement[..i]
            .iter()
            .any(|e| e.section_id == entry.section_id);
        let mut label = format!("{}. {}", i + 1, section.name);
        if source {
            label.push_str("  (linked repeat)");
        } else if section.ending_of.is_some() {
            label.push_str("  (ending)");
        }
        list = list.push(
            button(small(label))
                .width(Length::Fill)
                .padding([4, 6])
                .style(if selected == Some(i) {
                    button::primary
                } else {
                    button::text
                })
                .on_press(Message::SelectEntry(i)),
        );
    }
    let is_repeat = matches!(
        editor.block().map(|b| &b.kind),
        Some(BlockKind::LinkedRepeat { .. })
    );
    let has = selected.is_some();
    let act = |a: EntryAction| has.then_some(Message::Entry(a));
    let actions = column![
        row![
            tool("Up", act(EntryAction::Up)),
            tool("Down", act(EntryAction::Down)),
            tool("Remove", act(EntryAction::Delete)),
        ]
        .spacing(3),
        row![
            tool("Linked repeat", act(EntryAction::LinkedRepeat)),
            tool("Duplicate", act(EntryAction::Duplicate)),
        ]
        .spacing(3),
        row![
            tool("Add ending", act(EntryAction::AddEnding)),
            tool(
                "Make independent",
                is_repeat.then_some(Message::Entry(EntryAction::MakeIndependent))
            ),
        ]
        .spacing(3),
    ]
    .spacing(3);
    let add = row![
        text_input("New section name", &editor.forms.new_section)
            .on_input(Message::NewSectionName)
            .on_submit(Message::AddSection)
            .size(SMALL)
            .padding(4),
        tool("Add section", Some(Message::AddSection)),
    ]
    .spacing(3)
    .align_y(Alignment::Center);
    column![list, actions, add].spacing(10).into()
}

fn views(editor: &Editor) -> Element<'_, Message> {
    let score = editor.doc.score();
    let mut col = column![small(
        "A view is a named set of instruments: a part, a lead sheet, a rehearsal score."
    )]
    .spacing(10);
    for view in &score.views {
        let id = view.id.clone();
        let mut boxes = column![].spacing(2);
        for inst in &score.instruments {
            let (vid, iid) = (view.id.clone(), inst.id.clone());
            boxes = boxes.push(
                checkbox(view.instruments.contains(&inst.id))
                    .label(inst.name.clone())
                    .on_toggle(move |_| Message::ToggleViewInstrument(vid.clone(), iid.clone()))
                    .text_size(SMALL),
            );
        }
        col = col.push(
            container(
                column![
                    text_input("View name", &view.name)
                        .on_input(move |s| Message::RenameView(id.clone(), s))
                        .size(SMALL)
                        .padding(4),
                    boxes,
                    tool("Delete view", Some(Message::RemoveView(view.id.clone()))),
                ]
                .spacing(4),
            )
            .padding(6)
            .style(container::bordered_box),
        );
    }
    col.push(
        row![
            text_input("New view name", &editor.forms.new_view)
                .on_input(Message::NewViewName)
                .on_submit(Message::AddView)
                .size(SMALL)
                .padding(4),
            tool("Add view", Some(Message::AddView)),
        ]
        .spacing(3)
        .align_y(Alignment::Center),
    )
    .into()
}

fn score_panel(editor: &Editor) -> Element<'_, Message> {
    let info = &editor.doc.score().info;
    let field = |label: &'static str, value: &Option<String>, f: InfoField| {
        column![
            small(label),
            text_input(label, value.as_deref().unwrap_or(""))
                .on_input(move |s| Message::Info(f, s))
                .size(SMALL)
                .padding(4),
        ]
        .spacing(2)
    };
    let mut col = column![
        field("Title", &info.title, InfoField::Title),
        field("Subtitle", &info.subtitle, InfoField::Subtitle),
        field("Composer", &info.composer, InfoField::Composer),
        field("Lyricist", &info.lyricist, InfoField::Lyricist),
        field("Arranger", &info.arranger, InfoField::Arranger),
        field("Copyright", &info.copyright, InfoField::Copyright),
        text("Instruments").size(14),
    ]
    .spacing(6);
    for inst in &editor.doc.score().instruments {
        col = col.push(
            row![
                small(inst.name.clone()).width(Length::Fill),
                tool("Remove", Some(Message::RemoveInstrument(inst.id.clone()))),
            ]
            .align_y(Alignment::Center),
        );
    }
    let names: Vec<&'static str> = templates::INSTRUMENTS.to_vec();
    col.push(
        pick_list(names, None::<&'static str>, |n| {
            Message::AddInstrument(n.to_owned())
        })
        .placeholder("Add instrument…")
        .text_size(SMALL),
    )
    .into()
}

const KEYS: [(i8, &str); 15] = [
    (-7, "C♭ major"),
    (-6, "G♭ major"),
    (-5, "D♭ major"),
    (-4, "A♭ major"),
    (-3, "E♭ major"),
    (-2, "B♭ major"),
    (-1, "F major"),
    (0, "C major"),
    (1, "G major"),
    (2, "D major"),
    (3, "A major"),
    (4, "E major"),
    (5, "B major"),
    (6, "F♯ major"),
    (7, "C♯ major"),
];

const TIMES: [(u32, u32); 9] = [
    (2, 4),
    (3, 4),
    (4, 4),
    (5, 4),
    (6, 4),
    (2, 2),
    (3, 8),
    (6, 8),
    (12, 8),
];

fn inspector(editor: &Editor) -> Element<'_, Message> {
    let score = editor.doc.score();
    let Some(block) = editor.block() else {
        return container(small("Select a section to see its settings."))
            .padding(8)
            .width(SIDE_WIDTH)
            .into();
    };
    let Some(section) = score.sections.get(&block.section) else {
        return space().width(SIDE_WIDTH).into();
    };
    let kind = match block.kind {
        BlockKind::Source => "Section",
        BlockKind::Ending => "Alternate ending",
        BlockKind::LinkedRepeat { .. } => "Linked repeat (shares the source's music)",
        BlockKind::Shelf => "On the shelf (not in the arrangement)",
    };
    let keys: Vec<Choice<i8>> = KEYS.iter().map(|(f, l)| choice(*f, *l)).collect();
    let key_now = keys.iter().find(|k| k.value == section.key.fifths).cloned();
    let times: Vec<Choice<(u32, u32)>> = TIMES
        .iter()
        .map(|(b, t)| choice((*b, *t), format!("{b}/{t}")))
        .collect();
    let time_now = times
        .iter()
        .find(|t| t.value == (section.time.beats, section.time.beat_type))
        .cloned();
    let pickups: Vec<Choice<u32>> = (0..4)
        .map(|q| {
            choice(
                q,
                if q == 0 {
                    "No pick-up".to_owned()
                } else {
                    format!("Pick-up: {q} beat{}", if q > 1 { "s" } else { "" })
                },
            )
        })
        .collect();
    let quarters = section
        .pickup
        .map_or(0, |p| (p.to_f64() * 4.0).round().max(0.0) as u32);
    let pickup_now = pickups.iter().find(|p| p.value == quarters).cloned();
    let label = |s: &'static str| small(s);
    let mut col = column![
        text(&section.name).size(16),
        small(kind),
        label("Name"),
        text_input("Section name", &editor.forms.name)
            .on_input(Message::SectionName)
            .on_submit(Message::SubmitSectionName)
            .size(SMALL)
            .padding(4),
        label("Key"),
        pick_list(keys, key_now, |c| Message::SectionKey(c.value)).text_size(SMALL),
        label("Time"),
        pick_list(times, time_now, |c| Message::SectionTime(
            c.value.0, c.value.1
        ))
        .text_size(SMALL),
        pick_list(pickups, pickup_now, |c| Message::SectionPickup(c.value)).text_size(SMALL),
        label("Tempo"),
        row![
            text_input("bpm", &editor.forms.bpm)
                .on_input(Message::TempoBpm)
                .on_submit(Message::SubmitTempo)
                .size(SMALL)
                .padding(4)
                .width(60),
            text_input("Text (Moderato)", &editor.forms.tempo_text)
                .on_input(Message::TempoText)
                .on_submit(Message::SubmitTempo)
                .size(SMALL)
                .padding(4),
        ]
        .spacing(3),
        tool("Set tempo", Some(Message::SubmitTempo)),
        label("Transpose section"),
        row![
            tool("Down a half step", Some(Message::TransposeSection(-1))),
            tool("Up", Some(Message::TransposeSection(1))),
        ]
        .spacing(3),
        label("Instruments in this section"),
    ]
    .spacing(5);
    for inst in &score.instruments {
        let id = inst.id.clone();
        col = col.push(
            checkbox(!section.hidden_instruments.contains(&inst.id))
                .label(inst.name.clone())
                .on_toggle(move |_| Message::ToggleHidden(id.clone()))
                .text_size(SMALL),
        );
    }
    col = col.push(tool("Collapse or expand", Some(Message::ToggleCollapsed)));
    container(scrollable(col.padding(8)))
        .width(SIDE_WIDTH)
        .height(Length::Fill)
        .into()
}

fn preview_panel(editor: &Editor) -> Element<'_, Message> {
    let score = editor.doc.score();
    let mut targets = vec![choice(None, "Full score")];
    for view in &score.views {
        targets.push(choice(
            Some(view.id.clone()),
            format!("View: {}", view.name),
        ));
    }
    for inst in &score.instruments {
        targets.push(choice(
            Some(inst.id.clone()),
            format!("Part: {}", inst.name),
        ));
    }
    let target_now = targets
        .iter()
        .find(|t| t.value == editor.preview.target)
        .cloned();
    let devices: Vec<Choice<usize>> = DEVICES
        .iter()
        .enumerate()
        .map(|(i, (name, _, _))| choice(i, *name))
        .collect();
    let device_now = devices.get(editor.preview.device).cloned();
    let t = editor.preview.transpose;
    column![
        text("Preview").size(16),
        small("What a reader sees in the Notare viewer on this device."),
        small("Show"),
        pick_list(targets, target_now, |c| Message::PreviewTarget(c.value)).text_size(SMALL),
        small("Device"),
        pick_list(devices, device_now, |c| Message::PreviewDevice(c.value)).text_size(SMALL),
        checkbox(editor.preview.landscape)
            .label("Landscape (one long line)")
            .on_toggle(Message::PreviewLandscape)
            .text_size(SMALL),
        small(format!(
            "Transpose: {}{t} half step{}",
            if t > 0 { "+" } else { "" },
            if t.abs() == 1 { "" } else { "s" }
        )),
        row![
            tool("Down", Some(Message::PreviewTranspose(-1))),
            tool("Up", Some(Message::PreviewTranspose(1))),
        ]
        .spacing(3),
        small("Scroll inside the device to page through."),
    ]
    .spacing(6)
    .padding(8)
    .width(SIDE_WIDTH)
    .into()
}

fn text_entry(editor: &Editor) -> Option<Element<'_, Message>> {
    let entry = editor.text_entry.as_ref()?;
    let (label, hint) = match entry.kind {
        TextRequest::Lyric => (
            "Lyrics",
            "Space moves to the next note, a hyphen splits a word, Enter finishes",
        ),
        TextRequest::ChordSymbol => (
            "Chord Symbol",
            "C, Am7, F/A, Bb7(b9)… Space moves to the next note, Enter finishes",
        ),
        TextRequest::Expression => ("Expression", "Enter adds it"),
        TextRequest::Technique => ("Technique", "Enter adds it"),
        TextRequest::RehearsalMark => ("Rehearsal Mark", "Enter adds it at this bar"),
    };
    Some(
        container(
            row![
                small(label),
                text_input(hint, &entry.value)
                    .id(TEXT_ENTRY)
                    .on_input(Message::TextInput)
                    .on_submit(Message::TextSubmit)
                    .size(14)
                    .padding(5),
                tool("Done", Some(Message::TextSubmit)),
                tool("Cancel", Some(Message::TextCancel)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 8])
        .style(container::bordered_box)
        .into(),
    )
}

fn about(editor: &Editor) -> Element<'_, Message> {
    row![
        small(format!(
            "Notare {} · Renderer: {} ({})",
            env!("CARGO_PKG_VERSION"),
            editor.renderer.backend.name(),
            editor.renderer.reason
        )),
        checkbox(editor.prefs.force_cpu_rendering)
            .label("Force CPU rendering (next start)")
            .on_toggle(Message::ForceCpu)
            .text_size(SMALL),
    ]
    .spacing(16)
    .padding([6, 8])
    .align_y(Alignment::Center)
    .into()
}

fn status_bar(editor: &Editor) -> Element<'_, Message> {
    let input = &editor.input;
    let mut parts = Vec::new();
    if editor.read_only {
        parts.push("Read-only".to_owned());
    }
    if input.active {
        let mut value = format!("{}", input.duration);
        for _ in 0..input.dots {
            value.push('.');
        }
        parts.push(format!(
            "Note input · {value} · voice {}{}",
            input.caret.as_ref().map_or(1, |c| c.loc.voice + 1),
            if input.mode == EntryMode::Insert {
                " · Insert"
            } else {
                ""
            }
        ));
    }
    if let Some(block) = editor.block() {
        parts.push(block.title.clone());
    }
    let path = editor
        .path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Not saved yet".into());
    row![
        small(editor.status.clone()).width(Length::Fill),
        small(parts.join(" · ")),
        small(path),
    ]
    .spacing(16)
    .padding([4, 8])
    .into()
}
