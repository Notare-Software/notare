//! Multi-bar rests: a run of empty bars in an instrument's own part, drawn as
//! one wide bar with their number above it.
//!
//! The bars stay in the plan, each with its share of the width and without a
//! barline between them, so playback and jumps still find every one.

use notare_model::{BarlineType, Fraction, Score, TimeSignature};

use crate::Options;
use crate::engrave::{THIN, time_digits};
use crate::out::Out;
use crate::prepare::{BarPlan, StaffRef};
use crate::shape::Shape;

/// The width of the whole rest, before a line is stretched.
const WIDTH: f32 = 11.0;
/// Between the thick line and the barlines beside it.
const SIDE: f32 = 1.2;
/// The thick line, and the short lines at its ends.
const THICKNESS: f32 = 0.7;
const END_HEIGHT: f32 = 2.0;

/// A bar's place in a multi-bar rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarRest {
    /// 0 for the first bar of the rest.
    pub index: usize,
    /// How many bars it has.
    pub count: usize,
}

impl BarRest {
    /// Whether the rest goes on in the next bar.
    pub fn goes_on(self) -> bool {
        self.index + 1 < self.count
    }
}

/// Whether one instrument is shown alone, as its player reads it: not the full
/// score or a view.
pub(crate) fn own_part(score: &Score, options: &Options) -> bool {
    options.target.as_deref().is_some_and(|target| {
        score.views.iter().all(|v| v.id != target)
            && score.instruments.iter().any(|i| i.id == target)
    })
}

/// Joins the empty bars that follow each other into multi-bar rests.
pub(crate) fn join(bars: &mut [BarPlan<'_>], staves: &[StaffRef<'_>]) {
    let mut from = 0;
    while from < bars.len() {
        let mut to = from + 1;
        if can_join(&bars[from], staves) {
            while to < bars.len()
                && bars[to - 1].end_barline == BarlineType::Single
                && !starts_anew(&bars[to])
                && can_join(&bars[to], staves)
            {
                to += 1;
            }
        }
        let count = to - from;
        if count > 1 {
            for (index, bar) in bars[from..to].iter_mut().enumerate() {
                bar.rest = Some(BarRest { index, count });
                bar.content = WIDTH / count as f32;
                // The first beat stands clear of the barline, as in any bar.
                let first = if index == 0 { 1.0 } else { 0.0 };
                bar.cols = vec![(bar.start(), first), (bar.end(), bar.content)];
            }
        }
        from = to;
    }
}

/// Whether the reader needs to see where this bar starts: a section with a
/// name, a new key, time, clef, instrument or tempo, a Rehearsal Mark or
/// system text.
fn starts_anew(bar: &BarPlan<'_>) -> bool {
    let section = bar.section;
    let here = |at: Fraction| at == bar.start();
    // The name of a section with a pick-up stands over its first full bar.
    let named = !section.name.is_empty()
        && (bar.section_start || section.pickup.is_some_and(|p| p == bar.start()));
    named
        || bar.section_start && section.tempo.is_some()
        || bar.double_before
        || bar.lead > 0.0
        || bar.show_key
        || bar.show_time
        || bar.names.iter().any(|n| here(n.at))
        || section.tempo_changes.iter().any(|c| here(c.at))
        || section.rehearsal_marks.iter().any(|m| here(m.at))
        || section
            .texts
            .iter()
            .any(|t| t.system && t.at.is_some_and(here))
}

/// Whether a bar is a full bar of rest, with nothing in it the reader would
/// miss.
fn can_join(bar: &BarPlan<'_>, staves: &[StaffRef<'_>]) -> bool {
    let full = |time: &TimeSignature| bar.perf.bar.length == time.bar_length();
    if bar.perf.bar.pickup || bar.perf.merged || bar.join_next || !full(&bar.time) {
        return false;
    }
    let marked = |ev: &crate::prepare::Ev<'_>| {
        ev.src
            .is_some_and(|s| !s.articulations.is_empty() || s.tremolo.is_some())
    };
    let quiet = bar
        .cells
        .iter()
        .flatten()
        .all(|ev| ev.is_rest() && ev.graces.is_empty() && !marked(ev));
    let cued = bar.cues.iter().any(|c| !c.events.is_empty());
    quiet && !cued && !has_marks(bar, staves)
}

/// Whether anything but rests is drawn in the bar, or partway through it.
fn has_marks(bar: &BarPlan<'_>, staves: &[StaffRef<'_>]) -> bool {
    let section = bar.section;
    let inside = |at: Fraction| at >= bar.start() && at < bar.end();
    let partway = |at: Fraction| at > bar.start() && at < bar.end();
    if section.key_changes.iter().any(|c| partway(c.at))
        || section.tempo_changes.iter().any(|c| partway(c.at))
        || section.rehearsal_marks.iter().any(|m| partway(m.at))
        || bar.names.iter().any(|n| partway(n.at))
    {
        return true;
    }
    let chords = staves.iter().any(|s| s.inst.show_chord_symbols);
    if chords && section.chord_symbols.iter().any(|c| inside(c.at)) {
        return true;
    }
    staves.iter().any(|staff| {
        let content = section.staves.get(&staff.staff.id);
        let find = |id: &str| {
            let events = content.into_iter().flat_map(|c| c.voices.iter().flatten());
            events.into_iter().find(|e| e.id == id)
        };
        let clefs = content.is_some_and(|c| {
            c.clef_changes
                .iter()
                .any(|c| inside(c.at) && !c.at.is_zero())
        });
        let texts = section.texts.iter().any(|t| {
            if t.system {
                return t.at.is_some_and(partway);
            }
            match &t.event {
                Some(id) => find(id).is_some_and(|e| inside(e.at)),
                None => t.staff.as_ref() == Some(&staff.staff.id) && t.at.is_some_and(inside),
            }
        });
        // A line from one note to another across the bar, such as a hairpin
        // or pedal.
        let lines = section.lines.iter().any(|l| {
            let (Some(a), Some(b)) = (find(&l.from), find(&l.to)) else {
                return false;
            };
            a.at < bar.end() && b.at + b.dur > bar.start()
        });
        clefs || texts || lines
    })
}

/// Draws a multi-bar rest between two barlines on one staff.
pub(crate) fn draw(out: &mut Out, count: usize, x0: f32, x1: f32, shape: Shape) {
    let (x0, x1, y) = (x0 + SIDE, x1 - SIDE, shape.middle());
    out.line(x0, y, x1, y, THICKNESS);
    for x in [x0, x1] {
        out.line(x, y - END_HEIGHT / 2.0, x, y + END_HEIGHT / 2.0, THIN);
    }
    let digits = time_digits(u32::try_from(count).unwrap_or(u32::MAX));
    let width: f32 = digits.iter().map(|g| g.advance).sum();
    let mut x = (x0 + x1 - width) / 2.0;
    // A number is 2 sp high around its middle.
    let y = shape.barline_top().min(0.0) - 1.6;
    for g in digits {
        out.glyph(g, x, y);
        x += g.advance;
    }
}
