//! The ribbon: seven tabs in Sibelius order, each a row of labelled groups of
//! large and small buttons. [`groups`] is the ribbon as data, so the gate
//! test can check that every step it takes is a button on the ribbon.

use std::fmt;

use iced::alignment::Horizontal;
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Element, Length};
use notare_engine::input::{Profile, key_label, time_text};
use notare_engine::templates;
use notare_model::{KeyMode, Section, TimeSignature};

use crate::app::{
    Editor, InputMessage, Message, PreviewMessage, ScoreMessage, SectionMessage, WindowMessage,
};
use crate::commands::Cmd;
use crate::icons::Icon;
use crate::keymaps;
use crate::shell::Tab;
use crate::style::{self, Btn, text_size};
use crate::widgets::{self, caption, vline};

/// A dropdown in the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picker {
    /// Add an instrument.
    Instrument,
    /// The selected section's key.
    Key,
    /// The selected section's time signature.
    Time,
    /// The keyboard profile.
    Profile,
    /// Preview's target: full score, a view or a part.
    Target,
}

/// One control in a group.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A large button.
    Large(Cmd),
    /// A column of up to three small buttons.
    Small(Vec<Cmd>),
    /// Rows of square buttons (glyphs, voices).
    Squares(Vec<Vec<Cmd>>),
    /// A dropdown.
    Pick(Picker),
}

/// A labelled group of controls.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The name under the group.
    pub name: &'static str,
    /// Its controls, left to right.
    pub items: Vec<Item>,
}

fn group(name: &'static str, items: Vec<Item>) -> Group {
    Group { name, items }
}

