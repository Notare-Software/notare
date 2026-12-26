//! Draws the music of one staff on one line: staff lines, clefs, signatures,
//! notes, rests, beams, articulations, ties, slurs, tuplets and barlines.
//! Coordinates are relative to the staff's top line.

use std::collections::BTreeMap;

use notare_engine::bars::{beat_index, gap_rest_id};
use notare_model::{
    Articulation, BarlineType, BeamMode, Clef, Fraction, Notehead, StemDirection, TimeSignature,
    TimeSymbol,
};

use crate::MarkRef;
use crate::bar_rests;
use crate::metrics::{self as m, GlyphMetrics};
use crate::out::Out;
use crate::prepare::{BarPlan, DNote, Ev, StaffRef, key_width, note_value, time_width};
use crate::shape::Shape;
use crate::tab::{self, Among, Gaps};
use crate::{marks, seats, tremolo};

pub(crate) const STAFF_LINE: f32 = 0.13;
pub(crate) const STEM: f32 = 0.12;
const LEDGER: f32 = 0.16;
pub(crate) const THIN: f32 = 0.16;
const THICK: f32 = 0.5;
pub(crate) const BEAM: f32 = 0.5;
pub(crate) const BEAM_GAP: f32 = 0.75;
/// The size of a clef drawn where it changes.
pub(crate) const CLEF_CHANGE: f32 = 0.75;

/// Where the bars of one line sit.
#[derive(Debug, Clone)]
pub(crate) struct LinePlan {
    /// Index of the first bar, and one past the last.
    pub from: usize,
    pub to: usize,
    /// Left edge of the staves.
    pub left: f32,
    /// Width of the line's opening header (clef, key, time).
    pub header: f32,
    /// Whether the header shows a time signature.
    pub header_time: bool,
    /// Left barline position of each bar.
    pub bar_x: Vec<f32>,
    /// Stretch applied to each bar's content.
    pub stretch: Vec<f32>,
    /// Right edge of the staves.
    pub right: f32,
    /// Staves shown on this line (indexes into the target staves).
    pub staves: Vec<usize>,
}

