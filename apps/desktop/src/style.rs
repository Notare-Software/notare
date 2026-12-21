//! The editor's look: the Iced theme and widget styles, built from the design
//! tokens in `notare-theme` (see `docs/design.md`). Widget code asks for a
//! style by role (a ribbon button, a panel, a field), never for a color.

use iced::border::Radius;
use iced::widget::button as iced_button;
use iced::widget::{checkbox, container, pick_list, scrollable, svg, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector, font};
use notare_theme::tokens::{radius, size, r#type};
use notare_theme::{Chrome, Mode, Page, PageTheme, Rgba};

/// Inter, the interface font.
pub const UI: Font = Font::with_name("Inter");
/// Inter Medium, for captions.
pub const UI_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..UI
};
/// Inter SemiBold, for headings and tab names.
pub const UI_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..UI
};

/// The fonts the window loads: Inter in four weights. Music glyphs on
/// buttons are drawn from Bravura's outlines (`widgets::glyph`).
pub const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../../fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../../fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../../fonts/inter/Inter-Bold.ttf"),
];

/// Text sizes, from the type tokens.
pub mod text_size {
    use super::r#type;

    /// Inspector header, dialog titles.
    pub const TITLE: f32 = r#type::TITLE.size;
    /// Panel section names, ribbon tab names.
    pub const HEADING: f32 = r#type::HEADING.size;
    /// Labels, menu items, fields.
    pub const BODY: f32 = r#type::BODY.size;
    /// Ribbon group names, shortcuts, status bar.
    pub const CAPTION: f32 = r#type::CAPTION.size;
    /// Bar:beat positions, tempo.
    pub const MONO: f32 = r#type::MONO.size;
}

/// An Iced color from a token.
pub fn color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.0)
}

/// A Vello color from a token.
pub fn vello(c: Rgba) -> vello::peniko::Color {
    vello::peniko::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

/// Regular or Compact density (Preferences).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    /// The default sizes.
    #[default]
    Regular,
    /// Smaller controls and ribbon for small laptop screens.
    Compact,
}

impl Density {
    /// Fields, dropdowns and buttons in panels.
    pub fn control(self) -> f32 {
        match self {
            Density::Regular => size::CONTROL,
            Density::Compact => size::CONTROL_COMPACT,
        }
    }

    /// The ribbon's body below the tabs.
    pub fn ribbon_body(self) -> f32 {
        match self {
            Density::Regular => size::RIBBON_BODY,
            Density::Compact => size::RIBBON_BODY_COMPACT,
        }
    }

    /// A large ribbon button's height.
    pub fn large_button(self) -> f32 {
        self.ribbon_body() - 20.0
    }

    /// A large ribbon button's icon.
    pub fn large_icon(self) -> f32 {
        match self {
            Density::Regular => size::ICON_LARGE,
            Density::Compact => 24.0,
        }
    }
}

/// Everything the widgets need to pick their colors: the chrome, the page
/// and the density.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Light or dark chrome.
    pub mode: Mode,
    /// Chrome colors.
    pub chrome: Chrome,
    /// The page's paper and ink.
    pub page: Page,
    /// Regular or Compact.
    pub density: Density,
}

impl Look {
    /// The look for a chrome mode, page theme and density.
    pub fn new(mode: Mode, page: PageTheme, density: Density) -> Self {
        Look {
            mode,
            chrome: Chrome::of(mode),
            page: Page::of(page),
            density,
        }
    }

    /// The Iced theme: the chrome as its palette, so widgets without a
    /// style of their own still match.
    pub fn theme(&self) -> Theme {
        let c = &self.chrome;
        Theme::custom(
            match self.mode {
                Mode::Light => "Notare Light",
                Mode::Dark => "Notare Dark",
            },
            iced::theme::Palette {
                background: color(c.window),
                text: color(c.text),
                primary: color(c.accent),
                success: color(c.accent),
                warning: color(c.warning),
                danger: color(c.error),
            },
        )
    }
}

fn radius(r: f32) -> Radius {
    r.into()
}

fn shadow(mode: Mode) -> Shadow {
    // The one elevation floating panels use.
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, if mode == Mode::Dark { 0.5 } else { 0.16 }),
        offset: Vector::new(0.0, 4.0),
        blur_radius: 16.0,
    }
}

