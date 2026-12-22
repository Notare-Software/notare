//! Notare layout: turns a score into a [`DisplayList`] that every renderer
//! paints, plus a [`Timeline`] that maps playback time to positions for
//! auto-scroll.
//!
//! Two modes share one engine: **Panorama** lays the whole song out as one
//! endless line, **Wrapped** breaks it into justified lines to fit a width.
//! The viewer joins every arrangement entry in performance order, so linked
//! repeats and alternate endings are written out in place.

mod check;
pub mod display;
mod engrave;
pub mod metrics;
mod out;
mod placement;
mod prepare;
pub mod smufl;
pub mod text;

use notare_engine::tempo::TempoMap;
use notare_model::{Fraction, LineKind, Score, Syllabic, TextType};
use serde::{Deserialize, Serialize};

pub use display::{Align, DISPLAY_LIST_VERSION, DisplayList, Item, PathOp, TextStyle};

use engrave::{EvGeom, GeomMap, LinePlan, Seq, TupletMark};
use out::{MarkKind, Out, Rect};
use placement::{Row, pad};
use prepare::{BarPlan, CHORD_SIZE, LYRIC_SIZE, StaffRef};
use std::collections::HashMap;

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

/// Maps playback time to positions in the display list (staff spaces).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    /// Length of the song at the written tempo.
    pub total_ms: f64,
    /// One point at every rhythmic position, in time order. Interpolate
    /// linearly between neighbours on the same line.
    pub points: Vec<TimePoint>,
    /// The lines, top to bottom (one in Panorama).
    pub lines: Vec<LineBox>,
    /// Arrangement entries in performance order: jump targets.
    pub entries: Vec<EntryMark>,
    /// Bars by global number: jump targets.
    pub bars: Vec<BarMark>,
    /// Rehearsal Marks: jump targets.
    pub rehearsal_marks: Vec<RehearsalMarkPoint>,
}

/// A moment of the song and where it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimePoint {
    /// Milliseconds from the start at the written tempo.
    pub ms: f64,
    /// x in staff spaces.
    pub x: f32,
    /// Index into [`Timeline::lines`].
    pub line: usize,
    /// Index into [`Timeline::entries`].
    pub entry: usize,
    /// Global bar number.
    pub bar: u32,
    /// Beat in the bar, from 1.
    pub beat: f64,
}

/// The vertical extent of one line, in staff spaces.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineBox {
    /// Top of everything drawn for the line.
    pub top: f32,
    /// Bottom of everything drawn for the line.
    pub bottom: f32,
    /// Left edge of the staves.
    pub left: f32,
    /// Right edge of the staves.
    pub right: f32,
}

/// An arrangement entry on the time axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryMark {
    /// The entry id.
    pub id: String,
    /// The section it plays.
    pub section_id: String,
    /// The section name.
    pub name: String,
    /// Start time.
    pub ms: f64,
    /// End time.
    pub end_ms: f64,
    /// First bar number.
    pub bar: u32,
}

/// A bar on the time axis.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarMark {
    /// Global bar number.
    pub number: u32,
    /// Start time.
    pub ms: f64,
}

/// A Rehearsal Mark on the time axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RehearsalMarkPoint {
    /// The mark, for example `"A"`.
    pub text: String,
    /// Its time; the first occurrence when its section repeats.
    pub ms: f64,
}

/// Where things are in a layout, for the editor's hit testing: staves, bars
/// and events, in staff spaces like the display list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorMap {
    /// Every staff on every line.
    pub staves: Vec<StaffBox>,
    /// Every bar on every line.
    pub bars: Vec<BarBox>,
    /// Every event drawn, except grace notes. A rest that only fills a gap
    /// has a [`notare_engine::bars::gap_rest_id`].
    pub events: Vec<EventBox>,
    /// Every text, line, clef and signature that can be selected.
    pub marks: Vec<MarkBox>,
}

/// Something drawn that is not a note, by what it is in its section.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkRef {
    /// A text, by id.
    Text(String),
    /// A line, by id.
    Line(String),
    /// The key signature at a position.
    Key(Fraction),
    /// The time signature at a position.
    Time(Fraction),
    /// The tempo mark at a position.
    Tempo(Fraction),
    /// The staff's clef at a position.
    Clef(Fraction),
    /// The Rehearsal Mark at a position.
    RehearsalMark(Fraction),
    /// The Chord Symbol at a position.
    Chord(Fraction),
}

/// Where a [`MarkRef`] is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkBox {
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// The staff it is drawn on: the top one for system marks.
    pub staff: String,
    /// What it is.
    pub what: MarkRef,
    /// Left edge.
    pub left: f32,
    /// Top edge.
    pub top: f32,
    /// Right edge.
    pub right: f32,
    /// Bottom edge.
    pub bottom: f32,
}

/// One staff on one line.
#[derive(Debug, Clone, PartialEq)]
pub struct StaffBox {
    /// Line index.
    pub line: usize,
    /// Instrument id.
    pub instrument: String,
    /// Staff id.
    pub staff: String,
    /// y of the top staff line.
    pub top: f32,
    /// The clef at the start of the line.
    pub clef: notare_model::Clef,
}

/// One bar on one line.
#[derive(Debug, Clone, PartialEq)]
pub struct BarBox {
    /// Line index.
    pub line: usize,
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// Section time of the bar's start.
    pub start: Fraction,
    /// Section time of the bar's end.
    pub end: Fraction,
    /// x of the barline before it.
    pub left: f32,
    /// x of the barline after it.
    pub right: f32,
    /// Section time to x for each rhythmic column, ending with the bar end.
    pub columns: Vec<(Fraction, f32)>,
}

impl BarBox {
    /// x of a section-time position in the bar.
    pub fn x(&self, at: Fraction) -> f32 {
        let cols = &self.columns;
        match cols.iter().position(|c| c.0 >= at) {
            None => self.right,
            Some(0) => cols[0].1,
            Some(i) if cols[i].0 == at => cols[i].1,
            Some(i) => {
                let (a0, x0) = cols[i - 1];
                let (a1, x1) = cols[i];
                let t = ((at - a0).to_f64() / (a1 - a0).to_f64()) as f32;
                x0 + (x1 - x0) * t
            }
        }
    }
}

/// One drawn event.
#[derive(Debug, Clone, PartialEq)]
pub struct EventBox {
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// Staff id.
    pub staff: String,
    /// Event id.
    pub id: String,
    /// Left edge of the notehead or rest.
    pub x: f32,
    /// Width of the notehead or rest.
    pub width: f32,
    /// Top of the highest notehead.
    pub top: f32,
    /// Bottom of the lowest notehead.
    pub bottom: f32,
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

const TOP_MARGIN: f32 = 1.0;
const LINE_GAP: f32 = 2.5;
const STAFF_GAP: f32 = 1.5;
const MIN_STAFF_DISTANCE: f32 = 8.0;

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
    let bars = prepare::plan(&order, &staves, options);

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

/// What a viewer shows around the music: the title block, the key, and the
/// views and instruments a reader can pick.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreInfo {
    /// Title, composer, bars, length and so on.
    pub meta: notare_model::Meta,
    /// The concert key of the first arrangement entry after `transpose`, as a
    /// major key's tonic such as `"Bb"`.
    pub key: String,
    /// The views, in score order.
    pub views: Vec<NamedItem>,
    /// The instruments, in score order.
    pub instruments: Vec<NamedItem>,
}

/// An id and its display name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedItem {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
}

/// The tonic of the major key with `fifths` sharps (+) or flats (-).
pub fn key_name(fifths: i8) -> &'static str {
    const NAMES: [&str; 15] = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    NAMES[(fifths.clamp(-7, 7) + 7) as usize]
}

/// The [`ScoreInfo`] of a score moved by `transpose` half steps.
pub fn score_info(score: &Score, transpose: i32) -> ScoreInfo {
    let order = notare_engine::performance_order(score);
    let fifths = order.first().map_or(0, |e| e.section.key.fifths);
    let fifths = if transpose == 0 {
        fifths
    } else {
        let interval = notare_engine::transpose::respell_for_key(
            fifths,
            notare_engine::transpose::interval_from_semitones(transpose),
        );
        notare_engine::transpose::transposed_key(fifths, interval)
    };
    ScoreInfo {
        meta: notare_engine::meta(score),
        key: key_name(fifths).to_owned(),
        views: score
            .views
            .iter()
            .map(|v| NamedItem {
                id: v.id.clone(),
                name: v.name.clone(),
            })
            .collect(),
        instruments: score
            .instruments
            .iter()
            .map(|i| NamedItem {
                id: i.id.clone(),
                name: i.name.clone(),
            })
            .collect(),
    }
}