/// The groups of a tab.
#[expect(clippy::too_many_lines, reason = "one list of the ribbon")]
pub fn groups(tab: Tab) -> Vec<Group> {
    use Cmd::*;
    use Item::{Large as L, Pick as P, Small as S, Squares as Q};
    match tab {
        Tab::Home => vec![
            group("Clipboard", vec![L(Paste), S(vec![Cut, Copy, PasteLinked])]),
            group(
                "Instruments",
                vec![
                    P(Picker::Instrument),
                    L(ChangeInstrument),
                    S(vec![RemoveInstrument, InstrumentUp, InstrumentDown]),
                    S(vec![TabStaff, TabOnly, DrumMap]),
                ],
            ),
            group(
                "Select",
                vec![S(vec![SelectAll, SelectSection, SelectNone])],
            ),
            group("Find", vec![S(vec![Find, FindNext, GoToBar])]),
            group(
                "Undo history",
                vec![L(Undo), L(Redo), S(vec![UndoHistory, RedoHistory])],
            ),
            group("Score", vec![L(ScoreInfo), L(Palette)]),
        ],
        Tab::NoteInput => vec![
            group(
                "Input",
                vec![
                    L(NoteInput),
                    S(vec![Insert, Keypad, ReinputPitches]),
                    S(vec![LaptopKeys, ForceDuration]),
                ],
            ),
            group(
                "Durations",
                // Two rows: a third did not fit the ribbon's height.
                vec![Q(vec![
                    vec![
                        Duration(7),
                        Duration(0),
                        Duration(1),
                        Duration(2),
                        Dot,
                        DoubleDot,
                    ],
                    vec![
                        Duration(3),
                        Duration(4),
                        Duration(5),
                        Duration(6),
                        Rest,
                        BarRest,
                    ],
                ])],
            ),
            group(
                "Accidentals",
                vec![Q(vec![vec![Sharp, Flat], vec![Natural]])],
            ),
            group(
                "Voice",
                vec![Q(vec![vec![Voice(0), Voice(1)], vec![Voice(2), Voice(3)]])],
            ),
            group(
                "Tuplets",
                vec![
                    L(Triplet),
                    Q(vec![
                        vec![Tuplet(2), Tuplet(4), Tuplet(5), TupletRatio],
                        vec![Tuplet(6), Tuplet(7), Tuplet(9), StickyTuplets],
                    ]),
                ],
            ),
            group(
                "Grace notes",
                vec![Q(vec![vec![Grace], vec![Appoggiatura]])],
            ),
            group("Ties", vec![L(Tie)]),
            group(
                "Edit",
                vec![
                    L(Repeat),
                    S(vec![Respell, Flip, SwapVoices]),
                    S(vec![MoveStaffUp, MoveStaffDown, NoteTools]),
                    S(vec![StringUp, StringDown]),
                ],
            ),
            group("Noteheads", vec![L(Noteheads), S(vec![GhostNote, NoStem])]),
            group("Tie shape", vec![S(vec![FlipTie, AutomaticTie, LetRing])]),
            group(
                "Beams",
                vec![Q(vec![vec![Beam(0), Beam(1)], vec![Beam(2)]])],
            ),
            group("Keyboard", vec![P(Picker::Profile)]),
        ],
        Tab::Notations => vec![
            group("Clefs", vec![L(Clef)]),
            group("Key signature", vec![P(Picker::Key), S(vec![KeySignature])]),
            group(
                "Time signature",
                vec![P(Picker::Time), S(vec![TimeSignature])],
            ),
            group(
                "Bars",
                vec![
                    S(vec![AddBar, InsertBar, DeleteBars]),
                    S(vec![IrregularBar]),
                    L(Barline),
                ],
            ),
            group(
                "Articulations",
                vec![Q(vec![
                    vec![Accent, Staccato, Tenuto, Marcato, Stress, MoreArticulations],
                    vec![Staccatissimo, Fermata, BreathMark, Caesura, Unstress],
                ])],
            ),
            group("Holds", vec![L(Holds)]),
            group("Lines", vec![L(Slur), S(vec![Hairpin, Diminuendo, Lines])]),
            group("Ornaments", vec![L(Ornaments)]),
            group("Dynamics", vec![L(Dynamic)]),
            group("Jazz", vec![Q(vec![vec![Scoop, Fall], vec![Plop, Doit]])]),
            group(
                "Tremolos",
                vec![
                    L(Tremolos),
                    Q(vec![
                        vec![Tremolo(1), Tremolo(2), Tremolo(3), BuzzRoll],
                        vec![Tremolo(4), Tremolo(5), TremoloWithNext],
                    ]),
                ],
            ),
            group(
                "Arpeggios",
                vec![Q(vec![
                    vec![Arpeggio(0), Arpeggio(1)],
                    vec![Arpeggio(2), Arpeggio(3)],
                ])],
            ),
            group("Fingering", vec![L(Fingering)]),
        ],
        Tab::Text => vec![
            group("Lyrics", vec![L(Lyrics)]),
            group(
                "Chord Symbols",
                vec![L(ChordSymbol), S(vec![ChordDiagrams, ChordDiagram])],
            ),
            group("Expression", vec![L(Expression)]),
            group("Technique", vec![L(Technique)]),
            group("Rehearsal Mark", vec![L(RehearsalMark)]),
            group("Tempo", vec![L(Tempo)]),
            group("Text", vec![L(StaffText), L(SystemText)]),
            group("Cue notes", vec![L(Cue), S(vec![AddCueNotes, PasteAsCue])]),
            group("Text styles", vec![L(TextStyles)]),
        ],
        Tab::Sections => vec![
            group(
                "Section",
                vec![
                    L(NewSection),
                    S(vec![RenameSection, Collapse, DeleteSection]),
                ],
            ),
            group(
                "Repeats",
                vec![L(LinkedRepeat), L(Duplicate), L(MakeIndependent)],
            ),
            group("Endings", vec![L(AlternateEnding), S(vec![MakeEndings])]),
            group("Order", vec![S(vec![SectionUp, SectionDown])]),
            group(
                "Transpose section",
                vec![S(vec![TransposeUp, TransposeDown])],
            ),
            group("Shelf", vec![L(Shelf)]),
        ],
        Tab::Play => vec![
            group("Transport", vec![L(Play), S(vec![Rewind])]),
            group("Mixer", vec![L(Mixer)]),
            group("MIDI", vec![L(MidiInput)]),
        ],
        Tab::View => vec![
            group("Mode", vec![L(EditMode), L(PreviewMode)]),
            group(
                "Target",
                vec![P(Picker::Target), S(vec![Panorama, Wrapped])],
            ),
            group(
                "Device frame",
                vec![S(vec![Device(0), Device(1), Device(2)])],
            ),
            group("Pitch", vec![L(ConcertPitch)]),
            group("Parts", vec![L(MultiBarRests)]),
            group(
                "Zoom",
                vec![S(vec![ZoomIn, ZoomOut]), S(vec![Fit, Zoom100])],
            ),
            group(
                "Panels",
                vec![
                    S(vec![ArrangementPanel, InspectorPanel, Keypad]),
                    S(vec![HidePanels]),
                ],
            ),
            group("Theme", vec![S(vec![ThemeSystem, ThemeLight, ThemeDark])]),
            group("Page", vec![S(vec![PageWhite, PageDark, PageSepia])]),
            group("Density", vec![L(Compact)]),
        ],
    }
}

/// Every command on a tab.
pub fn commands(tab: Tab) -> Vec<Cmd> {
    let mut out = Vec::new();
    for g in groups(tab) {
        for item in g.items {
            match item {
                Item::Large(c) => out.push(c),
                Item::Small(cs) => out.extend(cs),
                Item::Squares(rows) => out.extend(rows.into_iter().flatten()),
                Item::Pick(_) => {}
            }
        }
    }
    out
}

