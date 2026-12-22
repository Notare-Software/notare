//! The timeline: where playback is on the page at any moment.

use notare_model::Fraction;
use serde::{Deserialize, Serialize};

use crate::draw::Engraver;
use crate::engrave::LinePlan;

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

impl Engraver<'_, '_> {
    pub(crate) fn timeline(&self, lines: &[LinePlan], boxes: Vec<LineBox>) -> Timeline {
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