/// [`score_info`] over the bytes of a `.notare` package or `score.json` text.
pub fn score_info_json(bytes: &[u8], transpose: i32) -> Result<String, String> {
    let score = notare_model::load_bytes(bytes)
        .map_err(|e| e.to_string())?
        .score;
    Ok(serde_json::to_string(&score_info(&score, transpose)).expect("info always serializes"))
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

struct Engraver<'a, 'b> {
    score: &'a Score,
    options: &'b Options,
    staves: &'b [StaffRef<'a>],
    bars: &'b [BarPlan<'a>],
    order: &'b [notare_engine::PerformedEntry<'a>],
    tempo: &'b TempoMap,
    mode: LayoutMode,
}

/// Width of a bar when it is not the first on its line.
fn bar_width(bar: &BarPlan<'_>) -> f32 {
    bar.lead + bar.content
}

impl Engraver<'_, '_> {
    fn names_width(&self, short: bool) -> f32 {
        self.staves
            .iter()
            .filter(|s| s.first_of_inst)
            .map(|s| {
                let name = if short {
                    s.inst.short_name.as_deref().unwrap_or("")
                } else {
                    &s.inst.name
                };
                text::text_width(name, NAME_SIZE, false)
            })
            .fold(0.0, f32::max)
    }

    fn has_brackets(&self) -> bool {
        !self.score.brackets.is_empty() || self.staves.iter().any(|s| s.inst_staves > 1)
    }

    fn left_margin(&self, first: bool) -> f32 {
        let names = self.names_width(!first || self.mode == LayoutMode::Wrapped && !first);
        let bracket = if self.has_brackets() { 1.6 } else { 0.6 };
        if names > 0.0 {
            names + 1.0 + bracket
        } else {
            bracket
        }
    }

    fn header_width(&self, bar: &BarPlan<'_>, with_time: bool) -> f32 {
        let key = bar
            .staff_keys
            .iter()
            .map(|k| prepare::key_width(*k))
            .fold(0.0, f32::max);
        let mut w = 0.6 + 2.7 + 0.6;
        if key > 0.0 {
            w += key + 0.4;
        }
        if with_time {
            w += prepare::time_width(bar.time) + 0.6;
        }
        w + 0.4
    }

    fn break_lines(&mut self, width: f32) -> Vec<LinePlan> {
        let n = self.bars.len();
        let all_staves: Vec<usize> = (0..self.staves.len()).collect();
        if n == 0 {
            return Vec::new();
        }
        if self.mode != LayoutMode::Wrapped {
            return vec![self.place(0, n, f32::INFINITY, all_staves, true)];
        }
        let mut lines = Vec::new();
        let mut from = 0;
        while from < n {
            let first = lines.is_empty();
            let left = self.left_margin(first);
            let header_time = first || self.bars[from].show_time;
            let avail = width - left - self.header_width(&self.bars[from], header_time) - 1.0;
            let mut to = from;
            let mut used = 0.0;
            loop {
                let w = if to == from {
                    self.bars[to].content
                } else {
                    bar_width(&self.bars[to])
                };
                // Keep a merged pick-up with the bar it completes.
                let mut group_end = to + 1;
                let mut group_w = w;
                while group_end < n && self.bars[group_end - 1].join_next {
                    group_w += bar_width(&self.bars[group_end]);
                    group_end += 1;
                }
                if to > from && used + group_w > avail {
                    break;
                }
                used += group_w;
                to = group_end;
                if to >= n {
                    break;
                }
            }
            let last = to >= n;
            let target = if last && used < avail * 0.75 {
                f32::INFINITY
            } else {
                avail
            };
            let staves = self.shown_staves(from, to);
            let mut line = self.place(from, to, target, staves, first);
            line.header_time = header_time;
            lines.push(line);
            from = to;
        }
        lines
    }

    /// Staves to show on a Wrapped line: empty ones are hidden.
    fn shown_staves(&self, from: usize, to: usize) -> Vec<usize> {
        let shown: Vec<usize> = (0..self.staves.len())
            .filter(|&s| !(from..to).all(|b| self.bars[b].staff_empty(s)))
            .collect();
        if shown.is_empty() {
            (0..self.staves.len()).collect()
        } else {
            shown
        }
    }

    /// Places bars `from..to` on a line, stretched to fill `target` music
    /// width (not stretched when infinite).
    fn place(
        &self,
        from: usize,
        to: usize,
        target: f32,
        staves: Vec<usize>,
        first: bool,
    ) -> LinePlan {
        let left = self.left_margin(first);
        let header_time = first || self.bars[from].show_time;
        let header = self.header_width(&self.bars[from], header_time);
        let leads: f32 = (from + 1..to).map(|b| self.bars[b].lead).sum();
        let content: f32 = (from..to).map(|b| self.bars[b].content).sum();
        let k = if target.is_finite() && content > 0.0 {
            ((target - leads) / content).clamp(0.6, 3.0)
        } else {
            1.0
        };
        let mut bar_x = Vec::with_capacity(to - from);
        let mut x = left + header;
        for b in from..to {
            bar_x.push(x);
            let lead = if b == from { 0.0 } else { self.bars[b].lead };
            x += lead + self.bars[b].content * k;
        }
        LinePlan {
            from,
            to,
            left,
            header,
            header_time,
            bar_x,
            stretch: vec![k; to - from],
            right: x,
            staves,
        }
    }

    fn draw(
        &mut self,
        lines: &[LinePlan],
        mut checks: Option<&mut Vec<check::StaffCheck>>,
    ) -> (DisplayList, Timeline, EditorMap) {
        let ns = self.staves.len();
        // Pass 1: the music of every staff on every line.
        let mut outs: Vec<Vec<Out>> = Vec::with_capacity(lines.len());
        let mut geoms: Vec<GeomMap> = vec![GeomMap::new(); ns];
        let mut seqs: Vec<[Vec<Seq>; 4]> = (0..ns).map(|_| Default::default()).collect();
        let mut tuplets: Vec<Vec<TupletMark>> = vec![Vec::new(); ns];
        for (li, line) in lines.iter().enumerate() {
            let mut row = Vec::new();
            for s in 0..ns {
                let mut out = Out::default();
                engrave::engrave_staff(
                    &mut out,
                    self.bars,
                    line,
                    li,
                    s,
                    &self.staves[s],
                    &mut geoms[s],
                    &mut seqs[s],
                    &mut tuplets[s],
                    self.options,
                );
                row.push(out);
            }
            outs.push(row);
        }
        // Pass 2: ties, slurs, tuplets outside the slurs, and everything
        // above and below the staves.
        for s in 0..ns {
            self.ties(&mut outs, lines, s, &seqs[s]);
            let slurs = self.slurs(&mut outs, lines, s, &geoms[s]);
            for mark in &mut tuplets[s] {
                // Move the bracket out past any slur on its side beneath it.
                for slur in slurs
                    .iter()
                    .filter(|c| c.line == mark.line && c.above == mark.up)
                {
                    for &(x, y) in &slur.points {
                        if x < mark.x0 - 0.3 || x > mark.x1 + 0.3 {
                            continue;
                        }
                        mark.y = if mark.up {
                            mark.y.min(y - 1.0)
                        } else {
                            mark.y.max(y + 1.6)
                        };
                    }
                }
                mark.draw(&mut outs[mark.line][s]);
            }
        }
        let mut music: Vec<Vec<usize>> = vec![vec![0; ns]; lines.len()];
        for (li, line) in lines.iter().enumerate() {
            for s in 0..ns {
                if !line.staves.contains(&s) {
                    continue;
                }
                let out = &mut outs[li][s];
                music[li][s] = out.ink.len();
                self.rows(out, lines, li, s, &geoms[s], &seqs[s][0]);
            }
            if let Some(&top) = line.staves.first() {
                self.system_rows(&mut outs[li][top], line, li, lines.len());
            }
        }

        // Stack staves and lines.
        let mut items = Vec::new();
        let mut list_out = Out::default();
        let mut marks = Vec::new();
        let mut y = TOP_MARGIN;
        let mut boxes = Vec::new();
        let mut staff_tops: Vec<Vec<(usize, f32)>> = Vec::new();
        for (li, line) in lines.iter().enumerate() {
            let mut tops = Vec::new();
            let mut line_top = f32::INFINITY;
            let mut line_bottom: f32 = y;
            let mut prev: Option<(f32, f32)> = None; // (staff top, bottom bound)
            for &s in &line.staves {
                let out = &outs[li][s];
                let t = out.top.unwrap_or(0.0).min(0.0);
                let b = out.bottom.unwrap_or(4.0).max(4.0);
                let top = match prev {
                    None => y - t,
                    Some((ptop, pbottom)) => {
                        (pbottom + STAFF_GAP - t).max(ptop + MIN_STAFF_DISTANCE)
                    }
                };
                line_top = line_top.min(top + t);
                line_bottom = line_bottom.max(top + b);
                prev = Some((top, top + b));
                tops.push((s, top));
            }
            for &(s, top) in &tops {
                if let Some(checks) = checks.as_deref_mut() {
                    checks.push(check::StaffCheck::new(&outs[li][s], music[li][s], top));
                }
                let mut out = std::mem::take(&mut outs[li][s]);
                for (entry, what, r) in std::mem::take(&mut out.refs) {
                    marks.push(MarkBox {
                        entry,
                        staff: self.staves[s].staff.id.clone(),
                        what,
                        left: r.x0,
                        top: top + r.y0,
                        right: r.x1,
                        bottom: top + r.y1,
                    });
                }
                out.append_to(&mut list_out, 0.0, top);
            }
            self.connect(&mut list_out, line, &tops);
            boxes.push(LineBox {
                top: line_top,
                bottom: line_bottom,
                left: line.left,
                right: line.right,
            });
            staff_tops.push(tops);
            y = line_bottom + LINE_GAP;
        }
        items.append(&mut list_out.items);
        let width = lines.iter().map(|l| l.right).fold(0.0, f32::max) + 0.5;
        let height = y - LINE_GAP + TOP_MARGIN;
        let timeline = self.timeline(lines, boxes);
        let map = EditorMap {
            marks,
            ..self.editor_map(lines, &staff_tops, &geoms)
        };
        (
            DisplayList {
                version: DISPLAY_LIST_VERSION,
                width,
                height,
                items,
            },
            timeline,
            map,
        )
    }

