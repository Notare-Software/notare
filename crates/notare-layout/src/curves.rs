//! Ties and slurs.

use notare_model::LineKind;
use std::collections::HashMap;

use crate::draw::Engraver;
use crate::engrave::{EvGeom, GeomMap, LinePlan, Seq, Tied};
use crate::out::{Out, Rect, arc_points};

/// A drawn slur segment: points along its outer edge, for placing tuplets.
pub(crate) struct SlurCurve {
    pub(crate) line: usize,
    pub(crate) above: bool,
    pub(crate) points: Vec<(f32, f32)>,
}

/// The edges a tie of `note` keeps clear of: those of its notehead, and of the
/// other note of a 2nd on the side the tie is on.
fn tie_edges(seq: &Seq, note: &Tied, below: bool) -> (f32, f32) {
    let side = if below { 1.0 } else { -1.0 };
    seq.pitches
        .iter()
        .filter(|p| (0.0..0.6).contains(&((p.y - note.y) * side)))
        .fold((note.left, note.right), |(l, r), p| {
            (l.min(p.left), r.max(p.right))
        })
}

impl Engraver<'_, '_> {
    pub(crate) fn ties(
        &self,
        outs: &mut [Vec<Out>],
        lines: &[LinePlan],
        s: usize,
        seqs: &[Vec<Seq>; 4],
    ) {
        for (v, voice) in seqs.iter().enumerate() {
            for (i, a) in voice.iter().enumerate() {
                let next = voice.get(i + 1);
                let rings = a.ringing.iter().map(|r| (r, true));
                for ((pitch, side), rings) in a.tied.iter().map(|t| (t, false)).chain(rings) {
                    let Some(&from) = a.pitches.iter().find(|p| p.pitch == *pitch) else {
                        continue;
                    };
                    let y = from.y;
                    let joins = |b: &&Seq| !rings && b.pitches.iter().any(|p| p.pitch == *pitch);
                    let next = next.filter(joins);
                    let shared = a.shares_staff || next.is_some_and(|b| b.shares_staff);
                    let below = match side {
                        Some(notare_model::Placement::Above) => false,
                        Some(notare_model::Placement::Below) => true,
                        // Voices on one staff keep theirs outside, on the
                        // side of their stems.
                        None if shared => !v.is_multiple_of(2),
                        None => {
                            a.geom.stem_up && a.geom.stem_end.is_some()
                                || a.geom.stem_end.is_none() && y > outs[a.geom.line][s].middle()
                        }
                    };
                    let dy: f32 = if below { 0.6 } else { -0.6 };
                    let h = if below { 0.9 } else { -0.9 };
                    // After a dot in the space it goes through.
                    let dotted = a
                        .dots
                        .iter()
                        .any(|d| (0.2..1.2).contains(&((d - y) * dy.signum())));
                    let edge = tie_edges(a, &from, below).1;
                    let x1 = if dotted { edge.max(a.geom.right) } else { edge } + 0.15;
                    let end = |b: &Seq| {
                        let to = b.pitches.iter().find(|p| p.pitch == *pitch);
                        to.map_or(b.geom.x, |to| tie_edges(b, to, below).0) - 0.15
                    };
                    match next {
                        Some(b) if b.geom.line == a.geom.line => {
                            let x2 = end(b);
                            outs[a.geom.line][s].arc(x1, y + dy, x2.max(x1 + 0.8), y + dy, h, 0.18);
                        }
                        Some(b) => {
                            let la = &lines[a.geom.line];
                            outs[a.geom.line][s].arc(x1, y + dy, la.right - 0.3, y + dy, h, 0.18);
                            let lb = &lines[b.geom.line];
                            let start = lb.left + lb.header - 0.6;
                            outs[b.geom.line][s].arc(start, y + dy, end(b), y + dy, h, 0.18);
                        }
                        None => {
                            outs[a.geom.line][s].arc(x1, y + dy, x1 + 1.8, y + dy, h, 0.18);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn slurs(
        &self,
        outs: &mut [Vec<Out>],
        lines: &[LinePlan],
        s: usize,
        geoms: &GeomMap,
    ) -> Vec<SlurCurve> {
        let mut curves = Vec::new();
        // The highest and lowest ink over each notehead, staff lines aside.
        // Notes of two voices at the same place share one record that covers
        // both.
        let mut extents: HashMap<(usize, u32), (f32, f32)> = HashMap::new();
        for g in geoms.values() {
            let ink = &outs[g.line][s];
            let (x0, x1) = (g.x + 0.05, g.x + g.head_w - 0.05);
            let top = notes_top(ink, x0, x1).unwrap_or(g.top).min(g.top);
            let bottom = notes_bottom(ink, x0, x1).unwrap_or(g.bottom).max(g.bottom);
            extents
                .entry((g.line, g.x.to_bits()))
                .and_modify(|(t, b)| (*t, *b) = (t.min(top), b.max(bottom)))
                .or_insert((top, bottom));
        }
        for (entry, performed) in self.order.iter().enumerate() {
            for line in &performed.section.lines {
                if line.kind() != Some(LineKind::Slur) {
                    continue;
                }
                let (Some(&a), Some(&b)) = (
                    geoms.get(&(entry, line.from.clone())),
                    geoms.get(&(entry, line.to.clone())),
                ) else {
                    continue;
                };
                // One that comes from the section before, or goes on into the
                // next, runs from or to the barline there.
                let at_barline = |g: EvGeom, (line, x): (usize, f32)| EvGeom {
                    line,
                    x,
                    head_w: 0.0,
                    stem_end: None,
                    ..g
                };
                let a = match self.entry_start(lines, entry) {
                    Some(start) if line.from_previous => at_barline(b, start),
                    _ => a,
                };
                let b = match self.entry_end(lines, entry) {
                    Some(end) if line.into_next => at_barline(a, end),
                    _ => b,
                };
                let (a, b) = (&a, &b);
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
                            let points = arc_points(x1, y1, x2, y2, sign * h);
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