impl LinePlan {
    /// The same places in the space of music that is drawn to be made smaller
    /// by `scale`.
    pub fn smaller(&self, bars: &[BarPlan<'_>], scale: f32) -> LinePlan {
        let bar_x = (self.from..self.to).map(|b| {
            // The room before the notes keeps its width.
            self.content_x(bars, b) / scale - self.lead(bars, b)
        });
        LinePlan {
            left: self.left / scale,
            header: self.header / scale,
            right: self.right / scale,
            bar_x: bar_x.collect(),
            stretch: self.stretch.iter().map(|k| k / scale).collect(),
            ..self.clone()
        }
    }

    pub fn lead(&self, bars: &[BarPlan<'_>], b: usize) -> f32 {
        if b == self.from { 0.0 } else { bars[b].lead }
    }

    pub fn content_x(&self, bars: &[BarPlan<'_>], b: usize) -> f32 {
        self.bar_x[b - self.from] + self.lead(bars, b)
    }

    /// x of a position in bar `b`.
    pub fn x(&self, bars: &[BarPlan<'_>], b: usize, at: Fraction) -> f32 {
        self.content_x(bars, b) + bars[b].x_at(at) * self.stretch[b - self.from]
    }

    /// x of the barline at the end of bar `b`.
    pub fn end_x(&self, bars: &[BarPlan<'_>], b: usize) -> f32 {
        self.content_x(bars, b) + bars[b].content * self.stretch[b - self.from]
    }
}

/// Geometry of a drawn event, for spanners.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EvGeom {
    pub line: usize,
    /// Left edge of the notehead.
    pub x: f32,
    pub head_w: f32,
    /// y of the highest and lowest notehead (or the rest).
    pub top: f32,
    pub bottom: f32,
    /// Stem direction and end, if it has a stem.
    pub stem_up: bool,
    pub stem_end: Option<f32>,
    /// y where the stem leaves the notehead it starts at.
    pub stem_from: f32,
    /// The stem goes to the middle of the number, on a tab staff.
    pub centered: bool,
    /// Left edge of its accidentals and grace notes, and right edge of its
    /// dots.
    pub left: f32,
    pub right: f32,
    pub is_rest: bool,
}

impl EvGeom {
    /// Drawn smaller by `scale`.
    pub fn scaled(self, scale: f32) -> EvGeom {
        EvGeom {
            x: self.x * scale,
            head_w: self.head_w * scale,
            top: self.top * scale,
            bottom: self.bottom * scale,
            stem_end: self.stem_end.map(|y| y * scale),
            stem_from: self.stem_from * scale,
            left: self.left * scale,
            right: self.right * scale,
            ..self
        }
    }

    /// x of the stem.
    pub fn stem_x(&self) -> f32 {
        if self.centered {
            self.x + self.head_w / 2.0
        } else if self.stem_up {
            self.x + self.head_w - STEM / 2.0
        } else {
            self.x + STEM / 2.0
        }
    }
}

/// Records for spanners, keyed by (bar entry index, event id). Ordered, so
/// that going through it gives the same layout every time.
pub(crate) type GeomMap = BTreeMap<(usize, String), EvGeom>;

/// One event in voice order, for ties and lyrics.
#[derive(Debug, Clone)]
pub(crate) struct Seq {
    pub geom: EvGeom,
    pub entry: usize,
    pub id: Option<String>,
    /// The tied pitches, each with the side the user gave its tie.
    pub tied: Vec<(notare_model::Pitch, Option<notare_model::Placement>)>,
    /// The notes left to ring, in the same way.
    pub ringing: Vec<(notare_model::Pitch, Option<notare_model::Placement>)>,
    pub pitches: Vec<Tied>,
    /// The heights of its dots.
    pub dots: Vec<f32>,
    /// Other voices share the staff in its bar.
    pub shares_staff: bool,
}

/// A note that a tie can start or end at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tied {
    pub pitch: notare_model::Pitch,
    pub y: f32,
    /// The edges of its notehead.
    pub left: f32,
    pub right: f32,
}

pub(crate) fn clef_glyph(clef: Clef) -> (GlyphMetrics, i32) {
    // The second value is the staff line (from the bottom, from 0) the clef sits on.
    match clef {
        Clef::Treble | Clef::Other(_) => (m::G_CLEF, 1),
        Clef::Treble8va => (m::G_CLEF_8VA, 1),
        Clef::Treble8vb => (m::G_CLEF_8VB, 1),
        Clef::Bass => (m::F_CLEF, 3),
        Clef::Bass8va => (m::F_CLEF_8VA, 3),
        Clef::Bass8vb => (m::F_CLEF_8VB, 3),
        Clef::Soprano => (m::C_CLEF, 0),
        Clef::MezzoSoprano => (m::C_CLEF, 1),
        Clef::Alto => (m::C_CLEF, 2),
        Clef::Tenor => (m::C_CLEF, 3),
        Clef::Baritone => (m::C_CLEF, 4),
        Clef::Percussion => (m::PERCUSSION_CLEF, 2),
        Clef::Tab => (m::TAB_CLEF_6, 2),
    }
}

pub(crate) fn draw_clef(out: &mut Out, clef: Clef, x: f32, scale: f32) -> f32 {
    let (glyph, line) = clef_glyph(clef);
    out.glyph_scaled(glyph, x, 4.0 - line as f32, scale);
    x + glyph.advance * scale
}

pub(crate) fn draw_key(out: &mut Out, fifths: i8, clef: Clef, mut x: f32) -> f32 {
    // Treble clef positions (half spaces above the bottom line).
    const SHARPS: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
    const FLATS: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];
    // How far the clef moves them, and the highest place: anything above it
    // goes an octave lower.
    let (shift, highest) = match clef {
        Clef::Bass | Clef::Bass8va | Clef::Bass8vb => (-2, 9),
        Clef::Soprano => (2, 9),
        Clef::MezzoSoprano if fifths > 0 => (-3, 9),
        Clef::MezzoSoprano => (4, 8),
        Clef::Alto => (-1, 9),
        Clef::Tenor => (1, 8),
        Clef::Baritone => (3, 8),
        _ => (0, 9),
    };
    let (glyph, places) = if fifths >= 0 {
        (m::SHARP, &SHARPS)
    } else {
        (m::FLAT, &FLATS)
    };
    for &pos in places.iter().take(fifths.unsigned_abs() as usize) {
        let mut pos = pos + shift;
        if pos > highest {
            pos -= 7;
        }
        out.glyph(glyph, x, out.y_of(pos));
        x += 1.0;
    }
    x
}

/// Draws a time signature around `middle`, the middle of the staff.
pub(crate) fn draw_time(out: &mut Out, time: TimeSignature, x: f32, middle: f32) -> f32 {
    let w = time_width(time);
    if let Some(symbol) = time_symbol(time) {
        out.glyph(symbol, x, middle);
        return x + w;
    }
    let draw = |out: &mut Out, glyphs: Vec<GlyphMetrics>, y: f32| {
        let dw = time_number_width(&glyphs);
        let mut dx = x + (w - dw) / 2.0;
        for g in glyphs {
            out.glyph(g, dx, y);
            dx += g.advance;
        }
    };
    draw(out, time_beats(time), middle - 1.0);
    draw(out, time_digits(time.beat_type), middle + 1.0);
    x + w
}

/// The sign a time signature is written with instead of its numbers.
pub(crate) fn time_symbol(time: TimeSignature) -> Option<GlyphMetrics> {
    match time.symbol? {
        TimeSymbol::Common => Some(m::TIME_SIG_COMMON),
        TimeSymbol::Cut => Some(m::TIME_SIG_CUT),
        TimeSymbol::Other(_) => None,
    }
}

/// A number in time signature digits.
pub(crate) fn time_digits(n: u32) -> Vec<GlyphMetrics> {
    n.to_string().bytes().map(|d| digit(d - b'0')).collect()
}

/// The width of one number of a time signature. Every digit counts as wide as
/// a 0, so that signatures line up.
pub(crate) fn time_number_width(glyphs: &[GlyphMetrics]) -> f32 {
    let plus = glyphs.iter().filter(|g| **g == m::TIME_SIG_PLUS).count();
    (glyphs.len() - plus) as f32 * m::TIME_SIG_0.advance + plus as f32 * m::TIME_SIG_PLUS.advance
}

/// The upper number of a time signature, or its groups with a + between them.
pub(crate) fn time_beats(time: TimeSignature) -> Vec<GlyphMetrics> {
    if time.groups.is_empty() || !time.has_whole_groups() {
        return time_digits(time.beats);
    }
    let mut out = Vec::new();
    for (i, n) in time.groups.as_slice().iter().enumerate() {
        if i > 0 {
            out.push(m::TIME_SIG_PLUS);
        }
        out.extend(time_digits(u32::from(*n)));
    }
    out
}

fn digit(d: u8) -> GlyphMetrics {
    [
        m::TIME_SIG_0,
        m::TIME_SIG_1,
        m::TIME_SIG_2,
        m::TIME_SIG_3,
        m::TIME_SIG_4,
        m::TIME_SIG_5,
        m::TIME_SIG_6,
        m::TIME_SIG_7,
        m::TIME_SIG_8,
        m::TIME_SIG_9,
    ][usize::from(d.min(9))]
}

pub(crate) fn tuplet_digit(d: u32) -> GlyphMetrics {
    [
        m::TUPLET_0,
        m::TUPLET_1,
        m::TUPLET_2,
        m::TUPLET_3,
        m::TUPLET_4,
        m::TUPLET_5,
        m::TUPLET_6,
        m::TUPLET_7,
        m::TUPLET_8,
        m::TUPLET_9,
    ][(d % 10) as usize]
}

/// Draws a barline of a style at x, over one staff.
pub(crate) fn draw_barline(out: &mut Out, kind: BarlineType, x: f32, top: f32, bottom: f32) {
    match kind {
        BarlineType::Single | BarlineType::Other(_) => out.line(x, top, x, bottom, THIN),
        BarlineType::Double => {
            out.line(x - 0.55, top, x - 0.55, bottom, THIN);
            out.line(x, top, x, bottom, THIN);
        }
        BarlineType::Final => {
            out.line(x - 0.95, top, x - 0.95, bottom, THIN);
            out.line(x - 0.25, top, x - 0.25, bottom, THICK);
        }
        BarlineType::Dashed => out.dashed(x, top, x, bottom, 0.5, 0.25),
        BarlineType::Dotted => out.dashed(x, top, x, bottom, THIN, 0.34),
        BarlineType::Short => out.line(x, top + 1.0, x, bottom - 1.0, THIN),
        BarlineType::Tick => out.line(x, top - 0.5, x, top + 0.5, THIN),
        BarlineType::Hidden => {}
    }
}

/// Draws the staff on one line and returns the event geometry for spanners.
#[allow(clippy::too_many_arguments)]
pub(crate) fn engrave_staff(
    out: &mut Out,
    bars: &[BarPlan<'_>],
    line: &LinePlan,
    line_index: usize,
    staff_index: usize,
    staff: &StaffRef<'_>,
    geoms: &mut GeomMap,
    seqs: &mut [Vec<Seq>; 4],
    tuplets: &mut Vec<TupletMark>,
    options: &crate::Options,
    cues: Option<&Out>,
) {
    let shape = staff.shape();
    if !staff.is_tab() {
        shape.draw(out, line.left, line.right, &[]);
    }
    // Where the numbers of a tab staff leave out its strings.
    let mut gaps = Gaps::new();
    // Opening header.
    let first = &bars[line.from];
    let clef = first.cues[staff_index].clef_before;
    let clef = clef.unwrap_or_else(|| staff.clef_at(first.section, first.start()));
    let mut x = line.left + 0.6;
    let entry = first.entry_index;
    out.selectable(entry, MarkRef::Clef(first.start()), |o| {
        x = if staff.is_tab() {
            tab::draw_clef(o, shape, x)
        } else {
            draw_clef(o, clef, x, 1.0)
        } + 0.6;
    });
    let key = first.staff_keys[staff_index];
    if key != 0 {
        out.selectable(entry, MarkRef::Key(first.start()), |o| {
            x = draw_key(o, key, clef, x) + 0.4;
        });
    }
    if line.header_time && !staff.frets_only() {
        out.selectable(entry, MarkRef::Time(first.start()), |o| {
            // On one vertical line in every staff, past the widest key.
            let x = line.left + line.header - 0.8 - time_width(first.time);
            draw_time(o, first.time, x, shape.middle());
        });
    }

    for b in line.from..line.to {
        let bar = &bars[b];
        let content_x = line.content_x(bars, b);
        let stretch = line.stretch[b - line.from];
        // Bar-start header (not on the line's first bar, where the line header shows it).
        if b != line.from {
            let mut hx = line.bar_x[b - line.from] + 0.6;
            let clef_here = staff.clef_at(bar.section, bar.start());
            if let Some(clef) = bar.new_clefs[staff_index] {
                out.selectable(bar.entry_index, MarkRef::Clef(bar.start()), |o| {
                    draw_clef(o, clef, hx, CLEF_CHANGE);
                });
            }
            hx += bar.clef_lead;
            let k = bar.staff_keys[staff_index];
            if bar.new_keys[staff_index] && (k != 0 || bars[b - 1].staff_keys[staff_index] != 0) {
                out.selectable(bar.entry_index, MarkRef::Key(bar.start()), |o| {
                    hx = draw_key(o, k, clef_here, hx) + 0.8;
                });
            }
            if bar.show_time && !staff.frets_only() {
                out.selectable(bar.entry_index, MarkRef::Time(bar.start()), |o| {
                    let start = line.bar_x[b - line.from] + 0.6;
                    let x = start + bar.lead - 0.8 - time_width(bar.time);
                    draw_time(o, bar.time, x, shape.middle());
                });
            }
        }
        if bar.double_before && b != line.from {
            let x0 = line.bar_x[b - line.from];
            let (top, bottom) = (shape.barline_top(), shape.barline_bottom());
            out.line(x0 - 0.55, top, x0 - 0.55, bottom, THIN);
            out.barlines.push((x0 - 0.55 - THIN / 2.0, x0 + THIN / 2.0));
        }
        // Clef and key changes inside the bar.
        let keys = staff.keys_inside(bar, options);
        for (at, clef) in staff.clefs_inside(bar, staff_index) {
            let key = keys.iter().find(|k| k.0 == at);
            let room = key.map_or(0.0, |k| key_width(k.1) + 1.0);
            let cx = line.x(bars, b, at) - room - 2.8;
            out.selectable(bar.entry_index, MarkRef::Clef(at), |o| {
                draw_clef(o, clef, cx, CLEF_CHANGE);
            });
        }
        for (at, k) in keys {
            let clef_here = staff.clef_at(bar.section, at);
            let kx = line.x(bars, b, at) - key_width(k) - 1.0;
            out.selectable(bar.entry_index, MarkRef::Key(at), |o| {
                draw_key(o, k, clef_here, kx);
            });
        }

        for change in &bar.cues[staff_index].clefs {
            let cx = change.x(line.x(bars, b, change.at));
            draw_clef(out, change.clef, cx, CLEF_CHANGE);
        }

        out.entry = bar.entry_index;
        let place = Place {
            bar,
            staff_index,
            staff,
            content_x,
            stretch,
            line_index,
            cue: false,
            cues,
        };
        if staff.frets_only() {
            draw_frets(out, &place, geoms, &mut gaps);
        } else if let Some(rest) = bar.rest {
            if rest.index == 0 {
                let end = line.end_x(bars, b + rest.count - 1);
                let start = content_x - if b == line.from { 0.6 } else { 0.0 };
                bar_rests::draw(out, rest.count, start, end, shape);
            }
            // The rests are not drawn, but end the ties before them.
            seqs[0].push(silent(&place));
        } else {
            draw_voices(out, &place, geoms, seqs, tuplets, &mut gaps);
        }

        // Barline at the end of the bar.
        if !bar.joined_to_next() {
            let ex = line.end_x(bars, b);
            let (top, bottom) = (shape.barline_top(), shape.barline_bottom());
            draw_barline(out, bar.end_barline, ex, top, bottom);
            let x0 = match bar.end_barline {
                BarlineType::Double => ex - 0.55,
                BarlineType::Final => ex - 0.95,
                _ => ex,
            };
            out.barlines.push((x0 - THIN / 2.0, ex + THIN / 2.0));
        }
    }
    if staff.is_tab() {
        shape.draw(out, line.left, line.right, &gaps);
    }
}

/// One bar of one staff, and where it is on its line.
struct Place<'e, 'a> {
    bar: &'e BarPlan<'a>,
    staff_index: usize,
    staff: &'e StaffRef<'a>,
    /// Left edge of the notes, and how far they are stretched.
    content_x: f32,
    stretch: f32,
    line_index: usize,
    /// It is where the cue notes go, not the staff's own music.
    cue: bool,
    /// The cue notes drawn on the line already.
    cues: Option<&'e Out>,
}

impl Place<'_, '_> {
    /// x of a position in the bar.
    fn x(&self, at: Fraction) -> f32 {
        self.content_x + self.bar.x_at(at) * self.stretch
    }

    /// How far the cue notes reach that a rest makes way for.
    fn beside(&self, ev: &Ev<'_>) -> Option<Beside> {
        let under = ev.under_cue?;
        let (x0, x1) = (self.x(ev.at), self.x(ev.at + ev.dur));
        if under {
            let y = self.cues?.bottom_in(x0, x1)?;
            Some(Beside::Under(y))
        } else {
            let y = self.cues?.top_in(x0, x1)?;
            Some(Beside::Over(y))
        }
    }
}

/// Draws the cue notes of one staff on one line, in the space of a smaller
/// [`Out`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn engrave_cues(
    out: &mut Out,
    bars: &[BarPlan<'_>],
    line: &LinePlan,
    line_index: usize,
    staff_index: usize,
    staff: &StaffRef<'_>,
    geoms: &mut GeomMap,
    seqs: &mut [Vec<Seq>; 4],
    tuplets: &mut Vec<TupletMark>,
) {
    for (b, bar) in bars.iter().enumerate().take(line.to).skip(line.from) {
        if bar.cues[staff_index].events.is_empty() {
            continue;
        }
        out.entry = bar.entry_index;
        let place = Place {
            bar,
            staff_index,
            staff,
            content_x: line.content_x(bars, b),
            stretch: line.stretch[b - line.from],
            line_index,
            cue: true,
            cues: None,
        };
        draw_voices(out, &place, geoms, seqs, tuplets, &mut Gaps::new());
    }
}

/// A bar of a multi-bar rest in the order of events.
fn silent(place: &Place<'_, '_>) -> Seq {
    let x = place.x(place.bar.start());
    Seq {
        geom: EvGeom {
            line: place.line_index,
            x,
            head_w: 0.0,
            top: 2.0,
            bottom: 2.0,
            stem_up: true,
            stem_end: None,
            stem_from: 2.0,
            left: x,
            right: x,
            centered: false,
            is_rest: true,
        },
        entry: place.bar.entry_index,
        id: None,
        tied: Vec::new(),
        ringing: Vec::new(),
        pitches: Vec::new(),
        dots: Vec::new(),
        shares_staff: false,
    }
}

/// Draws the frets of a bar whose rhythm is on the notation staff.
fn draw_frets(out: &mut Out, place: &Place<'_, '_>, geoms: &mut GeomMap, gaps: &mut Gaps) {
    for ev in &place.bar.cells[place.staff_index] {
        let g = tab::draw_frets(out, ev, place.x(ev.at), place.line_index, gaps);
        if let (Some(g), Some(src)) = (g, ev.src) {
            geoms.insert((place.bar.entry_index, src.id.clone()), g);
        }
    }
}

/// Draws the notes and rests of a bar, with what stands on them.
fn draw_voices(
    out: &mut Out,
    place: &Place<'_, '_>,
    geoms: &mut GeomMap,
    seqs: &mut [Vec<Seq>; 4],
    tuplets: &mut Vec<TupletMark>,
    gaps: &mut Gaps,
) {
    let &Place {
        bar,
        staff_index,
        staff,
        content_x,
        stretch,
        line_index,
        ..
    } = place;
    let (shape, tab) = (staff.shape(), staff.is_tab() && !place.cue);
    let cell = if place.cue {
        &bar.cues[staff_index].events
    } else {
        &bar.cells[staff_index]
    };
    let voices = cell.iter().map(|e| e.voice).max().map_or(1, |v| v + 1);
    let multi = seats::several_voices(cell);
    for v in 0..voices.min(4) {
        let events: Vec<&Ev<'_>> = cell.iter().filter(|e| e.voice == v).collect();
        let groups = beam_groups(&events, bar.time, bar.start());
        let mut drawn: Vec<Option<EvGeom>> = vec![None; events.len()];
        for group in &groups {
            let up = if tab {
                tab::stem_up(&events, group, multi, v)
            } else {
                group_stem_up(&events, group, multi, v)
            };
            for &i in group {
                let ev = events[i];
                let x = if ev.whole_bar {
                    content_x + (bar.content * stretch) / 2.0 - 0.75
                } else {
                    place.x(ev.at) + ev.seat.dx
                };
                let among = Among {
                    up,
                    beamed: group.len() > 1,
                    multi,
                    voice: v,
                    line: line_index,
                    beside: place.beside(ev),
                };
                let g = if tab {
                    tab::draw_event(out, ev, x, shape, among, gaps)
                } else {
                    draw_event(out, ev, x, shape, among)
                };
                drawn[i] = Some(g);
            }
            if group.len() > 1 {
                let strokes = events[group[0]].tremolo_to_next;
                if strokes.is_some() && drawn[group[0]].is_some_and(|g| g.stem_end.is_none()) {
                    tremolo::between_heads(out, &drawn, group, strokes.unwrap_or(3));
                } else {
                    draw_beams(out, &events, group, &mut drawn, up);
                }
            }
        }
        for (i, ev) in events.iter().enumerate() {
            let g = drawn[i].expect("every event is drawn");
            tremolo::on_stem(out, ev, &g, drawn_beams(ev, &groups, i));
            draw_after(out, ev, &g);
            marks::beside(out, ev, &g);
            // A rest that only fills a gap can be selected like any other.
            let id = match ev.src {
                Some(src) => Some(src.id.clone()),
                None if ev.is_rest() => Some(gap_rest_id(&staff.staff.id, ev.at, ev.dur)),
                None => None,
            };
            if let Some(id) = id {
                geoms.insert((bar.entry_index, id), g);
            }
            seqs[v.min(3)].push(Seq {
                geom: g,
                entry: bar.entry_index,
                id: ev.src.map(|s| s.id.clone()),
                tied: ties_of(ev, |n| n.tie),
                ringing: ties_of(ev, |n| n.let_ring && !n.tie),
                pitches: ev
                    .notes
                    .iter()
                    .enumerate()
                    .map(|(n, note)| {
                        let head = ev.seat.heads.get(n).copied();
                        let (left, right) = head.unwrap_or((0.0, g.head_w));
                        Tied {
                            pitch: note.pitch,
                            y: out.y_of(note.pos),
                            left: g.x + left,
                            right: g.x + right,
                        }
                    })
                    .collect(),
                dots: ev.seat.dot_rows.iter().map(|&row| out.y_of(row)).collect(),
                shares_staff: multi,
            });
        }
        // A cue has those of the staff it comes from.
        let of_staff = |id: &str| place.cue || *id == staff.staff.id;
        let contents = bar.section.staves.iter().filter(|c| of_staff(c.0));
        let all = contents.flat_map(|c| &c.1.tuplets);
        place_tuplets(tuplets, line_index, out.gap, all, &events, &drawn);
    }
}

/// Groups the events of one voice in one bar for beaming. Each group is a
/// list of indexes; single events stand alone. Beats count from the bar's
/// start, which after a pick-up is not on a section beat.
pub(crate) fn beam_groups(
    events: &[&Ev<'_>],
    time: TimeSignature,
    start: Fraction,
) -> Vec<Vec<usize>> {
    let beat_of = |at: Fraction| beat_index(time, at - start) as i64;
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_beat = i64::MIN;
    for (i, ev) in events.iter().enumerate() {
        // The two notes of a tremolo are always joined, to each other only.
        let second = i > 0 && events[i - 1].tremolo_to_next.is_some();
        if second || (ev.tremolo_to_next.is_some() && i + 1 < events.len()) {
            if !second {
                if !current.is_empty() {
                    groups.push(std::mem::take(&mut current));
                }
                groups.push(vec![i, i + 1]);
            }
            current_beat = i64::MIN;
            continue;
        }
        let (value, _) = note_value(ev.written);
        let stem = stem_of(ev);
        let beamable = !ev.is_rest()
            && !ev.whole_bar
            && value < Fraction::new(1, 4)
            && stem != Some(StemDirection::None);
        let mode = ev.src.and_then(|s| s.beam);
        if !beamable || mode == Some(BeamMode::None) {
            if !current.is_empty() {
                groups.push(std::mem::take(&mut current));
            }
            groups.push(vec![i]);
            current_beat = i64::MIN;
            continue;
        }
        let b = beat_of(ev.at);
        let join = match mode {
            Some(BeamMode::Start) => false,
            Some(BeamMode::Middle) => !current.is_empty(),
            _ => !current.is_empty() && b == current_beat,
        };
        if !join && !current.is_empty() {
            groups.push(std::mem::take(&mut current));
        }
        if current.is_empty() {
            current_beat = b;
        }
        current.push(i);
    }
    if !current.is_empty() {
        groups.push(current);
    }
    groups
}

/// The way the stem of an event is told to go: by the user, or by the drum
/// map. Hands and feet in one chord share the stem of the hands.
fn stem_of(ev: &Ev<'_>) -> Option<StemDirection> {
    let own = ev.src.and_then(|s| s.stem);
    own.or_else(|| {
        let mut drums = ev.notes.iter().filter_map(|n| n.stem);
        let first = drums.next()?;
        Some(drums.fold(first, |a, b| {
            if b == StemDirection::Up || a == StemDirection::None {
                b
            } else {
                a
            }
        }))
    })
}

pub(crate) fn group_stem_up(
    events: &[&Ev<'_>],
    group: &[usize],
    multi: bool,
    voice: usize,
) -> bool {
    if multi {
        return voice.is_multiple_of(2);
    }
    if let Some(cue) = events[group[0]].cue {
        return cue.stems_up;
    }
    let told = |stem: &dyn Fn(&Ev<'_>) -> Option<StemDirection>| {
        group
            .iter()
            .filter_map(|&i| stem(events[i]))
            .filter(|dir| *dir != StemDirection::None)
            .collect::<Vec<_>>()
    };
    if let Some(dir) = told(&|ev| ev.src?.stem).first() {
        return *dir == StemDirection::Up;
    }
    // Drums under one beam: up when a hand plays any of them.
    let drums = told(&stem_of);
    if !drums.is_empty() {
        return drums.contains(&StemDirection::Up);
    }
    let mut far: i32 = 0;
    for &i in group {
        let ev = events[i];
        let positions: Vec<i32> = if ev.slash {
            vec![4]
        } else {
            ev.notes.iter().map(|n| n.pos).collect()
        };
        for p in positions {
            if (p - 4).abs() > far.abs() || ((p - 4).abs() == far.abs() && p - 4 > far) {
                far = p - 4;
            }
        }
    }
    far < 0
}

/// The cue notes that a rest stands under or over: the y they reach to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Beside {
    Under(f32),
    Over(f32),
}

/// Between cue notes and the rest beside them.
const REST_CLEARANCE: f32 = 0.4;

/// Draws a rest, or the rest of a whole bar.
pub(crate) fn draw_rest(out: &mut Out, ev: &Ev<'_>, x: f32, shape: Shape, among: Among) -> EvGeom {
    let (value, dots) = note_value(ev.written);
    // Two voices keep theirs apart, around the middle of the staff.
    let apart = match (among.multi, among.voice.is_multiple_of(2)) {
        (false, _) => 0.0,
        (true, true) => -2.0,
        (true, false) => 2.0,
    };
    // One beside cue notes is outside of them, on a line of the staff or on
    // one of its own.
    let half = value >= Fraction::new(1, 2) && value < Fraction::new(1, 1);
    let long = ev.whole_bar || value >= Fraction::new(1, 2) && value < Fraction::new(2, 1);
    let (above, below) = match (long, half) {
        (true, true) => (0.5, 0.0),
        (true, false) => (0.0, 0.5),
        _ => (1.5, 1.5),
    };
    let beside = among.beside.map(|side| match side {
        Beside::Under(y) => (y + REST_CLEARANCE + above).max(3.0).ceil(),
        Beside::Over(y) => (y - REST_CLEARANCE - below).min(1.0).floor(),
    });
    let center = beside.unwrap_or(shape.middle() * out.gap + apart);
    let hang = beside.unwrap_or(shape.whole_rest() * out.gap + apart);
    if long && beside.is_some_and(|y| !(0.0..=4.0).contains(&y)) {
        let width = m::REST_WHOLE.advance;
        out.line(x - 0.4, hang, x + width + 0.4, hang, LEDGER);
    }
    if ev.whole_bar {
        out.glyph(m::REST_WHOLE, x, hang);
        return EvGeom {
            line: among.line,
            x,
            head_w: m::REST_WHOLE.advance,
            top: hang,
            bottom: hang + 0.5,
            stem_up: among.up,
            stem_end: None,
            stem_from: hang,
            left: x,
            right: x + m::REST_WHOLE.advance,
            centered: false,
            is_rest: true,
        };
    }
    let (g, y) = match value {
        v if v >= Fraction::new(2, 1) => (m::REST_BREVE, center),
        v if v >= Fraction::new(1, 1) => (m::REST_WHOLE, hang),
        v if v >= Fraction::new(1, 2) => (m::REST_HALF, center),
        v if v >= Fraction::new(1, 4) => (m::REST_QUARTER, center),
        v if v >= Fraction::new(1, 8) => (m::REST_8TH, center),
        v if v >= Fraction::new(1, 16) => (m::REST_16TH, center),
        v if v >= Fraction::new(1, 32) => (m::REST_32ND, center),
        v if v >= Fraction::new(1, 64) => (m::REST_64TH, center),
        _ => (m::REST_128TH, center),
    };
    out.glyph(g, x, y);
    for d in 0..dots {
        out.glyph(
            m::AUGMENTATION_DOT,
            x + g.advance + 0.4 + d as f32 * 0.5,
            center - 0.5 * out.gap,
        );
    }
    EvGeom {
        line: among.line,
        x,
        head_w: g.advance,
        top: center - 1.0,
        bottom: center + 1.0,
        stem_up: among.up,
        stem_end: None,
        stem_from: center - 1.0,
        left: x,
        right: x
            + g.advance
            + if dots > 0 {
                0.4 + dots as f32 * 0.5
            } else {
                0.0
            },
        centered: false,
        is_rest: true,
    }
}

/// Draws one event: noteheads (or a rest), accidentals, ledger lines, dots,
/// and the stem with its flag when it is not beamed.
fn draw_event(out: &mut Out, ev: &Ev<'_>, x: f32, shape: Shape, among: Among) -> EvGeom {
    let Among {
        up, beamed, line, ..
    } = among;
    let seat = &ev.seat;
    // Grace notes first, to the left.
    let graces: f32 = ev.graces.iter().map(grace_width).sum();
    let mut gx = x + seat.heads_left() - graces;
    for grace in &ev.graces {
        draw_grace(out, grace, gx);
        gx += grace_width(grace);
    }

    let (value, dots) = note_value(ev.written);
    if ev.is_rest() {
        return draw_rest(out, ev, x, shape, among);
    }

    let slash = ev.slash;
    let head_w = if slash {
        head_glyph(Notehead::Slash, value).map_or(0.0, |g| g.advance)
    } else {
        heads_width(&ev.notes, value)
    };
    let positions: Vec<i32> = if slash {
        vec![4]
    } else {
        ev.notes.iter().map(|n| n.pos).collect()
    };
    let lowest = *positions.iter().min().unwrap_or(&4);
    let highest = *positions.iter().max().unwrap_or(&4);

    // Noteheads, from the one the stem starts at.
    let order: Vec<usize> = if up {
        (0..positions.len()).collect()
    } else {
        (0..positions.len()).rev().collect()
    };
    for &i in &order {
        let pos = positions[i];
        let head_shape = if slash {
            Notehead::Slash
        } else {
            ev.notes[i].head
        };
        let head = head_glyph(head_shape, value);
        let (hx, own_w) = (x + seat.heads[i].0, seat.heads[i].1 - seat.heads[i].0);
        if let Some(head) = head {
            out.glyph(head, hx, out.y_of(pos));
        }
        // Ledger lines.
        let (first, last) = (shape.bottom_pos(), shape.top_pos());
        for p in (pos..=first - 2).filter(|p| (p - first) % 2 == 0) {
            out.line(hx - 0.4, out.y_of(p), hx + own_w + 0.4, out.y_of(p), LEDGER);
        }
        for p in (last + 2..=pos).step_by(2) {
            out.line(hx - 0.4, out.y_of(p), hx + own_w + 0.4, out.y_of(p), LEDGER);
        }
        if slash {
            continue;
        }
        let note = ev.notes[i];
        if note.ghost {
            out.glyph(m::HEAD_PAREN_LEFT, hx - 0.4, out.y_of(pos));
            out.glyph(m::HEAD_PAREN_RIGHT, hx + own_w + 0.1, out.y_of(pos));
        }
        if let Some(src) = ev.src {
            out.heads.push(crate::out::Head {
                entry: out.entry,
                event: src.id.clone(),
                note: note.index,
                rect: crate::out::Rect::new(
                    hx,
                    hx + own_w,
                    out.y_of(pos) - 0.5,
                    out.y_of(pos) + 0.5,
                ),
            });
        }
        if let (Some((g, courtesy, _)), Some(ax)) = (seats::accidental(&note), seat.accidentals[i])
        {
            let (mut ax, y) = (x + ax, out.y_of(pos));
            if courtesy {
                let left = ax;
                ax += m::PAREN_LEFT.advance;
                out.glyph(m::PAREN_RIGHT, ax + g.advance, y);
                out.glyph(m::PAREN_LEFT, left, y);
            }
            out.glyph(g, ax, y);
        }
    }
    for d in 0..dots {
        for &row in &seat.dot_rows {
            let dx = seat.dots_x + d as f32 * 0.5;
            out.glyph(m::AUGMENTATION_DOT, x + dx, out.y_of(row));
        }
    }

    let top = out.y_of(highest);
    let bottom = out.y_of(lowest);
    let has_stem = value < Fraction::new(1, 1)
        && !(slash && value >= Fraction::new(1, 4))
        && stem_of(ev) != Some(StemDirection::None);
    let stem_from = {
        let at = if up { lowest } else { highest };
        let note = ev.notes.iter().find(|n| n.pos == at);
        out.y_of(at) + note.map_or(0.0, |n| stem_offset(n.head, up))
    };
    let mut stem_end = None;
    if has_stem && !beamed {
        let mut len = 3.5;
        let flags = flag_count(value);
        if flags > 1 {
            len += 0.75 * (flags - 1) as f32;
        }
        len = len.max(tremolo::stem_length(ev, flags));
        let (sx, mut to) = if up {
            (x + head_w - STEM / 2.0, top - len)
        } else {
            (x + STEM / 2.0, bottom + len)
        };
        // Stems reach the middle line from notes far outside the staff.
        let middle = out.middle();
        to = if up { to.min(middle) } else { to.max(middle) };
        out.line(sx, stem_from, sx, to, STEM);
        draw_flags(out, flags, up, sx, to);
        stem_end = Some(to);
    }
    if has_stem && beamed {
        // The beam sets where it ends.
        stem_end = Some(top);
    }
    EvGeom {
        line,
        x,
        head_w,
        top,
        bottom,
        stem_up: up,
        stem_end,
        stem_from,
        left: x + seat.left - graces,
        right: x + seat.right,
        centered: false,
        is_rest: false,
    }
}

/// Draws the flags at the end of a stem at `sx`.
pub(crate) fn draw_flags(out: &mut Out, flags: u32, up: bool, sx: f32, to: f32) {
    if flags == 0 {
        return;
    }
    let g = match (flags, up) {
        (1, true) => m::FLAG_8TH_UP,
        (1, false) => m::FLAG_8TH_DOWN,
        (2, true) => m::FLAG_16TH_UP,
        (2, false) => m::FLAG_16TH_DOWN,
        (3, true) => m::FLAG_32ND_UP,
        (3, false) => m::FLAG_32ND_DOWN,
        (4, true) => m::FLAG_64TH_UP,
        (4, false) => m::FLAG_64TH_DOWN,
        (_, true) => m::FLAG_128TH_UP,
        (_, false) => m::FLAG_128TH_DOWN,
    };
    out.glyph(g, sx - STEM / 2.0, to);
}

/// The notehead of a shape for a note value. `None` draws no notehead.
pub(crate) fn head_glyph(shape: Notehead, value: Fraction) -> Option<GlyphMetrics> {
    let [breve, whole, half, black] = match shape {
        Notehead::None => return None,
        Notehead::Normal | Notehead::Other(_) => [
            m::NOTEHEAD_BREVE,
            m::NOTEHEAD_WHOLE,
            m::NOTEHEAD_HALF,
            m::NOTEHEAD_BLACK,
        ],
        Notehead::Cross => [
            m::CROSS_BREVE,
            m::CROSS_WHOLE,
            m::CROSS_HALF,
            m::CROSS_BLACK,
        ],
        Notehead::CircleCross => [
            m::CIRCLE_CROSS_BREVE,
            m::CIRCLE_CROSS_WHOLE,
            m::CIRCLE_CROSS_HALF,
            m::CIRCLE_CROSS_BLACK,
        ],
        Notehead::Diamond => [
            m::DIAMOND_BREVE,
            m::DIAMOND_WHOLE,
            m::DIAMOND_HALF,
            m::DIAMOND_BLACK,
        ],
        Notehead::TriangleUp => [
            m::TRIANGLE_UP_BREVE,
            m::TRIANGLE_UP_WHOLE,
            m::TRIANGLE_UP_HALF,
            m::TRIANGLE_UP_BLACK,
        ],
        Notehead::TriangleDown => [
            m::TRIANGLE_DOWN_BREVE,
            m::TRIANGLE_DOWN_WHOLE,
            m::TRIANGLE_DOWN_HALF,
            m::TRIANGLE_DOWN_BLACK,
        ],
        Notehead::Square => [
            m::SQUARE_WHITE,
            m::SQUARE_WHITE,
            m::SQUARE_WHITE,
            m::SQUARE_BLACK,
        ],
        Notehead::Slash => [
            m::SLASH_WHOLE,
            m::SLASH_WHOLE,
            m::SLASH_HALF,
            m::SLASH_BLACK,
        ],
    };
    Some(match value {
        v if v >= Fraction::new(2, 1) => breve,
        v if v >= Fraction::new(1, 1) => whole,
        v if v >= Fraction::new(1, 2) => half,
        _ => black,
    })
}

/// The width of a chord's noteheads: that of its widest one.
pub(crate) fn heads_width(notes: &[DNote], value: Fraction) -> f32 {
    let width = |shape| head_glyph(shape, value).map(|g: GlyphMetrics| g.advance);
    notes
        .iter()
        .filter_map(|n| width(n.head))
        .reduce(f32::max)
        .or_else(|| width(Notehead::Normal))
        .unwrap_or_default()
}

/// How far from the middle of a notehead its stem starts, y down (from the
/// font's stem anchors).
fn stem_offset(shape: Notehead, up: bool) -> f32 {
    match (shape, up) {
        (Notehead::Cross, true) => -0.44,
        (Notehead::Cross, false) => 0.44,
        (Notehead::TriangleUp, _) => 0.5,
        (Notehead::TriangleDown, _) => -0.5,
        _ => 0.0,
    }
}

/// The notes of an event that `wanted` picks, with the side of their ties.
fn ties_of(
    ev: &Ev<'_>,
    wanted: impl Fn(&notare_model::Note) -> bool,
) -> Vec<(notare_model::Pitch, Option<notare_model::Placement>)> {
    let Some(src) = ev.src else { return Vec::new() };
    ev.notes
        .iter()
        .filter(|n| src.notes.get(n.index).is_some_and(&wanted))
        .map(|n| (n.pitch, src.notes[n.index].tie_side))
        .collect()
}

/// The beams or flags on the stem of event `i`.
fn drawn_beams(ev: &Ev<'_>, groups: &[Vec<usize>], i: usize) -> tremolo::Stem {
    tremolo::Stem {
        beams: flag_count(note_value(ev.written).0),
        flagged: groups.iter().any(|g| g.len() == 1 && g[0] == i),
    }
}

pub(crate) fn flag_count(value: Fraction) -> u32 {
    let mut n = 0;
    let mut v = Fraction::new(1, 8);
    while value <= v && n < 5 {
        n += 1;
        v = Fraction::new(1, v.den() * 2);
    }
    n
}

/// The size of a grace note.
const GRACE: f32 = 0.6;

/// The width a grace note takes, more when it has a 2nd.
pub(crate) fn grace_width(grace: &Ev<'_>) -> f32 {
    let positions: Vec<i32> = grace.notes.iter().map(|n| n.pos).collect();
    if seats::flipped(&positions, true).contains(&true) {
        1.3 + m::NOTEHEAD_BLACK.advance * GRACE
    } else {
        1.3
    }
}

fn draw_grace(out: &mut Out, grace: &Ev<'_>, x: f32) {
    const S: f32 = GRACE;
    let positions: Vec<i32> = grace.notes.iter().map(|n| n.pos).collect();
    let flipped = seats::flipped(&positions, true);
    for (note, flipped) in grace.notes.iter().zip(flipped) {
        let aside = if flipped {
            m::NOTEHEAD_BLACK.advance * S - 0.1
        } else {
            0.0
        };
        out.glyph_scaled(m::NOTEHEAD_BLACK, x + aside, out.y_of(note.pos), S);
    }
    let accidentals: Vec<_> = grace
        .notes
        .iter()
        .rev()
        .filter_map(|n| Some((n.pos, seats::accidental(n)?.0)))
        .collect();
    let sizes: Vec<_> = accidentals.iter().map(|a| (a.0, a.1.advance * S)).collect();
    for ((pos, g), ax) in accidentals.iter().zip(seats::stack(&sizes, x - 0.1)) {
        out.glyph_scaled(*g, ax, out.y_of(*pos), S);
    }
    if let Some(top) = grace.notes.iter().map(|n| n.pos).max() {
        let sx = x + m::NOTEHEAD_BLACK.advance * S - 0.04;
        let y0 = out.y_of(grace.notes.iter().map(|n| n.pos).min().unwrap_or(top));
        let y1 = out.y_of(top) - 2.5;
        out.line(sx, y0, sx, y1, 0.1);
        out.glyph_scaled(m::FLAG_8TH_UP, sx - 0.05, y1, S);
        if grace.src.and_then(|s| s.grace) == Some(notare_model::Grace::Acciaccatura) {
            out.line(sx - 0.5, y1 + 1.4, sx + 0.6, y1 + 0.6, 0.1);
        }
    }
}

fn draw_beams(
    out: &mut Out,
    events: &[&Ev<'_>],
    group: &[usize],
    drawn: &mut [Option<EvGeom>],
    up: bool,
) {
    let stem_x = EvGeom::stem_x;
    // A tremolo between two notes: the beams its value has, and the rest of
    // its strokes floating between the stems.
    let strokes = events[group[0]].tremolo_to_next.map(u32::from);
    let geoms: Vec<EvGeom> = group.iter().map(|&i| drawn[i].expect("drawn")).collect();
    let first = geoms[0];
    let last = geoms[geoms.len() - 1];
    let levels: Vec<u32> = group
        .iter()
        .map(|&i| {
            let flags = flag_count(note_value(events[i].written).0);
            if strokes.is_some() {
                flags
            } else {
                flags.max(1)
            }
        })
        .collect();
    let max_level = *levels.iter().max().unwrap_or(&1);
    let total = strokes.map_or(max_level, |s| s.max(max_level));
    let extra = 0.75 * (total - 1) as f32;
    let (x0, x1) = (stem_x(&first), stem_x(&last));
    let outer = |g: &EvGeom| if up { g.top } else { g.bottom };
    let mut y0 = if up {
        outer(&first) - 3.5 - extra
    } else {
        outer(&first) + 3.5 + extra
    };
    let mut y1 = if up {
        outer(&last) - 3.5 - extra
    } else {
        outer(&last) + 3.5 + extra
    };
    let span = (x1 - x0).max(0.01);
    let slope = ((y1 - y0) / span).clamp(-0.2, 0.2);
    y1 = y0 + slope * span;
    // Every stem at least 2.75 spaces (plus the extra beams).
    let mut shift: f32 = 0.0;
    for (g, &i) in geoms.iter().zip(group) {
        let min = (2.75 + extra).max(tremolo::stem_length(events[i], max_level));
        let by = y0 + slope * (stem_x(g) - x0);
        let need = if up {
            (outer(g) - min) - by
        } else {
            by - (outer(g) + min)
        };
        if need < 0.0 {
            shift = shift.max(-need);
        }
    }
    if up {
        y0 -= shift;
        y1 -= shift;
    } else {
        y0 += shift;
        y1 += shift;
    }
    // Keep beams near the middle line.
    let middle = out.middle();
    if up && y0.max(y1) > middle {
        let d = y0.max(y1) - middle;
        y0 -= d;
        y1 -= d;
    }
    if !up && y0.min(y1) < middle {
        let d = middle - y0.min(y1);
        y0 += d;
        y1 += d;
    }
    let beam_y = |x: f32| y0 + (y1 - y0) * ((x - x0) / span);

    for (k, &i) in group.iter().enumerate() {
        let g = &geoms[k];
        let sx = stem_x(g);
        let to = beam_y(sx);
        out.line(sx, g.stem_from, sx, to, STEM);
        if let Some(d) = drawn[i].as_mut() {
            d.stem_end = Some(to);
        }
    }
    let dir = if up { 1.0 } else { -1.0 };
    let quad = |out: &mut Out, xa: f32, xb: f32, level: u32| {
        let off = dir * BEAM_GAP * level as f32;
        let (ya, yb) = (beam_y(xa) + off, beam_y(xb) + off);
        out.quad([
            (xa, ya),
            (xb, yb),
            (xb, yb + dir * BEAM),
            (xa, ya + dir * BEAM),
        ]);
    };
    if strokes.is_none_or(|_| max_level > 0) {
        quad(out, x0 - STEM / 2.0, x1 + STEM / 2.0, 0);
    }
    let inset = (span * 0.2).min(0.7);
    for level in max_level..total {
        quad(out, x0 + inset, x1 - inset, level);
    }
    for level in 2..=max_level {
        let mut k = 0;
        while k < group.len() {
            if levels[k] < level {
                k += 1;
                continue;
            }
            let start = k;
            while k + 1 < group.len() && levels[k + 1] >= level {
                k += 1;
            }
            let (xa, xb) = (stem_x(&geoms[start]), stem_x(&geoms[k]));
            if start == k {
                let hook = 1.1;
                if k + 1 == group.len() {
                    quad(out, xa - hook, xa, level - 1)
                } else {
                    quad(out, xa, xa + hook, level - 1)
                }
            } else {
                quad(out, xa - STEM / 2.0, xb + STEM / 2.0, level - 1);
            }
            k += 1;
        }
    }
}

/// Articulations, fermatas, breath marks and caesuras.
fn draw_after(out: &mut Out, ev: &Ev<'_>, g: &EvGeom) {
    let Some(src) = ev.src else { return };
    let center = g.x + g.head_w / 2.0;
    let mut above = g.top.min(0.0) - 1.0;
    let mut near_above = (g.top - 1.0).min(if g.stem_up {
        g.stem_end.unwrap_or(g.top) - 0.8
    } else {
        g.top - 1.0
    });
    let mut near_below = g.bottom + 1.0;
    if !g.stem_up {
        near_below = near_below.max(g.stem_end.unwrap_or(g.bottom) + 0.8);
    }
    for art in &src.articulations {
        let (ga, gb) = match art {
            Articulation::Staccato => (m::STACCATO_ABOVE, m::STACCATO_BELOW),
            Articulation::Staccatissimo => (m::STACCATISSIMO_ABOVE, m::STACCATISSIMO_BELOW),
            Articulation::Accent => (m::ACCENT_ABOVE, m::ACCENT_BELOW),
            Articulation::Tenuto => (m::TENUTO_ABOVE, m::TENUTO_BELOW),
            Articulation::Marcato => (m::MARCATO_ABOVE, m::MARCATO_BELOW),
            Articulation::Fermata => {
                let y = above.min(-0.8);
                out.glyph(m::FERMATA_ABOVE, center - m::FERMATA_ABOVE.advance / 2.0, y);
                above = y - 2.0;
                continue;
            }
            Articulation::BreathMark => {
                out.glyph(m::BREATH_MARK, g.x + g.head_w + 0.9, -0.5);
                continue;
            }
            Articulation::Caesura => {
                out.glyph(m::CAESURA, g.x + g.head_w + 0.9, 0.0);
                continue;
            }
            Articulation::Stress => (m::STRESS_ABOVE, m::STRESS_BELOW),
            Articulation::Unstress => (m::UNSTRESS_ABOVE, m::UNSTRESS_BELOW),
            // Drawn by `marks::beside`, or not known.
            _ => continue,
        };
        if put_above_for(art, g) {
            // Keep marks out of staff lines: sit them in a space.
            let y = snap_space(near_above, true, out.gap);
            out.glyph(ga, center - ga.advance / 2.0, y);
            near_above = y - 1.0;
        } else {
            let y = snap_space(near_below, false, out.gap);
            out.glyph(gb, center - gb.advance / 2.0, y);
            near_below = y + 1.0;
        }
    }
}

fn put_above_for(art: &Articulation, g: &EvGeom) -> bool {
    if *art == Articulation::Marcato {
        return true;
    }
    if g.stem_end.is_some() {
        !g.stem_up
    } else {
        true
    }
}

/// The middle of the space at `y`, on a staff with its lines `gap` apart.
fn snap_space(y: f32, up: bool, gap: f32) -> f32 {
    if (0.0..=4.0 * gap).contains(&y) {
        let s = ((y / gap - 0.5).round() + 0.5) * gap;
        if up { s.min(y) } else { s.max(y) }
    } else {
        y
    }
}

/// A tuplet bracket and number, placed once slurs are known so that it can
/// sit outside them.
#[derive(Debug, Clone)]
pub(crate) struct TupletMark {
    pub line: usize,
    pub x0: f32,
    pub x1: f32,
    /// y of the bracket line.
    pub y: f32,
    /// Above the staff.
    pub up: bool,
    pub bracket: bool,
    pub number: Vec<GlyphMetrics>,
}

impl TupletMark {
    /// Draws the bracket and number.
    pub fn draw(&self, out: &mut Out) {
        let (x0, x1, y, up) = (self.x0, self.x1, self.y, self.up);
        let number = &self.number;
        let width: f32 = number.iter().map(|g| g.advance).sum();
        let mid = (x0 + x1) / 2.0;
        let ny = y + 0.6;
        if self.bracket {
            let hook = if up { 0.6 } else { -0.6 };
            let (l, r) = (mid - width / 2.0 - 0.3, mid + width / 2.0 + 0.3);
            out.line(x0, y + hook, x0, y, THIN);
            out.line(x0, y, if number.is_empty() { x1 } else { l }, y, THIN);
            if !number.is_empty() {
                out.line(r, y, x1, y, THIN);
            }
            out.line(x1, y, x1, y + hook, THIN);
        }
        let mut nx = mid - width / 2.0;
        for &g in number {
            out.glyph(g, nx, ny);
            nx += g.advance;
        }
    }
}

/// Places the tuplets of one voice, on a staff with its lines `gap` apart.
fn place_tuplets<'a>(
    marks: &mut Vec<TupletMark>,
    line: usize,
    gap: f32,
    tuplets: impl Iterator<Item = &'a notare_model::Tuplet>,
    events: &[&Ev<'_>],
    drawn: &[Option<EvGeom>],
) {
    for tuplet in tuplets {
        let idx = |id: &str| {
            events
                .iter()
                .position(|e| e.src.is_some_and(|s| s.id == id))
        };
        let (Some(a), Some(b)) = (idx(&tuplet.from), idx(&tuplet.to)) else {
            continue;
        };
        let (ga, gb) = (drawn[a].expect("drawn"), drawn[b].expect("drawn"));
        let up = ga.stem_up;
        let all_beamed = (a..=b).all(|i| drawn[i].is_some_and(|g| g.stem_end.is_some()))
            && (a..=b).all(|i| note_value(events[i].written).0 < Fraction::new(1, 4));
        let bracket = match tuplet.bracket.unwrap_or_default() {
            notare_model::TupletBracket::Show => true,
            notare_model::TupletBracket::Hide => false,
            _ => !all_beamed,
        };
        let (x0, x1) = (ga.x - 0.2, gb.x + gb.head_w + 0.2);
        let edge = |g: &EvGeom| {
            let stem = g.stem_end.unwrap_or(if up { g.top } else { g.bottom });
            if up {
                stem.min(g.top) - 1.2
            } else {
                stem.max(g.bottom) + 1.2
            }
        };
        let mut y = if up {
            edge(&ga).min(edge(&gb)).min(-1.2)
        } else {
            edge(&ga).max(edge(&gb)).max(4.0 * gap + 1.2)
        };
        for g in drawn[a..=b].iter().flatten() {
            {
                y = if up { y.min(edge(g)) } else { y.max(edge(g)) };
            }
        }
        let number = match tuplet.number.unwrap_or_default() {
            notare_model::TupletNumber::None => Vec::new(),
            notare_model::TupletNumber::Ratio => {
                let mut d = digits(tuplet.ratio[0]);
                d.push(m::TUPLET_COLON);
                d.extend(digits(tuplet.ratio[1]));
                d
            }
            _ => digits(tuplet.ratio[0]),
        };
        marks.push(TupletMark {
            line,
            x0,
            x1,
            y,
            up,
            bracket,
            number,
        });
    }
}

fn digits(n: u32) -> Vec<GlyphMetrics> {
    n.to_string()
        .bytes()
        .map(|d| tuplet_digit(u32::from(d - b'0')))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prepare::DNote;

    fn eighth(at: Fraction, dur: Fraction) -> Ev<'static> {
        Ev {
            at,
            dur,
            written: Fraction::new(1, 8),
            voice: 0,
            src: None,
            whole_bar: false,
            slash: false,
            notes: vec![DNote {
                pitch: notare_model::Pitch {
                    step: notare_model::Step::C,
                    alter: 0,
                    octave: 5,
                },
                pos: 7,
                accidental: None,
                tie: false,
                index: 0,
                head: Notehead::Normal,
                ghost: false,
                stem: None,
                fret: None,
            }],
            graces: Vec::new(),
            tremolo_to_next: None,
            cue: None,
            under_cue: None,
            seat: seats::Seat::default(),
        }
    }

    /// After an eighth pick-up the bar starts at 1/8, so a triplet on beat 2
    /// sits at 3/8, 11/24 and 13/24 in section time. It is one beat of the
    /// bar and keeps one beam.
    #[test]
    fn beats_count_from_the_bar_start() {
        let third = Fraction::new(1, 12);
        let evs = [
            eighth(Fraction::new(3, 8), third),
            eighth(Fraction::new(11, 24), third),
            eighth(Fraction::new(13, 24), third),
        ];
        let refs: Vec<&Ev<'_>> = evs.iter().collect();
        let time = TimeSignature::new(4, 4);
        assert_eq!(
            beam_groups(&refs, time, Fraction::new(1, 8)),
            vec![vec![0, 1, 2]]
        );
    }
}