    /// Staves, bars and events for the editor's hit testing.
    fn editor_map(
        &self,
        lines: &[LinePlan],
        staff_tops: &[Vec<(usize, f32)>],
        geoms: &[GeomMap],
    ) -> EditorMap {
        let mut map = EditorMap::default();
        for (li, line) in lines.iter().enumerate() {
            for &(s, top) in &staff_tops[li] {
                let st = &self.staves[s];
                let first = &self.bars[line.from];
                map.staves.push(StaffBox {
                    line: li,
                    instrument: st.inst.id.clone(),
                    staff: st.staff.id.clone(),
                    top,
                    clef: st.clef_at(first.section, first.start()),
                });
                for ((entry, id), g) in &geoms[s] {
                    if g.line != li {
                        continue;
                    }
                    map.events.push(EventBox {
                        entry: *entry,
                        staff: st.staff.id.clone(),
                        id: id.clone(),
                        x: g.x,
                        width: g.head_w,
                        top: top + g.top,
                        bottom: top + g.bottom,
                    });
                }
            }
            for b in line.from..line.to {
                let bar = &self.bars[b];
                let n = bar.cols.len();
                let columns = bar
                    .cols
                    .iter()
                    .enumerate()
                    .map(|(i, &(at, _))| {
                        let x = if i + 1 == n {
                            line.end_x(self.bars, b)
                        } else {
                            line.x(self.bars, b, at)
                        };
                        (at, x)
                    })
                    .collect();
                map.bars.push(BarBox {
                    line: li,
                    entry: bar.entry_index,
                    start: bar.start(),
                    end: bar.end(),
                    left: line.bar_x[b - line.from],
                    right: line.end_x(self.bars, b),
                    columns,
                });
            }
        }
        map.events.sort_by(|a, b| {
            (a.entry, &a.staff, a.x)
                .partial_cmp(&(b.entry, &b.staff, b.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        map
    }

    /// Brackets, braces, names, the opening line and barlines joined across grouped staves.
    fn connect(&self, out: &mut Out, line: &LinePlan, tops: &[(usize, f32)]) {
        if tops.is_empty() {
            return;
        }
        let first_top = tops[0].1;
        let last_top = tops[tops.len() - 1].1;
        if tops.len() > 1 {
            out.line(line.left, first_top, line.left, last_top + 4.0, 0.16);
        }
        // Groups joined by barlines: multi-staff instruments and brackets.
        let mut groups: Vec<(usize, usize, bool)> = Vec::new(); // (first, last index in tops, brace)
        let pos_of = |s: usize| tops.iter().position(|t| t.0 == s);
        let mut i = 0;
        while i < tops.len() {
            let st = &self.staves[tops[i].0];
            let mut j = i;
            while j + 1 < tops.len() && std::ptr::eq(self.staves[tops[j + 1].0].inst, st.inst) {
                j += 1;
            }
            if j > i {
                groups.push((i, j, true));
            }
            i = j + 1;
        }
        for bracket in &self.score.brackets {
            let idx: Vec<usize> = tops
                .iter()
                .enumerate()
                .filter(|(_, t)| bracket.instruments.contains(&self.staves[t.0].inst.id))
                .map(|(i, _)| i)
                .collect();
            if let (Some(&a), Some(&b)) = (idx.first(), idx.last()) {
                groups.push((
                    a,
                    b,
                    bracket.bracket_type == notare_model::BracketType::Brace,
                ));
            }
        }
        let _ = pos_of;
        for &(a, b, brace) in &groups {
            let (ya, yb) = (tops[a].1, tops[b].1 + 4.0);
            if brace {
                let scale = (yb - ya) / 4.0;
                out.glyph_scaled(
                    metrics::BRACE,
                    line.left - 0.4 - metrics::BRACE.advance * scale,
                    yb,
                    scale,
                );
            } else {
                let x = line.left - 0.9;
                out.line(x, ya - 0.2, x, yb + 0.2, 0.5);
                out.glyph(metrics::BRACKET_TOP, x - 0.25, ya - 0.2);
                out.glyph(metrics::BRACKET_BOTTOM, x - 0.25, yb + 0.2);
            }
            // Barlines through the gaps.
            for k in a..b {
                let (y1, y2) = (tops[k].1 + 4.0, tops[k + 1].1);
                for bi in line.from..line.to {
                    let bar = &self.bars[bi];
                    if bar.join_next {
                        continue;
                    }
                    let x = line.end_x(self.bars, bi);
                    match bar.end_barline {
                        notare_model::BarlineType::Final => {
                            out.line(x - 0.95, y1, x - 0.95, y2, 0.16);
                            out.line(x - 0.25, y1, x - 0.25, y2, 0.5);
                        }
                        notare_model::BarlineType::Double => {
                            out.line(x - 0.55, y1, x - 0.55, y2, 0.16);
                            out.line(x, y1, x, y2, 0.16);
                        }
                        notare_model::BarlineType::Dashed => out.dashed(x, y1, x, y2, 0.5, 0.25),
                        notare_model::BarlineType::Single => out.line(x, y1, x, y2, 0.16),
                    }
                }
            }
        }
        // Instrument names.
        let first_line = line.from == 0;
        for &(s, top) in tops {
            let st = &self.staves[s];
            if !st.first_of_inst {
                continue;
            }
            let name = if first_line {
                Some(st.inst.name.as_str())
            } else {
                st.inst.short_name.as_deref()
            };
            let Some(name) = name else { continue };
            let span = if st.inst_staves > 1 {
                tops.iter()
                    .filter(|t| std::ptr::eq(self.staves[t.0].inst, st.inst))
                    .map(|t| t.1)
                    .fold(top, f32::max)
                    + 4.0
                    - top
            } else {
                4.0
            };
            let x = line.left - if self.has_brackets() { 1.6 } else { 0.6 } - 0.4;
            out.text(
                name,
                x,
                top + span / 2.0 + NAME_SIZE * 0.35,
                NAME_SIZE,
                Align::End,
                TextStyle::InstrumentName,
            );
        }
    }

    fn bar_of(&self, entry: usize, at: Fraction) -> Option<usize> {
        let mut found = None;
        for (i, bar) in self.bars.iter().enumerate() {
            if bar.entry_index == entry && bar.start() <= at && (at < bar.end() || found.is_none())
            {
                found = Some(i);
                if at < bar.end() {
                    break;
                }
            }
        }
        found
    }

    fn ties(&self, outs: &mut [Vec<Out>], lines: &[LinePlan], s: usize, seqs: &[Vec<Seq>; 4]) {
        for voice in seqs {
            for (i, a) in voice.iter().enumerate() {
                if a.tied.is_empty() {
                    continue;
                }
                let next = voice.get(i + 1);
                for pitch in &a.tied {
                    let Some(&(_, y)) = a.pitches.iter().find(|p| p.0 == *pitch) else {
                        continue;
                    };
                    let below = a.geom.stem_up && a.geom.stem_end.is_some()
                        || a.geom.stem_end.is_none() && y > 2.0;
                    let dy = if below { 0.6 } else { -0.6 };
                    let h = if below { 0.9 } else { -0.9 };
                    let x1 = a.geom.x + a.geom.head_w + 0.15;
                    match next.filter(|b| b.pitches.iter().any(|p| p.0 == *pitch)) {
                        Some(b) if b.geom.line == a.geom.line => {
                            let x2 = b.geom.x - 0.15;
                            outs[a.geom.line][s].arc(x1, y + dy, x2.max(x1 + 0.8), y + dy, h, 0.18);
                        }
                        Some(b) => {
                            let la = &lines[a.geom.line];
                            outs[a.geom.line][s].arc(x1, y + dy, la.right - 0.3, y + dy, h, 0.18);
                            let lb = &lines[b.geom.line];
                            let start = lb.left + lb.header - 0.6;
                            outs[b.geom.line][s].arc(
                                start,
                                y + dy,
                                b.geom.x - 0.15,
                                y + dy,
                                h,
                                0.18,
                            );
                        }
                        None => {
                            outs[a.geom.line][s].arc(x1, y + dy, x1 + 1.8, y + dy, h, 0.18);
                        }
                    }
                }
            }
        }
    }

    fn slurs(
        &self,
        outs: &mut [Vec<Out>],
        lines: &[LinePlan],
        s: usize,
        geoms: &GeomMap,
    ) -> Vec<SlurCurve> {
        let mut curves = Vec::new();
        // The highest and lowest ink over each notehead, staff lines aside.
        let extents: HashMap<(usize, u32), (f32, f32)> = geoms
            .values()
            .map(|g| {
                let ink = &outs[g.line][s];
                let (x0, x1) = (g.x + 0.05, g.x + g.head_w - 0.05);
                let top = notes_top(ink, x0, x1).unwrap_or(g.top).min(g.top);
                let bottom = notes_bottom(ink, x0, x1).unwrap_or(g.bottom).max(g.bottom);
                ((g.line, g.x.to_bits()), (top, bottom))
            })
            .collect();
        for (entry, performed) in self.order.iter().enumerate() {
            for line in &performed.section.lines {
                if line.kind() != Some(LineKind::Slur) {
                    continue;
                }
                let (Some(a), Some(b)) = (
                    geoms.get(&(entry, line.from.clone())),
                    geoms.get(&(entry, line.to.clone())),
                ) else {
                    continue;
                };
                // Below when every stemmed note at the ends has its stem up,
                // otherwise above: mixed stems take the slur above.
                let stemmed: Vec<&EvGeom> = [a, b]
                    .into_iter()
                    .filter(|g| g.stem_end.is_some())
                    .collect();
                let above = match line.placement {
                    Some(notare_model::Placement::Above) => true,
                    Some(notare_model::Placement::Below) => false,
                    None => stemmed.is_empty() || !stemmed.iter().all(|g| g.stem_up),
                };
                // Where the slur may come closest to a note: past the
                // notehead, or past the stem tip on the stem side.
                let clear_y = |g: &EvGeom| {
                    // Articulations, dots and ledger lines on the notehead side.
                    let (top, bottom) = extents
                        .get(&(g.line, g.x.to_bits()))
                        .copied()
                        .unwrap_or((g.top, g.bottom));
                    match (above, g.stem_up, g.stem_end) {
                        (true, true, Some(end)) => end.min(g.top - 0.8) - 0.5,
                        (true, _, _) => (g.top - 0.8).min(top - 0.4),
                        (false, false, Some(end)) => end.max(g.bottom + 0.8) + 0.5,
                        (false, _, _) => (g.bottom + 0.8).max(bottom + 0.4),
                    }
                };
                // Ends at the stem tip on the stem side (by the stem), else
                // over the middle of the notehead.
                let end_x = |g: &EvGeom| match (above, g.stem_up, g.stem_end.is_some()) {
                    (true, true, true) => g.x + g.head_w - 0.1,
                    (false, false, true) => g.x + 0.1,
                    _ => g.x + g.head_w / 2.0,
                };
                let sign = if above { -1.0 } else { 1.0 };
                // How far `y` is outside (+) or inside (-) of `limit`.
                let outside = |y: f32, limit: f32| (y - limit) * sign;
                let segment =
                    |out: &mut Out, x1: f32, y1: f32, x2: f32, y2: f32, inner: &[EvGeom]| {
                        let w = (x2 - x1).max(1.0);
                        let (mut y1, mut y2) = (y1, y2);
                        // The ends stay at their notes, however steep the
                        // slur. The curve bends further, up to its limit, to
                        // clear the notes in between; only past that do the
                        // ends move out.
                        let max_h = (0.8 + w * 0.15).min(4.0);
                        let mut h = (0.5 + w * 0.06).min(2.0);
                        let deficit = |y1: f32, y2: f32, h: f32| {
                            let points = out::arc_points(x1, y1, x2, y2, sign * h);
                            inner
                                .iter()
                                .filter_map(|g| {
                                    let cx = g.x + g.head_w / 2.0;
                                    // The curve's outermost y over the note.
                                    let cy = points
                                        .windows(2)
                                        .filter(|p| {
                                            p[0].0.min(p[1].0) <= cx && cx <= p[0].0.max(p[1].0)
                                        })
                                        .map(|p| {
                                            let ((ax, ay), (bx, by)) = (p[0], p[1]);
                                            let t = if (bx - ax).abs() < 1e-4 {
                                                0.5
                                            } else {
                                                (cx - ax) / (bx - ax)
                                            };
                                            ay + (by - ay) * t
                                        })
                                        .reduce(|a, b| if outside(a, b) > 0.0 { a } else { b })?;
                                    Some(outside(clear_y(g), cy))
                                })
                                .fold(0.0_f32, f32::max)
                        };
                        while deficit(y1, y2, h) > 0.0 && h < max_h {
                            h = (h + 0.25).min(max_h);
                        }
                        let shift = deficit(y1, y2, h);
                        y1 += sign * shift;
                        y2 += sign * shift;
                        out.arc(x1, y1, x2, y2, sign * h, 0.2)
                    };
                let inner_notes = |line: usize, x1: f32, x2: f32| -> Vec<EvGeom> {
                    geoms
                        .values()
                        .filter(|g| {
                            g.line == line
                                && !g.is_rest
                                && g.x > x1 + 0.2
                                && g.x + g.head_w < x2 - 0.2
                        })
                        .copied()
                        .collect()
                };
                let (xa, ya) = (end_x(a), clear_y(a));
                let (xb, yb) = (end_x(b), clear_y(b));
                if a.line == b.line {
                    let inner = inner_notes(a.line, xa, xb);
                    let points = segment(&mut outs[a.line][s], xa, ya, xb, yb, &inner);
                    curves.push(SlurCurve {
                        line: a.line,
                        above,
                        points,
                    });
                } else {
                    let la = &lines[a.line];
                    let inner = inner_notes(a.line, xa, la.right);
                    let points = segment(&mut outs[a.line][s], xa, ya, la.right - 0.5, ya, &inner);
                    curves.push(SlurCurve {
                        line: a.line,
                        above,
                        points,
                    });
                    let lb = &lines[b.line];
                    let x1 = lb.left + lb.header - 0.5;
                    let inner = inner_notes(b.line, x1, xb);
                    let points = segment(&mut outs[b.line][s], x1, yb, xb, yb, &inner);
                    curves.push(SlurCurve {
                        line: b.line,
                        above,
                        points,
                    });
                }
            }
        }
        curves
    }

    /// Ottavas, Technique and plain text and Chord Symbols above the staff;
    /// Everything above and below one staff on one line except the system
    /// rows: placed nearest the staff first, in the order of the vertical
    /// tables in `docs/layout-rules.md`.
    fn rows(
        &self,
        out: &mut Out,
        lines: &[LinePlan],
        li: usize,
        s: usize,
        geoms: &GeomMap,
        voice0: &[Seq],
    ) {
        let line = &lines[li];
        let staff = &self.staves[s];
        let in_line = |g: &EvGeom| g.line == li;
        let entries: Vec<usize> = {
            let mut e: Vec<usize> = (line.from..line.to)
                .map(|b| self.bars[b].entry_index)
                .collect();
            e.dedup();
            e
        };

        // Text on this staff: Technique and plain text above, Expression
        // text (dynamics) below, unless placed otherwise.
        struct Placed {
            x: f32,
            head_w: f32,
            text: String,
            key: Option<(usize, String)>,
            entry: usize,
            id: String,
        }
        let mut above_items: Vec<(Placed, TextStyle)> = Vec::new();
        let mut above_expr: Vec<Placed> = Vec::new();
        let mut below_expr: Vec<Placed> = Vec::new();
        for &entry in &entries {
            let section = self.order[entry].section;
            for t in &section.texts {
                if t.system {
                    continue;
                }
                let (x, head_w, key) = if let Some(ev) = &t.event {
                    match geoms.get(&(entry, ev.clone())) {
                        Some(g) if in_line(g) => (g.x, g.head_w, Some((entry, ev.clone()))),
                        _ => continue,
                    }
                } else if t.staff.as_deref() == Some(staff.staff.id.as_str()) {
                    let Some(at) = t.at else { continue };
                    let Some(b) = self.bar_of(entry, at) else {
                        continue;
                    };
                    if b < line.from || b >= line.to {
                        continue;
                    }
                    (
                        line.x(self.bars, b, at),
                        metrics::NOTEHEAD_BLACK.advance,
                        None,
                    )
                } else {
                    continue;
                };
                let x = x + t.offset.map_or(0.0, |o| o.x as f32);
                let expression = t.text_type == TextType::Expression;
                let below = match t.placement {
                    Some(notare_model::Placement::Below) => true,
                    Some(notare_model::Placement::Above) => false,
                    None => expression,
                };
                let item = Placed {
                    x,
                    head_w,
                    text: t.text.clone(),
                    key: key.filter(|_| expression),
                    entry,
                    id: t.id.clone(),
                };
                if expression {
                    if below {
                        below_expr.push(item);
                    } else {
                        above_expr.push(item);
                    }
                } else {
                    let style = if t.text_type == TextType::Technique {
                        TextStyle::Technique
                    } else {
                        TextStyle::Plain
                    };
                    if below {
                        below_expr.push(item);
                    } else {
                        above_items.push((item, style));
                    }
                }
            }
        }

        // ---- Above the staff ----

        // 3. Technique and plain text, each on its own.
        for (item, style) in above_items {
            let mut row = Row::default();
            row.add(MarkKind::Technique, |o| {
                o.selectable(item.entry, MarkRef::Text(item.id), |o| {
                    o.text(&item.text, item.x, 0.0, 1.4, Align::Start, style)
                })
            });
            row.above(out, pad::NOTE);
        }

        // 4. Ottava lines (8va and 15ma above, 8vb and 15mb below).
        let mut ottava_above = Row::default();
        let mut ottava_below = Row::default();
        for &entry in &entries {
            let section = self.order[entry].section;
            for l in &section.lines {
                let glyph = match l.kind() {
                    Some(LineKind::Ottava8va) => metrics::OTTAVA_ALTA,
                    Some(LineKind::Ottava8vb) => metrics::OTTAVA_BASSA_BA,
                    Some(LineKind::Ottava15ma) => metrics::QUINDICESIMA_ALTA,
                    Some(LineKind::Ottava15mb) => metrics::QUINDICESIMA_BASSA,
                    _ => continue,
                };
                let Some((a, b, x1, x2)) = self.span(geoms, entry, l, line, li) else {
                    continue;
                };
                let below = matches!(l.kind(), Some(LineKind::Ottava8vb | LineKind::Ottava15mb));
                let (starts, ends) = (a.line == li, b.line == li);
                let row = if below {
                    &mut ottava_below
                } else {
                    &mut ottava_above
                };
                row.add(MarkKind::Ottava, |o| {
                    o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                        if starts {
                            o.glyph(glyph, x1, 0.0);
                        }
                        let start = x1 + if starts { glyph.advance + 0.3 } else { 0.0 };
                        o.dashed(start, -0.6, x2, -0.6, 0.5, 0.4);
                        if ends {
                            let hook = if below { -1.0 } else { 1.0 };
                            o.line(x2, -0.6, x2, -0.6 + hook, 0.16);
                        }
                    });
                });
            }
        }
        ottava_above.above(out, pad::SPAN);

        // 5. Trills, rit. and accel.; glissandos are drawn between the notes.
        let mut spans = Row::default();
        for &entry in &entries {
            let section = self.order[entry].section;
            for l in &section.lines {
                let Some(
                    kind
                    @ (LineKind::Trill | LineKind::Rit | LineKind::Accel | LineKind::Glissando),
                ) = l.kind()
                else {
                    continue;
                };
                let Some((a, b, x1, x2)) = self.span(geoms, entry, l, line, li) else {
                    continue;
                };
                let starts = a.line == li;
                let ends = b.line == li;
                match kind {
                    LineKind::Trill => {
                        spans.add(MarkKind::Trill, |o| {
                            o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                                let mut x = x1;
                                if starts {
                                    o.glyph(metrics::ORNAMENT_TRILL, x, 0.0);
                                    x += metrics::ORNAMENT_TRILL.advance + 0.2;
                                }
                                let w = metrics::WIGGLE_TRILL.advance;
                                let end = if ends { x2 + 1.0 } else { x2 };
                                while x + w <= end {
                                    o.glyph(metrics::WIGGLE_TRILL, x, -0.3);
                                    x += w;
                                }
                            });
                        });
                    }
                    LineKind::Rit | LineKind::Accel => {
                        spans.add(MarkKind::TempoLine, |o| {
                            o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                                let mut x = x1;
                                if starts {
                                    let label = if kind == LineKind::Rit {
                                        "rit."
                                    } else {
                                        "accel."
                                    };
                                    o.text(label, x, 0.0, 1.4, Align::Start, TextStyle::Technique);
                                    x += text::text_width(label, 1.4, false) + 0.4;
                                }
                                if x2 > x + 0.5 {
                                    o.dashed(x, -0.4, x2, -0.4, 0.5, 0.4);
                                }
                            });
                        });
                    }
                    _ => {
                        let ya = (a.top + a.bottom) / 2.0;
                        let yb = (b.top + b.bottom) / 2.0;
                        let (sx, sy) = if starts {
                            (a.x + a.head_w + 0.3, ya)
                        } else {
                            (line.left + line.header, yb)
                        };
                        let (ex, ey) = if ends { (b.x - 0.3, yb) } else { (x2, ya) };
                        if ex > sx {
                            out.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                                o.line(sx, sy, ex, ey, 0.16);
                            });
                        }
                    }
                }
            }
        }
        spans.above(out, pad::SPAN);

        // Dynamics placed above by the user (R5) come next.
        let mut dyn_above = Row::default();
        for item in &above_expr {
            dyn_above.add(expression_kind(&item.text), |o| {
                o.selectable(item.entry, MarkRef::Text(item.id.clone()), |o| {
                    draw_expression(o, &item.text, out_x(item), 0.0)
                })
            });
        }
        dyn_above.above(out, pad::DYNAMICS);

        // 6. Chord Symbols.
        if staff.inst.show_chord_symbols {
            let mut chords = Row::default();
            for b in line.from..line.to {
                let bar = &self.bars[b];
                for chord in &bar.section.chord_symbols {
                    if chord.at >= bar.start() && chord.at < bar.end() {
                        let label =
                            prepare::chord_label(chord, self.options, bar.section, staff.inst);
                        // Centered on the beat's notehead (rule H6).
                        let x = line.x(self.bars, b, chord.at)
                            + metrics::NOTEHEAD_BLACK.advance / 2.0
                            + chord.offset.map_or(0.0, |o| o.x as f32);
                        chords.add(MarkKind::ChordSymbol, |o| {
                            o.selectable(bar.entry_index, MarkRef::Chord(chord.at), |o| {
                                o.text(
                                    &label,
                                    x,
                                    0.0,
                                    CHORD_SIZE,
                                    Align::Center,
                                    TextStyle::ChordSymbol,
                                )
                            });
                        });
                    }
                }
            }
            chords.above(out, pad::CHORDS);
        }

        // ---- Below the staff ----

        // 3. Ottava lines below.
        ottava_below.below(out, pad::SPAN);

        // 4. Lyrics, nearest the notes.
        let mut lyric_row = Row::default();
        for &entry in &entries {
            let performed = &self.order[entry];
            let lyrics = performed
                .entry
                .lyrics
                .as_ref()
                .unwrap_or(&performed.section.lyrics);
            let mut placed: Vec<(&notare_model::Lyric, EvGeom, usize)> = lyrics
                .iter()
                .filter_map(|l| {
                    let g = geoms.get(&(entry, l.event.clone()))?;
                    let idx = voice0.iter().position(|q| {
                        q.entry == entry && q.id.as_deref() == Some(l.event.as_str())
                    })?;
                    Some((l, *g, idx))
                })
                .collect();
            placed.sort_by_key(|p| p.2);
            for (k, (lyric, g, idx)) in placed.iter().enumerate() {
                let next = placed.get(k + 1);
                let cx = g.x + g.head_w / 2.0;
                let w = text::text_width(&lyric.text, LYRIC_SIZE, false);
                if g.line == li {
                    lyric_row.add(MarkKind::Lyric, |o| {
                        o.text(
                            &lyric.text,
                            cx,
                            0.0,
                            LYRIC_SIZE,
                            Align::Center,
                            TextStyle::Lyric,
                        )
                    });
                }
                let hyphen = matches!(lyric.syllabic, Some(Syllabic::Begin | Syllabic::Middle));
                let end_x = cx + w / 2.0;
                if hyphen {
                    if let Some((nl, ng, _)) = next {
                        let nw = text::text_width(&nl.text, LYRIC_SIZE, false);
                        let start = ng.x + ng.head_w / 2.0 - nw / 2.0;
                        if g.line == li && ng.line == li {
                            let mid = (end_x + start) / 2.0;
                            lyric_row
                                .add_part(|o| o.line(mid - 0.35, -0.5, mid + 0.35, -0.5, 0.14));
                        } else if g.line == li {
                            lyric_row
                                .add_part(|o| o.line(end_x + 0.4, -0.5, end_x + 1.1, -0.5, 0.14));
                        }
                    }
                } else if lyric.extend && g.line == li {
                    // Through the following notes up to the next syllable.
                    let stop = next.map_or(voice0.len(), |n| n.2);
                    let last = voice0[*idx..stop]
                        .iter()
                        .take_while(|q| q.entry == entry)
                        .filter(|q| !q.geom.is_rest && q.geom.line == li)
                        .last();
                    if let Some(last) = last {
                        let x2 = last.geom.x + last.geom.head_w;
                        if x2 > end_x + 0.5 {
                            lyric_row.add_part(|o| o.line(end_x + 0.2, 0.1, x2, 0.1, 0.16));
                        }
                    }
                }
            }
        }
        lyric_row.below(out, pad::LYRICS);

        // 5. Dynamics, hairpins and expression text, below the lyrics.
        let mut dyn_row = Row::default();
        let mut dyn_at: HashMap<(usize, String), Rect> = HashMap::new();
        for item in &below_expr {
            let rect = dyn_row.add(expression_kind(&item.text), |o| {
                o.selectable(item.entry, MarkRef::Text(item.id.clone()), |o| {
                    draw_expression(o, &item.text, out_x(item), 0.0)
                })
            });
            if let (Some(rect), Some(key)) = (rect, &item.key) {
                dyn_at.entry(key.clone()).or_insert(rect);
            }
        }
        for &entry in &entries {
            let section = self.order[entry].section;
            for l in &section.lines {
                let cresc = match l.kind() {
                    Some(LineKind::Crescendo) => true,
                    Some(LineKind::Diminuendo) => false,
                    _ => continue,
                };
                let Some((a, b, _, _)) = self.span(geoms, entry, l, line, li) else {
                    continue;
                };
                // Clear of a dynamic at either end (rule H5).
                let mut x1 = if a.line == li {
                    dyn_at
                        .get(&(entry, l.from.clone()))
                        .map_or(a.x, |r| r.x1 + 0.4)
                } else {
                    line.left + line.header
                };
                let x2 = if b.line == li {
                    dyn_at
                        .get(&(entry, l.to.clone()))
                        .map_or(b.x + b.head_w, |r| r.x0 - 0.4)
                } else {
                    line.right - 0.5
                };
                if x2 - x1 < 2.0 {
                    x1 = x2 - 2.0;
                }
                let niente = l.niente;
                dyn_row.add(MarkKind::Hairpin, |o| {
                    o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                        let y = -0.5;
                        let open = 0.6;
                        let (wide, narrow) = if cresc { (x2, x1) } else { (x1, x2) };
                        o.line(narrow, y, wide, y - open, 0.16);
                        o.line(narrow, y, wide, y + open, 0.16);
                        if niente {
                            o.circle(narrow + if cresc { -0.25 } else { 0.25 }, y, 0.25, 0.16);
                        }
                    });
                });
            }
        }
        dyn_row.below(out, pad::DYNAMICS);

        // 6. Pedal lines, below everything else.
        let mut pedal = Row::default();
        for &entry in &entries {
            let section = self.order[entry].section;
            for l in section
                .lines
                .iter()
                .filter(|l| l.kind() == Some(LineKind::Pedal))
            {
                let Some((a, b, x1, x2)) = self.span(geoms, entry, l, line, li) else {
                    continue;
                };
                let (starts, ends) = (a.line == li, b.line == li);
                pedal.add(MarkKind::Pedal, |o| {
                    let mut x = x1;
                    if starts {
                        o.glyph(metrics::PEDAL_PED, x, 0.0);
                        x += metrics::PEDAL_PED.advance + 0.3;
                    }
                    let end = if ends { x2 + 0.5 } else { x2 };
                    if end > x {
                        o.line(x, 0.0, end, 0.0, 0.16);
                    }
                    if ends {
                        o.line(end, 0.0, end, -1.0, 0.16);
                    }
                });
            }
        }
        pedal.below(out, pad::PEDAL);

        /// Where an expression starts: a word of dynamic letters is centered
        /// on its notehead (rule H5); other words start at the note.
        fn out_x(item: &Placed) -> f32 {
            if is_dynamic(&item.text) {
                item.x + item.head_w / 2.0 - expression_width(&item.text) / 2.0
            } else {
                item.x
            }
        }
    }

    /// Where a line runs on line `li`: its first and last events, and the x
    /// range it covers there. `None` when it is not on this line or its
    /// events are not on this staff.
    fn span(
        &self,
        geoms: &GeomMap,
        entry: usize,
        l: &notare_model::Line,
        line: &LinePlan,
        li: usize,
    ) -> Option<(EvGeom, EvGeom, f32, f32)> {
        let a = *geoms.get(&(entry, l.from.clone()))?;
        let b = *geoms.get(&(entry, l.to.clone()))?;
        if a.line > li || b.line < li {
            return None;
        }
        let x1 = if a.line == li {
            a.x
        } else {
            line.left + line.header
        };
        let x2 = if b.line == li {
            b.x + b.head_w
        } else {
            line.right - 0.5
        };
        Some((a, b, x1, x2))
    }

    /// Bar numbers, tempo marks, Rehearsal Marks, system text and section
    /// names above the top staff, after everything else above it.
    fn system_rows(&self, out: &mut Out, line: &LinePlan, li: usize, _lines: usize) {
        // Bar number at the start of each Wrapped line after the first.
        if self.mode == LayoutMode::Wrapped && li > 0 {
            let number = self.bars[line.from].perf.number.to_string();
            let mut row = Row::default();
            row.add(MarkKind::BarNumber, |o| {
                o.text(
                    &number,
                    line.left,
                    0.0,
                    1.2,
                    Align::Start,
                    TextStyle::BarNumber,
                )
            });
            row.above(out, pad::NOTE);
        }

        // 7. Section names, over the first full bar of the section: a
        // pick-up is left unlabeled.
        let mut names = Row::default();
        for b in line.from..line.to {
            let bar = &self.bars[b];
            let after_pickup = b > 0 && {
                let prev = &self.bars[b - 1];
                prev.section_start && prev.perf.bar.pickup && prev.entry_index == bar.entry_index
            };
            let first_full = !bar.perf.bar.pickup && (bar.section_start || after_pickup);
            // A section that is only a pick-up keeps its name there.
            let pickup_only = bar.section_start
                && bar.perf.bar.pickup
                && self
                    .bars
                    .get(b + 1)
                    .is_none_or(|n| n.entry_index != bar.entry_index);
            if first_full || pickup_only {
                let x = if b == line.from {
                    line.left
                } else {
                    line.bar_x[b - line.from] + 0.3
                };
                names.add(MarkKind::SectionName, |o| {
                    o.text(
                        &bar.section.name,
                        x,
                        0.0,
                        SECTION_NAME_SIZE,
                        Align::Start,
                        TextStyle::SectionName,
                    )
                });
            }
        }
        names.above_at_least(out, pad::SECTION, pad::SECTION - pad::SECTION_MIN);

        // 8. Tempo marks, Rehearsal Marks and system text, outside the section
        // names, never overlapping each other (H7).
        let mut items: Vec<(f32, SystemItem, usize, MarkRef)> = Vec::new();
        for b in line.from..line.to {
            let bar = &self.bars[b];
            let section = bar.section;
            if bar.section_start
                && let Some(t) = &section.tempo
            {
                items.push((
                    line.x(self.bars, b, bar.start()) - 1.0,
                    SystemItem::Tempo(t),
                    bar.entry_index,
                    MarkRef::Tempo(bar.start()),
                ));
            }
            for change in &section.tempo_changes {
                if change.at >= bar.start() && change.at < bar.end() {
                    items.push((
                        line.x(self.bars, b, change.at) - 1.0,
                        SystemItem::Tempo(&change.tempo),
                        bar.entry_index,
                        MarkRef::Tempo(change.at),
                    ));
                }
            }
            for mark in &section.rehearsal_marks {
                if mark.at >= bar.start() && mark.at < bar.end() {
                    items.push((
                        line.x(self.bars, b, mark.at) - 1.2,
                        SystemItem::Mark(&mark.text),
                        bar.entry_index,
                        MarkRef::RehearsalMark(mark.at),
                    ));
                }
            }
            for t in &section.texts {
                if let (true, Some(at)) = (t.system, t.at)
                    && at >= bar.start()
                    && at < bar.end()
                {
                    items.push((
                        line.x(self.bars, b, at),
                        SystemItem::Text(&t.text),
                        bar.entry_index,
                        MarkRef::Text(t.id.clone()),
                    ));
                }
            }
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut row = Row::default();
        let mut cursor = f32::NEG_INFINITY;
        for (x, item, entry, what) in items {
            let x = x.max(cursor + 1.0);
            let rect = row.add(MarkKind::System, |o| {
                o.selectable(entry, what, |o| match item {
                    SystemItem::Mark(text) => {
                        o.boxed_text(text, x, 0.0, 1.6, TextStyle::RehearsalMark);
                    }
                    SystemItem::Text(text) => {
                        o.text(text, x, 0.0, 1.4, Align::Start, TextStyle::Plain);
                    }
                    SystemItem::Tempo(t) => {
                        draw_tempo(o, t, x, 0.0);
                    }
                })
            });
            if let Some(rect) = rect {
                cursor = rect.x1;
            }
        }
        row.above(out, pad::SYSTEM);
    }

    fn timeline(&self, lines: &[LinePlan], boxes: Vec<LineBox>) -> Timeline {
        let mut points = Vec::new();
        let mut bars_out: Vec<BarMark> = Vec::new();
        for (li, line) in lines.iter().enumerate() {
            for b in line.from..line.to {
                let bar = &self.bars[b];
                let entry = bar.entry_index;
                let beat_len = Fraction::new(1, i64::from(bar.time.beat_type));
                let offset = if bar.perf.bar.pickup || bar.perf.merged {
                    bar.time.bar_length() - bar.perf.bar.length
                } else {
                    Fraction::ZERO
                };
                let start_ms = self.tempo.ms_at(entry, bar.start());
                if bars_out.last().is_none_or(|m| m.number != bar.perf.number) {
                    bars_out.push(BarMark {
                        number: bar.perf.number,
                        ms: start_ms,
                    });
                }
                let n = bar.cols.len();
                for (i, &(at, _)) in bar.cols.iter().enumerate() {
                    if i + 1 == n && !(b + 1 == line.to) && !(b + 1 == self.bars.len()) {
                        // The bar end is the next bar's start, except at a line end.
                        continue;
                    }
                    let x = if i + 1 == n {
                        line.end_x(self.bars, b)
                    } else {
                        line.x(self.bars, b, at)
                    };
                    let beat = ((at - bar.start() + offset).to_f64() / beat_len.to_f64()) + 1.0;
                    points.push(TimePoint {
                        ms: self.tempo.ms_at(entry, at),
                        x,
                        line: li,
                        entry,
                        bar: bar.perf.number,
                        beat,
                    });
                }
            }
        }
        let entries = self
            .order
            .iter()
            .enumerate()
            .map(|(i, p)| EntryMark {
                id: p.entry.id.clone(),
                section_id: p.entry.section_id.clone(),
                name: p.section.name.clone(),
                ms: self.tempo.entries[i].start_ms,
                end_ms: self.tempo.entries[i].end_ms,
                bar: self
                    .bars
                    .iter()
                    .find(|b| b.entry_index == i)
                    .map_or(0, |b| b.perf.number),
            })
            .collect();
        let mut marks: Vec<RehearsalMarkPoint> = Vec::new();
        for (i, p) in self.order.iter().enumerate() {
            for mark in &p.section.rehearsal_marks {
                if !marks.iter().any(|m| m.text == mark.text) {
                    marks.push(RehearsalMarkPoint {
                        text: mark.text.clone(),
                        ms: self.tempo.ms_at(i, mark.at),
                    });
                }
            }
        }
        Timeline {
            total_ms: self.tempo.total_ms(),
            points,
            lines: boxes,
            entries,
            bars: bars_out,
            rehearsal_marks: marks,
        }
    }
}

