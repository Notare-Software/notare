//! Tremolos: strokes across a stem, buzz rolls, and strokes between two notes.

use crate::engrave::{BEAM, BEAM_GAP, EvGeom};
use crate::metrics::{self as m, GlyphMetrics};
use crate::out::Out;
use crate::prepare::Ev;

/// What else is on a stem.
#[derive(Clone, Copy)]
pub(crate) struct Stem {
    /// The number of beams or flags its value has.
    pub beams: u32,
    /// They are flags.
    pub flagged: bool,
}

fn glyph(strokes: u8, buzz: bool) -> GlyphMetrics {
    match strokes {
        _ if buzz => m::BUZZ_ROLL,
        1 => m::TREMOLO_1,
        2 => m::TREMOLO_2,
        3 => m::TREMOLO_3,
        4 => m::TREMOLO_4,
        _ => m::TREMOLO_5,
    }
}

/// How long a stem has to be for its strokes to fit between the notehead and
/// the beams. Zero without a tremolo.
pub(crate) fn stem_length(ev: &Ev<'_>, beams: u32) -> f32 {
    let Some((strokes, buzz)) = ev.own_tremolo() else {
        return 0.0;
    };
    let g = glyph(strokes, buzz);
    0.8 + (g.ne.1 - g.sw.1) + BEAM_GAP * beams as f32 + if beams > 0 { 0.3 } else { 0.0 }
}

/// Draws the strokes of a tremolo on one note: across its stem, or outside a
/// note without one.
pub(crate) fn on_stem(out: &mut Out, ev: &Ev<'_>, g: &EvGeom, stem: Stem) {
    let Some((strokes, buzz)) = ev.own_tremolo().filter(|_| !g.is_rest) else {
        return;
    };
    let glyph = glyph(strokes, buzz);
    let half = (glyph.ne.1 - glyph.sw.1) / 2.0;
    let dir = if g.stem_up { -1.0 } else { 1.0 };
    let head = if g.stem_up { g.top } else { g.bottom };
    let near = head + dir * 0.6;
    let (x, y) = match g.stem_end {
        Some(end) => {
            // Flags reach further down the stem than beams.
            let used = BEAM_GAP * stem.beams as f32
                + if stem.flagged && stem.beams > 0 {
                    0.3
                } else {
                    0.0
                };
            let far = end - dir * used;
            let middle = (near + far) / 2.0;
            // Never on the notehead.
            let first = near + dir * half;
            let y = if g.stem_up {
                middle.min(first)
            } else {
                middle.max(first)
            };
            (g.stem_x(), y)
        }
        None => (g.x + g.head_w / 2.0, near + dir * (half + 0.2)),
    };
    out.glyph(glyph, x, y);
}

/// Draws the strokes between two notes without stems.
pub(crate) fn between_heads(out: &mut Out, drawn: &[Option<EvGeom>], group: &[usize], strokes: u8) {
    let (Some(a), Some(b)) = (drawn[group[0]], drawn[group[1]]) else {
        return;
    };
    let (x0, x1) = (a.right + 0.4, b.left - 0.4);
    if x1 <= x0 {
        return;
    }
    let (ya, yb) = ((a.top + a.bottom) / 2.0, (b.top + b.bottom) / 2.0);
    let middle = (ya + yb) / 2.0;
    let rise = (yb - ya).clamp(-1.0, 1.0) / 2.0;
    let height = BEAM_GAP * f32::from(strokes - 1) + BEAM;
    for k in 0..strokes {
        let y = middle - height / 2.0 + BEAM_GAP * f32::from(k);
        out.quad([
            (x0, y - rise),
            (x1, y + rise),
            (x1, y + rise + BEAM),
            (x0, y - rise + BEAM),
        ]);
    }
}