// ---------------------------------------------------------------- containers

/// The window, panels and ribbon.
pub fn window(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color(look.chrome.window).into()),
        text_color: Some(color(look.chrome.text)),
        ..Default::default()
    }
}

/// A floating panel: menus, Keypad, Command palette, toasts.
pub fn floating(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color(look.chrome.raised).into()),
        text_color: Some(color(look.chrome.text)),
        border: Border {
            color: color(look.chrome.border),
            width: 1.0,
            radius: radius(radius::FLOATING),
        },
        shadow: shadow(look.mode),
        ..Default::default()
    }
}

/// The outline of one Keypad key, so the pad reads like a keyboard's.
pub fn key_outline(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        border: Border {
            color: color(look.chrome.control_border),
            width: 1.0,
            radius: radius(notare_theme::tokens::radius::CONTROL),
        },
        ..Default::default()
    }
}

/// A card inside a panel, such as a view in the Views tab.
pub fn card(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color(look.chrome.raised).into()),
        border: Border {
            color: color(look.chrome.border),
            width: 1.0,
            radius: radius(radius::PANEL),
        },
        ..Default::default()
    }
}

/// A 1 px divider.
pub fn divider(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color(look.chrome.border).into()),
        ..Default::default()
    }
}

/// A divider that can be dragged (panel edges): accent while hovered.
pub fn handle(look: Look, hot: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(
            color(if hot {
                look.chrome.accent
            } else {
                look.chrome.border
            })
            .into(),
        ),
        ..Default::default()
    }
}

/// A tinted band: the text entry box, the selected row.
pub fn tinted(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color(look.chrome.accent_tint).into()),
        ..Default::default()
    }
}

/// The scrim behind a modal panel (Command palette, Preferences).
pub fn scrim(look: Look) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(
            Color::from_rgba(
                0.0,
                0.0,
                0.0,
                if look.mode == Mode::Dark { 0.45 } else { 0.18 },
            )
            .into(),
        ),
        ..Default::default()
    }
}

/// A small filled dot: the note-input light in the status bar.
pub fn dot(fill: Rgba) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color(fill).into()),
        border: Border {
            radius: radius(4.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The active ribbon tab's underline.
pub fn underline(look: Look, on: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: on.then(|| color(look.chrome.accent).into()),
        ..Default::default()
    }
}

// ---------------------------------------------------------------- buttons

/// How a button looks at rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    /// No fill until hovered: ribbon, menus, toolbars.
    Ghost,
    /// A toggle that is on: accent tint and accent text.
    Active,
    /// The one main action in a dialog or the Start page.
    Primary,
    /// An outlined button in panels.
    Outline,
    /// A ribbon tab.
    Tab,
    /// A ribbon tab that is selected.
    TabActive,
    /// A row in a list (arrangement, palette): full width, no border.
    Row,
    /// A selected row.
    RowActive,
}

/// The style of a button role.
pub fn button(look: Look, kind: Btn) -> impl Fn(&Theme, iced_button::Status) -> iced_button::Style {
    move |_, status| {
        let c = look.chrome;
        let (hover, pressed) = (color(c.hover), color(c.pressed));
        let disabled = status == iced_button::Status::Disabled;
        let bg = |rest: Option<Color>| match status {
            iced_button::Status::Hovered => Some(rest.unwrap_or(hover)),
            iced_button::Status::Pressed => Some(pressed),
            _ => rest,
        };
        let r = radius(radius::CONTROL);
        let text = if disabled {
            color(c.text_disabled)
        } else {
            color(c.text)
        };
        let style =
            |background: Option<Color>, text_color: Color, border: Border| iced_button::Style {
                background: background.map(Background::Color),
                text_color,
                border,
                shadow: Shadow::default(),
                snap: true,
            };
        match kind {
            Btn::Ghost | Btn::Tab | Btn::Row => style(
                if disabled { None } else { bg(None) },
                if kind == Btn::Tab && !disabled {
                    color(c.text_secondary)
                } else {
                    text
                },
                Border {
                    radius: if kind == Btn::Row { radius(4.0) } else { r },
                    ..Default::default()
                },
            ),
            Btn::TabActive => style(
                bg(None),
                color(c.accent),
                Border {
                    radius: r,
                    ..Default::default()
                },
            ),
            Btn::Active | Btn::RowActive => style(
                Some(match status {
                    iced_button::Status::Hovered | iced_button::Status::Pressed => {
                        color(c.accent_tint.with_alpha(0.24))
                    }
                    _ => color(c.accent_tint),
                }),
                if disabled {
                    color(c.text_disabled)
                } else {
                    color(c.accent)
                },
                Border {
                    radius: if kind == Btn::RowActive {
                        radius(4.0)
                    } else {
                        r
                    },
                    ..Default::default()
                },
            ),
            Btn::Primary => style(
                Some(if disabled {
                    color(c.text_disabled)
                } else if status == iced_button::Status::Pressed {
                    color(c.accent_strong)
                } else {
                    color(c.accent)
                }),
                color(c.on_accent),
                Border {
                    radius: r,
                    ..Default::default()
                },
            ),
            Btn::Outline => style(
                if disabled { None } else { bg(None) },
                text,
                Border {
                    color: color(c.control_border),
                    width: 1.0,
                    radius: r,
                },
            ),
        }
    }
}

