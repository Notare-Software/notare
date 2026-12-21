//! Notare's design tokens for Rust.
//!
//! [`tokens`] is generated from `design/tokens.json` by
//! `scripts/gen-tokens.mjs`; the same file feeds the Flutter and web viewers,
//! so a color changed there changes everywhere. This crate adds the types the
//! tokens use and groups them into the [`Chrome`], [`Page`] and [`Score`]
//! palettes the editor reads. See `docs/design.md`.

/// Every token in `design/tokens.json`, generated.
#[rustfmt::skip]
pub mod tokens;

/// A color, 8 bits per channel, not premultiplied, in sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha; 255 is opaque.
    pub a: u8,
}

impl Rgba {
    /// A color from its channels.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Rgba { r, g, b, a }
    }

    /// The same color with another alpha, 0 to 1.
    pub const fn with_alpha(self, alpha: f32) -> Self {
        let a = (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        Rgba { a, ..self }
    }

    /// Channels as 0 to 1.
    pub fn to_f32(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a].map(|c| f32::from(c) / 255.0)
    }

    /// WCAG relative luminance, ignoring alpha.
    pub fn luminance(self) -> f64 {
        let lin = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    /// WCAG contrast ratio against another opaque color, 1 to 21.
    pub fn contrast(self, other: Rgba) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// This color drawn over an opaque background.
    pub fn over(self, background: Rgba) -> Rgba {
        let a = f32::from(self.a) / 255.0;
        let mix = |f: u8, b: u8| (f32::from(f) * a + f32::from(b) * (1.0 - a)).round() as u8;
        Rgba::new(
            mix(self.r, background.r),
            mix(self.g, background.g),
            mix(self.b, background.b),
            255,
        )
    }
}

/// A text style token. Sizes are logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    /// Font size.
    pub size: f32,
    /// Line height.
    pub line_height: f32,
    /// Weight, 100 to 900.
    pub weight: u16,
}

/// Light or dark chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    /// Light chrome.
    #[default]
    Light,
    /// Dark chrome.
    Dark,
}

/// The colors of the editor's chrome: window, panels, ribbon, menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chrome {
    /// Window, panels, ribbon.
    pub window: Rgba,
    /// Floating panels, menus, Keypad.
    pub raised: Rgba,
    /// The desk behind the score strips.
    pub canvas: Rgba,
    /// A hovered button or row.
    pub hover: Rgba,
    /// A pressed button.
    pub pressed: Rgba,
    /// Panel and group dividers.
    pub border: Rgba,
    /// Field and dropdown outlines.
    pub control_border: Rgba,
    /// Labels and values.
    pub text: Rgba,
    /// Group names, hints, shortcuts.
    pub text_secondary: Rgba,
    /// Commands that cannot run now.
    pub text_disabled: Rgba,
    /// Text on an accent fill.
    pub on_accent: Rgba,
    /// Selection, active toggle, focus ring.
    pub accent: Rgba,
    /// Selected row, hovered section.
    pub accent_tint: Rgba,
    /// A pressed accent button.
    pub accent_strong: Rgba,
    /// Errors.
    pub error: Rgba,
    /// Warnings.
    pub warning: Rgba,
}

macro_rules! chrome {
    ($m:ident) => {{
        use tokens::chrome::$m::*;
        Chrome {
            window: surface::WINDOW,
            raised: surface::RAISED,
            canvas: surface::CANVAS,
            hover: surface::HOVER,
            pressed: surface::PRESSED,
            border: border::SUBTLE,
            control_border: border::CONTROL,
            text: text::PRIMARY,
            text_secondary: text::SECONDARY,
            text_disabled: text::DISABLED,
            on_accent: text::ON_ACCENT,
            accent: accent::DEFAULT,
            accent_tint: accent::TINT,
            accent_strong: accent::STRONG,
            error: status::ERROR,
            warning: status::WARNING,
        }
    }};
}

impl Chrome {
    /// Light chrome.
    pub const LIGHT: Chrome = chrome!(light);
    /// Dark chrome.
    pub const DARK: Chrome = chrome!(dark);

    /// The chrome for a mode.
    pub const fn of(mode: Mode) -> Chrome {
        match mode {
            Mode::Light => Chrome::LIGHT,
            Mode::Dark => Chrome::DARK,
        }
    }
}

/// Paper and ink for the score: the viewers' themes and the editor's page
/// options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PageTheme {
    /// Ink on white paper.
    #[default]
    Light,
    /// Light ink on a dark page.
    Dark,
    /// Brown ink on cream paper.
    Sepia,
}

/// A page's colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// The paper.
    pub paper: Rgba,
    /// Notes, staves and text.
    pub ink: Rgba,
    /// The playback cursor.
    pub cursor: Rgba,
}

impl Page {
    /// The colors of a page theme.
    pub const fn of(theme: PageTheme) -> Page {
        use tokens::page::*;
        match theme {
            PageTheme::Light => Page {
                paper: light::PAPER,
                ink: light::INK,
                cursor: light::CURSOR,
            },
            PageTheme::Dark => Page {
                paper: dark::PAPER,
                ink: dark::INK,
                cursor: dark::CURSOR,
            },
            PageTheme::Sepia => Page {
                paper: sepia::PAPER,
                ink: sepia::INK,
                cursor: sepia::CURSOR,
            },
        }
    }
}

/// Colors the editor draws on the score.
pub mod score {
    use super::{Rgba, tokens};

    /// Selected notes in voice 1 to 4, as Sibelius colours them.
    pub const VOICES: [Rgba; 4] = [
        tokens::score::VOICE1,
        tokens::score::VOICE2,
        tokens::score::VOICE3,
        tokens::score::VOICE4,
    ];
    pub use tokens::score::{LINKED, OUTOFRANGE, SELECTION_FILL, SHADOW};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_text_meets_wcag_aa() {
        for chrome in [Chrome::LIGHT, Chrome::DARK] {
            assert!(chrome.text.contrast(chrome.window) >= 4.5);
            assert!(chrome.text_secondary.contrast(chrome.window) >= 4.5);
            assert!(chrome.text_secondary.contrast(chrome.raised) >= 4.5);
            assert!(chrome.on_accent.contrast(chrome.accent) >= 4.5);
            assert!(chrome.accent.contrast(chrome.window) >= 3.0, "focus ring");
            assert!(chrome.error.contrast(chrome.window) >= 4.5);
        }
    }

    #[test]
    fn page_ink_and_voices_are_readable() {
        for theme in [PageTheme::Light, PageTheme::Dark, PageTheme::Sepia] {
            let page = Page::of(theme);
            assert!(page.ink.contrast(page.paper) >= 7.0, "{theme:?}");
        }
        let white = Page::of(PageTheme::Light).paper;
        for voice in score::VOICES {
            assert!(voice.contrast(white) >= 4.2);
        }
    }

    #[test]
    fn alpha_tokens_blend() {
        let tint = Chrome::LIGHT.accent_tint.over(Chrome::LIGHT.window);
        assert_eq!(tint.a, 255);
        assert!(tint.contrast(Chrome::LIGHT.text) > 10.0);
    }
}