const NAME_SIZE: f32 = 1.5;

/// A drawn slur segment: points along its outer edge, for placing tuplets.
struct SlurCurve {
    line: usize,
    above: bool,
    points: Vec<(f32, f32)>,
}
/// Section names: larger than the other text above the staff, so they read as headings.
const SECTION_NAME_SIZE: f32 = 2.0;

enum SystemItem<'a> {
    Tempo(&'a notare_model::Tempo),
    Mark(&'a str),
    Text(&'a str),
}

/// Tempo text in bold, then the metronome mark. Returns the width.
fn draw_tempo(out: &mut Out, tempo: &notare_model::Tempo, x: f32, y: f32) -> f32 {
    let mut cx = x;
    if let Some(text) = &tempo.text {
        out.text(text, cx, y, 1.5, Align::Start, TextStyle::Tempo);
        cx += text::text_width(text, 1.5, true) + 0.6;
    }
    if tempo.metronome.unwrap_or(true) {
        let (note, dotted) = match prepare::note_value(tempo.beat_unit) {
            (v, d) if v >= Fraction::new(1, 1) => (metrics::MET_NOTE_WHOLE, d),
            (v, d) if v >= Fraction::new(1, 2) => (metrics::MET_NOTE_HALF_UP, d),
            (v, d) if v >= Fraction::new(1, 4) => (metrics::MET_NOTE_QUARTER_UP, d),
            (_, d) => (metrics::MET_NOTE_8TH_UP, d),
        };
        let scale = 0.7;
        out.glyph_scaled(note, cx, y, scale);
        cx += note.advance * scale + 0.2;
        if dotted > 0 {
            out.glyph_scaled(metrics::MET_AUGMENTATION_DOT, cx, y, scale);
            cx += 0.6;
        }
        let bpm = if tempo.bpm.fract() == 0.0 {
            format!("{}", tempo.bpm as i64)
        } else {
            format!("{}", tempo.bpm)
        };
        // The equals sign as two strokes: every renderer draws lines the same
        // way, while a text "=" moves by a pixel with each one's hinting.
        let size = 1.5;
        let eq = text::text_width("= ", size, true);
        let (x0, x1) = (cx + 0.2 + 0.08 * size, cx + 0.2 + 0.52 * size);
        for h in [0.24, 0.45] {
            out.line(x0, y - h * size, x1, y - h * size, 0.1 * size);
        }
        out.text(&bpm, cx + 0.2 + eq, y, size, Align::Start, TextStyle::Tempo);
        cx += 0.2 + eq + text::text_width(&bpm, size, true);
    }
    cx - x
}

/// Ink over `x0..x1` other than staff lines: notes and what is drawn on them.
fn notes_ink(out: &Out, x0: f32, x1: f32) -> impl Iterator<Item = &Rect> {
    out.ink.iter().filter(move |r| {
        let staff_line = r.y1 - r.y0 < 0.2 && r.x1 - r.x0 > 3.0;
        !staff_line && r.x0 < x1 && r.x1 > x0
    })
}

/// Highest note ink over `x0..x1`.
fn notes_top(out: &Out, x0: f32, x1: f32) -> Option<f32> {
    notes_ink(out, x0, x1).map(|r| r.y0).reduce(f32::min)
}

/// Lowest note ink over `x0..x1`.
fn notes_bottom(out: &Out, x0: f32, x1: f32) -> Option<f32> {
    notes_ink(out, x0, x1).map(|r| r.y1).reduce(f32::max)
}

/// Whether every word of an expression is dynamic letters (`mf`, `sfz`).
pub(crate) fn is_dynamic(text: &str) -> bool {
    let mut words = text.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| smufl::dynamic_glyphs(w).is_some())
}

/// The kind of mark an expression is.
fn expression_kind(text: &str) -> MarkKind {
    if is_dynamic(text) {
        MarkKind::Dynamic
    } else {
        MarkKind::Expression
    }
}

/// Width of an expression as [`draw_expression`] draws it.
pub(crate) fn expression_width(text: &str) -> f32 {
    text.split_whitespace()
        .enumerate()
        .map(|(i, word)| {
            let gap = if i > 0 { 0.5 } else { 0.0 };
            gap + smufl::dynamic_glyphs(word).map_or_else(
                || text::text_width(word, 1.4, false),
                |glyphs| glyphs.iter().map(|g| g.advance).sum(),
            )
        })
        .sum()
}

/// Expression text: dynamic letters in the music font, other words as text.
fn draw_expression(out: &mut Out, text: &str, x: f32, y: f32) {
    let mut cx = x;
    for (i, word) in text.split_whitespace().enumerate() {
        if i > 0 {
            cx += 0.5;
        }
        if let Some(glyphs) = smufl::dynamic_glyphs(word) {
            for g in glyphs {
                out.glyph(g, cx, y);
                cx += g.advance;
            }
        } else {
            out.text(word, cx, y, 1.4, Align::Start, TextStyle::Expression);
            cx += text::text_width(word, 1.4, false);
        }
    }
}

/// Every display list item's y bound helper for tests.
#[cfg(test)]
fn texts(list: &DisplayList) -> Vec<&str> {
    list.items
        .iter()
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn info_names_the_transposed_key() {
        let json = include_str!("../../../fixtures/harbor-lights.notare.json");
        let score = notare_model::load_str(json).unwrap().score;
        let info = super::score_info(&score, 0);
        assert_eq!(info.key, "G");
        assert_eq!(super::score_info(&score, -2).key, "F");
        assert_eq!(super::score_info(&score, 1).key, "Ab");
        assert_eq!(info.views.len(), 2);
        assert_eq!(info.instruments[0].name, "Voice");
        assert!(
            super::score_info_json(json.as_bytes(), 0)
                .unwrap()
                .contains("\"key\":\"G\"")
        );
        // A .notare package lays out like its score.json.
        let bytes = notare_model::write_package(
            &score,
            &notare_engine::meta(&score),
            None,
            &Default::default(),
        );
        assert_eq!(
            super::layout_bytes_json(&bytes, "{}").unwrap(),
            super::layout_json(json, "{}").unwrap()
        );
    }

    use super::*;

    fn load(text: &str) -> Score {
        notare_model::load_str(text).unwrap().score
    }

    fn morning_song() -> Score {
        load(include_str!("../../../fixtures/morning-song.notare.json"))
    }

    fn harbor_lights() -> Score {
        load(include_str!("../../../fixtures/harbor-lights.notare.json"))
    }

    #[test]
    fn lays_out_every_fixture_both_ways() {
        for text in [
            include_str!("../../../fixtures/morning-song.notare.json"),
            include_str!("../../../fixtures/c-major-scale.notare.json"),
            include_str!("../../../fixtures/two-endings.notare.json"),
            include_str!("../../../fixtures/harbor-lights.notare.json"),
        ] {
            let score = load(text);
            for layout_mode in [LayoutMode::Panorama, LayoutMode::Wrapped] {
                let l = layout(
                    &score,
                    &Options {
                        layout: layout_mode,
                        viewport: Some(Viewport {
                            width: 400.0,
                            height: 800.0,
                        }),
                        ..Options::default()
                    },
                );
                assert!(l.display_list.width > 10.0);
                assert!(l.timeline.points.windows(2).all(|w| w[0].ms <= w[1].ms));
                if layout_mode == LayoutMode::Panorama {
                    assert_eq!(l.timeline.lines.len(), 1);
                }
            }
        }
    }

    #[test]
    fn auto_mode_follows_orientation() {
        let score = morning_song();
        let portrait = layout(
            &score,
            &Options {
                viewport: Some(Viewport {
                    width: 390.0,
                    height: 844.0,
                }),
                ..Options::default()
            },
        );
        assert_eq!(portrait.mode, LayoutMode::Wrapped);
        assert!(portrait.timeline.lines.len() > 1);
        assert!(portrait.display_list.width * portrait.staff_space <= 391.0);
        let landscape = layout(
            &score,
            &Options {
                viewport: Some(Viewport {
                    width: 844.0,
                    height: 390.0,
                }),
                ..Options::default()
            },
        );
        assert_eq!(landscape.mode, LayoutMode::Panorama);
        assert_eq!(
            device_for(Viewport {
                width: 844.0,
                height: 390.0
            }),
            DeviceClass::Phone
        );
        assert_eq!(landscape.staff_space, 6.0);
    }

    #[test]
    fn views_filter_staves() {
        let score = morning_song();
        let full = layout_panorama(&score, &Options::default());
        let brass = layout_panorama(
            &score,
            &Options {
                target: Some("v-brass".into()),
                ..Options::default()
            },
        );
        assert!(brass.height < full.height);
        let chords = |l: &DisplayList| {
            l.items
                .iter()
                .filter(|i| {
                    matches!(
                        i,
                        Item::Text {
                            style: TextStyle::ChordSymbol,
                            ..
                        }
                    )
                })
                .count()
        };
        assert_eq!(chords(&brass), 0);
        assert!(chords(&full) > 0);
    }

    #[test]
    fn linked_repeat_uses_its_own_lyrics() {
        let list = layout_panorama(&morning_song(), &Options::default());
        let t = texts(&list);
        assert!(t.contains(&"Morn"));
        assert!(t.contains(&"Eve"));
    }

    #[test]
    fn transpose_respells_chord_symbols() {
        let score = morning_song();
        let up = layout_panorama(
            &score,
            &Options {
                transpose: 1,
                instrument_pitch: false,
                ..Options::default()
            },
        );
        let t = texts(&up);
        // F major up a half step is G-flat, not F-sharp.
        assert!(t.contains(&"Gb/Bb"), "{t:?}");
        assert!(!t.iter().any(|s| s.starts_with("F#")));
    }

    #[test]
    fn timeline_has_jump_targets() {
        let l = layout(&harbor_lights(), &Options::default());
        let tl = &l.timeline;
        assert_eq!(tl.entries.len(), 4);
        assert_eq!(tl.entries[1].id, "a-verse1");
        assert!(tl.rehearsal_marks.iter().any(|m| m.text == "B"));
        assert!(tl.total_ms > 10_000.0);
        // The intro's short bar and the verse pick-up are one bar.
        assert_eq!(tl.entries[1].bar, 2);
        assert!(tl.bars.windows(2).all(|w| w[1].number == w[0].number + 1));
    }

    #[test]
    fn editor_map_finds_staves_bars_and_events() {
        let score = harbor_lights();
        let (l, map) = layout_for_editor(&score, &Options::default());
        assert_eq!(l.mode, LayoutMode::Panorama);
        let staff_count: usize = score.instruments.iter().map(|i| i.staves.len()).sum();
        assert_eq!(map.staves.len(), staff_count);
        assert!(map.staves.windows(2).all(|w| w[0].top < w[1].top));
        assert!(map.bars.windows(2).all(|w| w[0].right <= w[1].left + 0.01));
        // Every event box sits on a bar of its entry, at that bar's x for its time.
        let sec = &score.sections[&score.arrangement[0].section_id];
        let (staff, ev) = sec
            .staves
            .iter()
            .find_map(|(staff, c)| Some((staff, c.voices[0].iter().find(|e| !e.is_rest())?)))
            .unwrap();
        let b = map
            .events
            .iter()
            .find(|b| b.entry == 0 && b.id == ev.id && &b.staff == staff)
            .unwrap();
        let bar = map
            .bars
            .iter()
            .find(|bar| bar.entry == 0 && bar.start <= ev.at && ev.at < bar.end)
            .unwrap();
        assert!(
            (bar.x(ev.at) - b.x).abs() < 1.0,
            "{} vs {}",
            bar.x(ev.at),
            b.x
        );
    }

    #[test]
    fn editor_map_finds_marks() {
        let score = morning_song();
        let options = Options {
            layout: LayoutMode::Panorama,
            ..Default::default()
        };
        let (layout, map) = layout_for_editor(&score, &options);
        let sections: Vec<_> = score
            .arrangement
            .iter()
            .map(|e| &score.sections[&e.section_id])
            .collect();
        // Every text and Chord Symbol of a section is there, on the page.
        for m in &map.marks {
            assert!(m.left < m.right && m.top < m.bottom, "{m:?}");
            assert!(m.top >= 0.0 && m.bottom <= layout.display_list.height);
            let s = sections[m.entry];
            match &m.what {
                MarkRef::Text(id) => assert!(s.texts.iter().any(|t| t.id == *id)),
                MarkRef::Line(id) => assert!(s.lines.iter().any(|l| l.id == *id)),
                _ => {}
            }
        }
        let chords: usize = sections.iter().map(|s| s.chord_symbols.len()).sum();
        let found = |f: fn(&MarkRef) -> bool| map.marks.iter().filter(|m| f(&m.what)).count();
        assert_eq!(found(|m| matches!(m, MarkRef::Chord(_))), chords);
        assert!(found(|m| matches!(m, MarkRef::Clef(_))) > 0);
        assert!(found(|m| matches!(m, MarkRef::Time(_))) > 0);
    }

    #[test]
    fn display_list_is_stable_json() {
        let list = layout_panorama(&harbor_lights(), &Options::default());
        let json = serde_json::to_string(&list).unwrap();
        let back: DisplayList = serde_json::from_str(&json).unwrap();
        assert_eq!(list, back);
    }
}

#[cfg(test)]
mod rule_tests {
    use super::*;

    /// Every fixture in Panorama and Wrapped, at the golden device sizes.
    fn all_problems() -> Vec<String> {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let mut found = Vec::new();
        let mut names: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(|e| {
                let p = e.unwrap().path();
                let n = p
                    .file_name()?
                    .to_str()?
                    .strip_suffix(".notare.json")?
                    .to_owned();
                Some((n, p))
            })
            .collect();
        names.sort();
        for (name, path) in names {
            let score = notare_model::load_str(&std::fs::read_to_string(&path).unwrap())
                .unwrap()
                .score;
            for (w, h) in [
                (1280.0, 800.0),
                (800.0, 1280.0),
                (390.0, 844.0),
                (844.0, 390.0),
            ] {
                for mode in [LayoutMode::Panorama, LayoutMode::Wrapped] {
                    let options = Options {
                        viewport: Some(Viewport {
                            width: w,
                            height: h,
                        }),
                        layout: mode,
                        ..Options::default()
                    };
                    let mut checks = Vec::new();
                    layout_with(&score, &options, Some(&mut checks));
                    for p in check::problems(&checks) {
                        found.push(format!("{name} {mode:?} {w}x{h}: {p}"));
                    }
                }
            }
        }
        found
    }

    #[test]
    fn section_names_sit_over_the_first_full_bar() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let text = std::fs::read_to_string(root.join("harbor-lights.notare.json")).unwrap();
        let score = notare_model::load_str(&text).unwrap().score;
        let list = layout_panorama(&score, &Options::default());
        let x_of = |want: &str, style: TextStyle| {
            list.items.iter().find_map(|i| match i {
                Item::Text {
                    text, x, style: s, ..
                } if text == want && *s == style => Some(*x),
                _ => None,
            })
        };
        // The Verse's pick-up ("The") comes before its name.
        let pickup = x_of("The", TextStyle::Lyric).unwrap();
        let name = x_of("Verse", TextStyle::SectionName).unwrap();
        assert!(name > pickup + 1.0, "Verse at {name}, pick-up at {pickup}");
    }

    #[test]
    fn marks_never_collide() {
        let found = all_problems();
        assert!(
            found.is_empty(),
            "{} problems:\n{}",
            found.len(),
            found.join("\n")
        );
    }
}