// ---------------------------------------------------------------- fields

/// Text fields.
pub fn field(look: Look) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let c = look.chrome;
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: color(c.raised).into(),
            border: Border {
                color: if focused {
                    color(c.accent)
                } else {
                    color(c.control_border)
                },
                width: if focused { 2.0 } else { 1.0 },
                radius: radius(radius::CONTROL),
            },
            icon: color(c.text_secondary),
            placeholder: color(c.text_secondary),
            value: color(c.text),
            selection: color(c.accent_tint.with_alpha(0.3)),
        }
    }
}

/// Dropdowns.
pub fn dropdown(look: Look) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| {
        let c = look.chrome;
        let open = matches!(status, pick_list::Status::Opened { .. });
        pick_list::Style {
            text_color: color(c.text),
            placeholder_color: color(c.text_secondary),
            handle_color: color(c.text_secondary),
            background: if status == pick_list::Status::Hovered {
                color(c.hover.over(c.raised)).into()
            } else {
                color(c.raised).into()
            },
            border: Border {
                color: if open {
                    color(c.accent)
                } else {
                    color(c.control_border)
                },
                width: 1.0,
                radius: radius(radius::CONTROL),
            },
        }
    }
}

/// The open list of a dropdown.
pub fn dropdown_menu(look: Look) -> impl Fn(&Theme) -> iced::overlay::menu::Style {
    move |_| {
        let c = look.chrome;
        iced::overlay::menu::Style {
            background: color(c.raised).into(),
            border: Border {
                color: color(c.border),
                width: 1.0,
                radius: radius(radius::CONTROL),
            },
            text_color: color(c.text),
            selected_text_color: color(c.accent),
            selected_background: color(c.accent_tint).into(),
            shadow: shadow(look.mode),
        }
    }
}

/// Checkboxes.
pub fn check(look: Look) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
    move |_, status| {
        let c = look.chrome;
        let (checked, hovered, disabled) = match status {
            checkbox::Status::Active { is_checked } => (is_checked, false, false),
            checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
            checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
        };
        checkbox::Style {
            background: if checked {
                color(if disabled { c.text_disabled } else { c.accent }).into()
            } else if hovered {
                color(c.hover.over(c.raised)).into()
            } else {
                color(c.raised).into()
            },
            icon_color: color(c.on_accent),
            border: Border {
                color: if checked {
                    color(c.accent)
                } else {
                    color(c.control_border)
                },
                width: 1.0,
                radius: radius(4.0),
            },
            text_color: Some(color(if disabled { c.text_disabled } else { c.text })),
        }
    }
}

/// Thin scrollbars that stay out of the way.
pub fn scrollbars(look: Look) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        let c = look.chrome;
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: color(c.control_border).into(),
                border: Border {
                    radius: radius(3.0),
                    ..Default::default()
                },
            },
        };
        style.vertical_rail = rail;
        style.horizontal_rail = rail;
        style.container = container::Style::default();
        style
    }
}

/// Icons follow the text color they sit in.
pub fn icon(tint: Rgba) -> impl Fn(&Theme, svg::Status) -> svg::Style {
    move |_, _| svg::Style {
        color: Some(color(tint)),
    }
}
