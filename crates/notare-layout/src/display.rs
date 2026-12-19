//! The display list: what every renderer paints.
//!
//! Coordinates are in staff spaces (the distance between two staff lines), with
//! x to the right and y down. Renderers multiply by their staff space in pixels.
//! Glyphs use SMuFL code points; one font em is 4 staff spaces, and a glyph's
//! origin sits on the baseline at `(x, y)`.

use serde::{Deserialize, Serialize};

/// Everything a renderer needs to paint one layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayList {
    /// Version of this display list format, so renderers can refuse a mismatch.
    pub version: u32,
    /// Total width in staff spaces.
    pub width: f32,
    /// Total height in staff spaces.
    pub height: f32,
    /// Items in paint order.
    pub items: Vec<Item>,
}

/// The display list format version written by this crate.
pub const DISPLAY_LIST_VERSION: u32 = 1;

/// One thing to paint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    /// A music font glyph.
    Glyph {
        /// SMuFL code point, for example `0xE0A4` for a black notehead.
        codepoint: u32,
        /// Baseline origin x.
        x: f32,
        /// Baseline origin y.
        y: f32,
    },
    /// A straight line with square caps.
    Line {
        /// Start x.
        x1: f32,
        /// Start y.
        y1: f32,
        /// End x.
        x2: f32,
        /// End y.
        y2: f32,
        /// Stroke width.
        thickness: f32,
    },
    /// Plain text in the UI font (section names, Chord Symbols, lyrics).
    Text {
        /// The text.
        text: String,
        /// Anchor x.
        x: f32,
        /// Baseline y.
        y: f32,
        /// Font size in staff spaces.
        size: f32,
        /// Horizontal alignment around `x`.
        align: Align,
        /// Typeface role.
        style: TextStyle,
    },
}

/// Horizontal alignment of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Align {
    Start,
    Center,
    End,
}

/// The role of a piece of text, which decides its typeface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum TextStyle {
    SectionName,
    ChordSymbol,
    Lyric,
    InstrumentName,
}

impl DisplayList {
    /// Parses a display list from JSON.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Writes the display list as compact JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a display list always serializes")
    }
}