/// The tab a command lives on, if it is on the ribbon.
pub fn tab_of(cmd: Cmd) -> Option<Tab> {
    Tab::ALL.into_iter().find(|t| commands(*t).contains(&cmd))
}

/// A labelled value for dropdowns.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    /// The value.
    pub value: T,
    /// What the list shows.
    pub label: String,
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// A [`Choice`].
pub fn choice<T>(value: T, label: impl Into<String>) -> Choice<T> {
    Choice {
        value,
        label: label.into(),
    }
}

/// Key signatures by fifths.
pub const KEYS: [(i8, &str); 15] = [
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

/// Common time signatures.
pub const TIMES: [(u32, u32); 9] = [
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

/// Preview's targets: the full score, each view, each part.
pub fn targets(editor: &Editor) -> Vec<Choice<Option<String>>> {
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
    targets
}

/// A section's key when it is one of [`KEYS`], the major keys.
pub fn plain_key(section: &Section) -> Option<i8> {
    let key = &section.key;
    (!key.open && key.mode != Some(KeyMode::Minor)).then_some(key.fifths)
}

/// A section's meter when it is written as [`TIMES`] are, in plain numbers.
pub fn plain_time(section: &Section) -> Option<(u32, u32)> {
    let time = *section.time;
    (time == TimeSignature::new(time.beats, time.beat_type)).then_some((time.beats, time.beat_type))
}

fn picker<'a>(editor: &'a Editor, which: Picker) -> Element<'a, Message> {
    let look = editor.look();
    let section = editor
        .selected_section()
        .and_then(|id| editor.doc.score().sections.get(id));
    let edit = editor.editing();
    let width = 150.0;
    let el: Element<'a, Message> = match which {
        Picker::Instrument => widgets::dropdown(
            look,
            templates::INSTRUMENTS.to_vec(),
            None::<&'static str>,
            |n| Message::Score(ScoreMessage::AddInstrument(n.to_owned())),
        )
        .placeholder("Add instrument…")
        .width(width)
        .into(),
        Picker::Key => {
            let keys: Vec<Choice<i8>> = KEYS.iter().map(|(f, l)| choice(*f, *l)).collect();
            let now = section
                .and_then(plain_key)
                .and_then(|now| keys.iter().find(|k| k.value == now).cloned());
            if let Some(section) = section.filter(|_| edit) {
                widgets::dropdown(look, keys, now, |c| {
                    Message::Section(SectionMessage::Key(c.value))
                })
                .placeholder(key_label(&section.key))
                .width(width)
                .into()
            } else {
                disabled_pick(look, "Select a section", width)
            }
        }
        Picker::Time => {
            let times: Vec<Choice<(u32, u32)>> = TIMES
                .iter()
                .map(|(b, t)| choice((*b, *t), format!("{b}/{t}")))
                .collect();
            let now = section
                .and_then(plain_time)
                .and_then(|now| times.iter().find(|t| t.value == now).cloned());
            if let Some(section) = section.filter(|_| edit) {
                widgets::dropdown(look, times, now, |c| {
                    Message::Section(SectionMessage::Time(c.value.0, c.value.1))
                })
                .placeholder(time_text(*section.time))
                .width(110)
                .into()
            } else {
                disabled_pick(look, "Select a section", width)
            }
        }
        Picker::Profile => {
            let profiles: Vec<Choice<Profile>> = Profile::ALL
                .iter()
                .map(|p| choice(*p, keymaps::of(*p).label))
                .collect();
            let now = profiles
                .iter()
                .find(|p| p.value == editor.input.prefs.profile)
                .cloned();
            widgets::dropdown(look, profiles, now, |c| {
                Message::Input(InputMessage::Profile(c.value))
            })
            .width(130)
            .into()
        }
        Picker::Target => {
            let targets = targets(editor);
            let now = targets
                .iter()
                .find(|t| t.value == editor.preview.target)
                .cloned();
            widgets::dropdown(look, targets, now, |c| {
                Message::Preview(PreviewMessage::Target(c.value))
            })
            .width(width)
            .into()
        }
    };
    container(el).center_y(Length::Fill).into()
}

fn disabled_pick<'a>(
    look: crate::style::Look,
    label: &'static str,
    width: f32,
) -> Element<'a, Message> {
    let pad = ((look.density.control() - 18.0) / 2.0).max(2.0);
    button(widgets::hint(look, label))
        .width(width)
        .padding([pad, 8.0])
        .style(style::button(look, Btn::Outline))
        .into()
}

