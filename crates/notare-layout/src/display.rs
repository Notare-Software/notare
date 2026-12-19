//! The display list: what every renderer paints.
//!
//! Coordinates are in staff spaces (the distance between two staff lines), with
//! x to the right and y down. Renderers multiply by their staff space in pixels.
//! Glyphs use SMuFL code points; one font em is 4 staff spaces (times the
//! glyph's `scale`), and a glyph's origin sits on the baseline at `(x, y)`.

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
pub const DISPLAY_LIST_VERSION: u32 = 2;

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
        /// Size relative to the normal music font size (grace notes, clef
        /// changes, braces). Omitted when 1.
        #[serde(default = "one", skip_serializing_if = "is_one")]
        scale: f32,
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
    /// A path of straight and curved segments: beams, slurs, ties. Filled
    /// with the ink colour, or stroked at `thickness` when `fill` is false.
    Path {
        /// The segments.
        ops: Vec<PathOp>,
        /// Fill (true) or stroke (false).
        fill: bool,
        /// Stroke width when not filled.
        #[serde(default, skip_serializing_if = "is_zero")]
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

/// One segment of a [`Item::Path`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum PathOp {
    /// Start a new subpath.
    MoveTo {
        /// x.
        x: f32,
        /// y.
        y: f32,
    },
    /// Straight line to a point.
    LineTo {
        /// x.
        x: f32,
        /// y.
        y: f32,
    },
    /// Cubic Bézier curve to `(x, y)` through two control points.
    CubicTo {
        /// First control point x.
        x1: f32,
        /// First control point y.
        y1: f32,
        /// Second control point x.
        x2: f32,
        /// Second control point y.
        y2: f32,
        /// End x.
        x: f32,
        /// End y.
        y: f32,
    },
    /// Close the subpath.
    Close,
}

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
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

/// The role of a piece of text, which decides its typeface. Bold styles:
/// section names, tempo text and Rehearsal Marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum TextStyle {
    SectionName,
    ChordSymbol,
    Lyric,
    InstrumentName,
    Tempo,
    RehearsalMark,
    Expression,
    Technique,
    Plain,
    BarNumber,
}

impl TextStyle {
    /// True for the styles set in bold.
    pub fn is_bold(self) -> bool {
        matches!(
            self,
            TextStyle::SectionName | TextStyle::Tempo | TextStyle::RehearsalMark
        )
    }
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
