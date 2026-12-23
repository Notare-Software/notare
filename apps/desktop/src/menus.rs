//! The menu bar: File, Edit, View, Notations, Sections and Help, each item with its
//! shortcut. A slim in-window bar drawn with `iced_aw`'s menu widget.

use iced::widget::{button, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};
use iced_aw::menu::{self, Item, Menu, MenuBar};
use notare_engine::templates::Template;

use crate::app::{Editor, FileMessage, Message, WindowMessage};
use crate::commands::Cmd;
use crate::style::{self, Btn, Look, text_size};
use crate::widgets::{self, body};

/// A row in a menu: a command, a separator, or a submenu.
enum Entry {
    Cmd(Cmd),
    Line,
    Sub(&'static str, Vec<Entry>),
    Recent,
}

fn entries(name: &str) -> Vec<Entry> {
    use Cmd::*;
    use Entry::{Cmd as C, Line};
    match name {
        "File" => vec![
            C(Start),
            Entry::Sub(
                "New from template",
                Template::ALL.iter().map(|t| C(New(*t))).collect(),
            ),
            C(Open),
            Entry::Recent,
            Line,
            C(Save),
            C(SaveAs),
            Line,
            C(Import),
            C(Export),
            Line,
            C(ScoreInfo),
            C(Preferences),
            Line,
            C(Quit),
        ],
        "Edit" => vec![
            C(Undo),
            C(Redo),
            C(UndoHistory),
            C(RedoHistory),
            Line,
            C(Cut),
            C(Copy),
            C(Paste),
            C(PasteLinked),
            C(PasteAsCue),
            Line,
            C(SelectAll),
            C(SelectSection),
            C(SelectNone),
            Line,
            C(Find),
            C(FindNext),
            C(GoToBar),
            Line,
            C(Palette),
        ],
        "View" => vec![
            C(EditMode),
            C(PreviewMode),
            Entry::Sub(
                "Device frame",
                vec![
                    C(Device(0)),
                    C(Device(1)),
                    C(Device(2)),
                    Line,
                    C(Wrapped),
                    C(Panorama),
                ],
            ),
            C(ConcertPitch),
            C(MultiBarRests),
            Line,
            C(ZoomIn),
            C(ZoomOut),
            C(Fit),
            C(Zoom100),
            Line,
            C(ArrangementPanel),
            C(InspectorPanel),
            C(Keypad),
            C(HidePanels),
            C(Ribbon),
            Line,
            Entry::Sub("Theme", vec![C(ThemeSystem), C(ThemeLight), C(ThemeDark)]),
            Entry::Sub("Page", vec![C(PageWhite), C(PageDark), C(PageSepia)]),
            C(Compact),
        ],
        "Notations" => vec![
            C(KeySignature),
            C(TimeSignature),
            C(Clef),
            C(Barline),
            C(Tempo),
            Line,
            C(Dynamic),
            C(Technique),
            C(Ornaments),
            C(Tremolos),
            C(Holds),
            C(MoreArticulations),
            C(Fingering),
            Line,
            C(Lyrics),
            C(ChordSymbol),
            C(ChordDiagram),
            C(RehearsalMark),
            C(ChangeInstrument),
            C(Cue),
            C(AddCueNotes),
            C(StaffText),
            C(SystemText),
            Line,
            C(Noteheads),
            C(FlipTie),
            C(AutomaticTie),
            C(LetRing),
            Line,
            C(IrregularBar),
            C(NoteTools),
            C(TupletRatio),
        ],
        "Sections" => vec![
            C(NewSection),
            C(RenameSection),
            Line,
            C(LinkedRepeat),
            C(Duplicate),
            C(MakeIndependent),
            C(AlternateEnding),
            C(MakeEndings),
            Line,
            C(SectionUp),
            C(SectionDown),
            C(TransposeUp),
            C(TransposeDown),
            C(Collapse),
            Line,
            C(Shelf),
            C(DeleteSection),
        ],
        _ => vec![C(Shortcuts), C(ReportBug), Line, C(About)],
    }
}

type MItem<'a> = Item<'a, Message, iced::Theme, iced::Renderer>;

fn row_button<'a>(
    look: Look,
    label: String,
    right: Option<String>,
    on: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    let tint = if message.is_some() {
        look.chrome.text
    } else {
        look.chrome.text_disabled
    };
    let check = if on { "✓" } else { "" };
    let mut r = row![
        text(check)
            .size(text_size::BODY)
            .width(16)
            .color(style::color(look.chrome.accent)),
        body(label).color(style::color(tint)).width(Length::Fill),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    if let Some(right) = right {
        r = r.push(
            text(right)
                .size(text_size::CAPTION)
                .color(style::color(look.chrome.text_secondary)),
        );
    }
    button(r)
        .width(Length::Fill)
        .padding([5, 10])
        .style(style::button(look, Btn::Row))
        .on_press_maybe(message)
        .into()
}

fn item<'a>(editor: &Editor, entry: Entry) -> MItem<'a> {
    let look = editor.look();
    match entry {
        Entry::Cmd(c) => {
            let mut label = c.name();
            if c == Cmd::Undo
                && let Some(l) = editor.doc.undo_label()
            {
                label = format!("Undo {l}");
            }
            if c == Cmd::Redo
                && let Some(l) = editor.doc.redo_label()
            {
                label = format!("Redo {l}");
            }
            Item::new(row_button(
                look,
                label,
                c.shortcut(editor.input.prefs.profile),
                editor.is_on(c),
                editor.can(c).then_some(Message::Run(c)),
            ))
        }
        Entry::Line => Item::new(
            container(widgets::hline(look))
                .padding([4, 8])
                .width(Length::Fill),
        ),
        Entry::Sub(name, children) => Item::with_menu(
            row_button(
                look,
                name.to_owned(),
                Some("›".into()),
                false,
                Some(Message::Window(WindowMessage::Pointer(
                    editor.shell.pointer,
                ))),
            ),
            menu(editor, children),
        ),
        Entry::Recent => {
            let recent = &editor.prefs.recent;
            let children: Vec<MItem<'a>> = if recent.is_empty() {
                vec![Item::new(row_button(
                    look,
                    "No recent files".into(),
                    None,
                    false,
                    None,
                ))]
            } else {
                recent
                    .iter()
                    .map(|p| {
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        Item::new(row_button(
                            look,
                            name,
                            None,
                            false,
                            Some(Message::File(FileMessage::OpenRecent(p.clone()))),
                        ))
                    })
                    .collect()
            };
            Item::with_menu(
                row_button(
                    look,
                    "Open recent".into(),
                    Some("›".into()),
                    false,
                    Some(Message::Window(WindowMessage::Pointer(
                        editor.shell.pointer,
                    ))),
                ),
                Menu::new(children).width(280).offset(4.0).padding(4),
            )
        }
    }
}

