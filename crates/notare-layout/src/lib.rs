//! Notare layout: turns a score into a [`DisplayList`] that every renderer
//! paints, plus a [`Timeline`] that maps playback time to positions for
//! auto-scroll.
//!
//! Two modes share one engine: **Panorama** lays the whole song out as one
//! endless line, **Wrapped** breaks it into justified lines to fit a width.
//! The viewer joins every arrangement entry in performance order, so linked
//! repeats and alternate endings are written out in place.

mod bar_rests;
mod check;
#[cfg(test)]
mod cue_tests;
mod cues;
mod curves;
pub mod diagram;
mod display;
mod draw;
mod editor_map;
mod engrave;
mod info;
mod instruments;
mod line_breaks;
mod marks;
pub mod metrics;
mod out;
mod placement;
mod prepare;
mod rows;
#[cfg(test)]
mod rule_tests;
mod seats;
mod shape;
pub mod smufl;
mod system;
mod tab;
#[cfg(test)]
mod tests;
pub mod text;
mod timeline;
mod tremolo;

use notare_engine::tempo::TempoMap;
use notare_model::Score;
use serde::{Deserialize, Serialize};

use draw::Engraver;

pub use display::{Align, DISPLAY_LIST_VERSION, DisplayList, Item, PathOp, TextStyle};
pub use editor_map::{BarBox, EditorMap, EventBox, MarkBox, MarkRef, NoteBox, StaffBox};
pub use info::{NamedItem, ScoreInfo, SongStart, key_name, score_info, score_info_json};
pub use shape::STRING_GAP;
pub use timeline::{BarMark, EntryMark, LineBox, RehearsalMarkPoint, TimePoint, Timeline};

/// Panorama, Wrapped, or chosen from the viewport's orientation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayoutMode {
    /// Landscape gets Panorama, portrait gets Wrapped.
    #[default]
    Auto,
    /// One endless line of music, scrolled sideways.
    Panorama,
    /// Lines that fit the viewport width, scrolled down.
    Wrapped,
}

/// The size class of the screen, which sets the starting staff size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum DeviceClass {
    Phone,
    Tablet,
    Desktop,
}

/// The viewer's size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    /// Width in logical pixels.
    pub width: f32,
    /// Height in logical pixels.
    pub height: f32,
}

/// What to draw and how, matching the renderer inputs in the product spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// `None` for the full score, or a view id or an instrument id.
    pub target: Option<String>,
    /// `true` shows each instrument at the pitch its player reads; `false` shows Concert Pitch.
    pub instrument_pitch: bool,
    /// Half steps up (+) or down (-) for the whole piece. Keys and Chord
    /// Symbols are respelled to the key with fewer accidentals.
    pub transpose: i32,
    /// Panorama, Wrapped or automatic.
    pub layout: LayoutMode,
    /// The viewer's size. Sets the orientation, the device class and the
    /// Wrapped line width.
    pub viewport: Option<Viewport>,
    /// The size class; worked out from the viewport when omitted.
    pub device: Option<DeviceClass>,
    /// Staff size multiplier on top of the automatic size (pinch zoom).
    pub zoom: Option<f32>,
    /// Pixels per staff space, overriding the automatic size and zoom.
    pub staff_space: Option<f32>,
    /// Draw the empty bars of a part as multi-bar rests. Only when `target` is
    /// an instrument; the full score and views always show every bar.
    pub multi_bar_rests: bool,
    /// Show where the cues are, as labels over the bars they are in, and leave
    /// their notes out: for the editor.
    #[serde(skip)]
    pub cue_labels: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            target: None,
            instrument_pitch: true,
            transpose: 0,
            layout: LayoutMode::Auto,
            viewport: None,
            device: None,
            zoom: None,
            staff_space: None,
            multi_bar_rests: true,
            cue_labels: false,
        }
    }
}

/// A laid-out score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    /// Pixels per staff space the renderer should use.
    pub staff_space: f32,
    /// The mode used: never `Auto`.
    pub mode: LayoutMode,
    /// What to paint, in staff spaces.
    pub display_list: DisplayList,
    /// Where each moment of the song is, for auto-scroll and jumps.
    pub timeline: Timeline,
}