fn item<'a>(editor: &'a Editor, item: Item) -> Element<'a, Message> {
    match item {
        Item::Large(c) => widgets::large(editor, c),
        Item::Small(cs) => column(cs.into_iter().map(|c| widgets::small(editor, c))).into(),
        Item::Squares(rows) => {
            let size = if editor.look().density == crate::style::Density::Compact {
                26.0
            } else {
                30.0
            };
            column(rows.into_iter().map(|r| {
                row(r.into_iter().map(|c| widgets::square(editor, c, size)))
                    .spacing(2)
                    .into()
            }))
            .spacing(2)
            .into()
        }
        Item::Pick(p) => picker(editor, p),
    }
}

/// The tab names row.
fn tabs(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let collapsed = editor.prefs.ribbon_collapsed;
    let mut tabs = row![]
        .spacing(2)
        .height(Length::Fill)
        .align_y(Alignment::End);
    for tab in Tab::ALL {
        let on = editor.shell.tab == tab && !collapsed;
        let label = text(tab.name())
            .size(text_size::HEADING)
            .wrapping(text::Wrapping::None)
            .font(if on {
                style::UI_SEMIBOLD
            } else {
                style::UI_MEDIUM
            });
        let underline = container(
            container(Space::new())
                .width(Length::Fill)
                .height(2)
                .style(style::underline(look, on)),
        )
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Bottom);
        // The stack takes the label's size; the underline fills its width.
        let face = iced::widget::stack![column![label, Space::new().height(7)], underline];
        let b = button(face)
            .padding([6, 12])
            .style(style::button(
                look,
                if on { Btn::TabActive } else { Btn::Tab },
            ))
            .on_press(Message::Window(WindowMessage::RibbonTab(tab)));
        // Double-click a tab to collapse or expand the ribbon.
        tabs = tabs.push(mouse_area(b).on_double_click(Message::Run(Cmd::Ribbon)));
    }
    let palette = button(
        row![
            widgets::icon(Icon::Search, 16.0, look.chrome.text_secondary),
            widgets::hint(look, "Search commands"),
            text(
                Cmd::Palette
                    .shortcut(editor.input.prefs.profile)
                    .unwrap_or_default()
            )
            .size(text_size::CAPTION)
            .color(style::color(look.chrome.text_secondary)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .style(style::button(look, Btn::Outline))
    .on_press(Message::Run(Cmd::Palette));
    let chevron = widgets::tip(
        editor,
        Cmd::Ribbon,
        button(widgets::icon(
            if collapsed {
                Icon::ChevronDown
            } else {
                Icon::ChevronUp
            },
            18.0,
            look.chrome.text_secondary,
        ))
        .padding(4)
        .style(style::button(look, Btn::Ghost))
        .on_press(Message::Run(Cmd::Ribbon)),
    );
    row![
        tabs,
        widgets::fill(),
        container(palette).center_y(Length::Fill),
        container(chevron).center_y(Length::Fill)
    ]
    .spacing(8)
    .padding([0, 8])
    .height(notare_theme::tokens::size::RIBBON_TABS)
    .into()
}

/// The ribbon: tabs, and the open tab's groups unless collapsed.
pub fn view(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let mut col = column![tabs(editor)];
    if !editor.prefs.ribbon_collapsed {
        // The group's controls above its name; fixed heights, because the
        // horizontal scroller gives its content no height to fill.
        let height = look.density.ribbon_body();
        let controls = height - 4.0 - 16.0;
        let mut body = row![].height(height).align_y(Alignment::Start);
        let groups = groups(editor.shell.tab);
        let n = groups.len();
        for (i, g) in groups.into_iter().enumerate() {
            let items = row(g.items.into_iter().map(|it| item(editor, it)))
                .spacing(4)
                .height(controls)
                .align_y(Alignment::Center);
            let name = caption(look, g.name)
                .wrapping(text::Wrapping::None)
                .align_x(Horizontal::Center)
                .width(Length::Fill)
                .height(16);
            body = body.push(
                column![items, name]
                    .padding([2, 8])
                    .width(Length::Shrink)
                    .align_x(Alignment::Center),
            );
            if i + 1 < n {
                body = body.push(container(vline(look)).padding([10, 0]).height(height));
            }
        }
        col = col.push(widgets::hline(look)).push(
            scrollable(body)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(4).scroller_width(4),
                ))
                .style(style::scrollbars(look))
                .height(height),
        );
    }
    container(col)
        .width(Length::Fill)
        .style(style::window(look))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_has_groups_and_no_command_is_on_two_tabs() {
        let mut seen: Vec<Cmd> = Vec::new();
        for tab in Tab::ALL {
            assert!(!groups(tab).is_empty());
            for c in commands(tab) {
                // The Keypad toggle is on Note Input and in View's panels.
                if c == Cmd::Keypad {
                    continue;
                }
                assert!(!seen.contains(&c), "{c:?} on two tabs");
                seen.push(c);
            }
        }
    }
}