fn menu<'a>(
    editor: &Editor,
    entries: Vec<Entry>,
) -> Menu<'a, Message, iced::Theme, iced::Renderer> {
    Menu::new(entries.into_iter().map(|e| item(editor, e)).collect())
        .width(260)
        .offset(4.0)
        .padding(4)
}

fn bar_style(look: Look) -> impl Fn(&iced::Theme, iced_aw::style::Status) -> menu::Style {
    move |_, _| {
        let c = look.chrome;
        menu::Style {
            bar_background: Background::Color(Color::TRANSPARENT),
            bar_border: Border::default(),
            bar_shadow: Shadow::default(),
            menu_background: style::color(c.raised).into(),
            menu_border: Border {
                color: style::color(c.border),
                width: 1.0,
                radius: notare_theme::tokens::radius::PANEL.into(),
            },
            menu_shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.18),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            path: style::color(c.hover).into(),
            path_border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
        }
    }
}

/// The in-window menu bar.
pub fn view(editor: &Editor) -> Element<'_, Message> {
    let look = editor.look();
    let roots: Vec<MItem<'_>> = ["File", "Edit", "View", "Notations", "Sections", "Help"]
        .into_iter()
        .map(|name| {
            let title = button(body(name))
                .padding([4, 10])
                .style(style::button(look, Btn::Ghost))
                .on_press(Message::Window(WindowMessage::Pointer(
                    editor.shell.pointer,
                )));
            Item::with_menu(title, menu(editor, entries(name)))
        })
        .collect();
    let bar = MenuBar::new(roots)
        .spacing(2)
        .padding([2, 4])
        .close_on_item_click_global(true)
        .style(bar_style(look));
    container(
        row![
            container(
                iced::widget::svg(crate::icons::brand::mark())
                    .width(16)
                    .height(16)
            )
            .padding([0, 6]),
            bar
        ]
        .align_y(Alignment::Center),
    )
    .height(notare_theme::tokens::size::MENUBAR)
    .width(Length::Fill)
    .center_y(notare_theme::tokens::size::MENUBAR)
    .style(style::window(look))
    .into()
}