/// Starting staff size in pixels for a device class.
fn base_staff_space(device: DeviceClass) -> f32 {
    match device {
        DeviceClass::Phone => 6.0,
        DeviceClass::Tablet => 8.0,
        DeviceClass::Desktop => 9.0,
    }
}

/// The device class for a viewport: by its shorter side.
pub fn device_for(viewport: Viewport) -> DeviceClass {
    let short = viewport.width.min(viewport.height);
    if short < 600.0 {
        DeviceClass::Phone
    } else if short < 1000.0 {
        DeviceClass::Tablet
    } else {
        DeviceClass::Desktop
    }
}

/// Lays a score out for the given options.
pub fn layout(score: &Score, options: &Options) -> Layout {
    layout_with(score, options, None).0
}

/// [`layout`], also returning where every staff, bar and event is, for the
/// editor.
pub fn layout_for_editor(score: &Score, options: &Options) -> (Layout, EditorMap) {
    layout_with(score, options, None)
}

/// [`layout`], also collecting every staff's marks, bar lines and music for
/// the collision checks.
fn layout_with(
    score: &Score,
    options: &Options,
    checks: Option<&mut Vec<check::StaffCheck>>,
) -> (Layout, EditorMap) {
    let staves = prepare::target_staves(score, options);
    let device = options
        .device
        .or(options.viewport.map(device_for))
        .unwrap_or(DeviceClass::Desktop);
    let mode = match options.layout {
        LayoutMode::Auto => match options.viewport {
            Some(v) if v.height > v.width => LayoutMode::Wrapped,
            _ => LayoutMode::Panorama,
        },
        m => m,
    };
    let crowd = match staves.len() {
        0..=2 => 1.0,
        3..=4 => 0.9,
        _ => 0.8,
    };
    let staff_space = options
        .staff_space
        .unwrap_or_else(|| base_staff_space(device) * crowd * options.zoom.unwrap_or(1.0))
        .max(1.0);

    let order = notare_engine::performance_order(score);
    let tempo = TempoMap::new(&order);
    let bars = prepare::plan(score, &order, &staves, options);

    let mut engraver = Engraver {
        score,
        options,
        staves: &staves,
        bars: &bars,
        order: &order,
        tempo: &tempo,
        mode,
    };
    let width = options.viewport.map_or(110.0, |v| v.width / staff_space);
    let lines = engraver.break_lines(width);
    let (display_list, timeline, map) = engraver.draw(&lines, checks);
    (
        Layout {
            staff_space,
            mode,
            display_list,
            timeline,
        },
        map,
    )
}

/// Lays the whole arrangement out as one Panorama line.
pub fn layout_panorama(score: &Score, options: &Options) -> DisplayList {
    let options = Options {
        layout: LayoutMode::Panorama,
        ..options.clone()
    };
    layout(score, &options).display_list
}

/// [`layout`] over JSON: takes `score.json` text and [`Options`] JSON (`"{}"`
/// for the defaults) and returns the [`Layout`] as JSON. This is the API the
/// WebAssembly and Dart bindings expose.
pub fn layout_json(score_json: &str, options_json: &str) -> Result<String, String> {
    let score = notare_model::load_str(score_json)
        .map_err(|e| e.to_string())?
        .score;
    let options: Options =
        serde_json::from_str(options_json).map_err(|e| format!("invalid options: {e}"))?;
    Ok(serde_json::to_string(&layout(&score, &options)).expect("a layout always serializes"))
}

/// [`layout`] over the bytes of a `.notare` package or `score.json` text.
pub fn layout_bytes_json(bytes: &[u8], options_json: &str) -> Result<String, String> {
    let score = notare_model::load_bytes(bytes)
        .map_err(|e| e.to_string())?
        .score;
    let options: Options =
        serde_json::from_str(options_json).map_err(|e| format!("invalid options: {e}"))?;
    Ok(serde_json::to_string(&layout(&score, &options)).expect("a layout always serializes"))
}

/// [`layout_panorama`] over JSON, returning only the display list.
pub fn layout_panorama_json(score_json: &str, options_json: &str) -> Result<String, String> {
    let score = notare_model::load_str(score_json)
        .map_err(|e| e.to_string())?
        .score;
    let options: Options =
        serde_json::from_str(options_json).map_err(|e| format!("invalid options: {e}"))?;
    let list = layout_panorama(&score, &options);
    Ok(serde_json::to_string(&list).expect("a display list always serializes"))
}
