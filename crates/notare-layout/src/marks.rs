//! Marks beside and above one note: arpeggio signs, scoops and falls, and the
//! playing marks that always go above.

use notare_model::{ArpeggioKind, Articulation};

use crate::display::PathOp;
use crate::engrave::EvGeom;
use crate::metrics as m;
use crate::out::Out;
use crate::prepare::{ARPEGGIO_ROOM, Ev, SIDE_MARK_ROOM};

/// Draws what stands beside a note, from the inside out, and the marks that
/// always go above it.
pub(crate) fn beside(out: &mut Out, ev: &Ev<'_>, g: &EvGeom) {
    let Some(src) = ev.src else { return };
    if !g.is_rest {
        let (before, after) = ev.side_marks();
        let mut left = g.left;
        if let Some(arpeggio) = &src.arpeggio {
            // One that goes on to another staff is drawn with the lines.
            if arpeggio.to_staff.is_none() {
                draw_arpeggio(out, arpeggio.kind, left, g.top, g.bottom);
            }
            left -= ARPEGGIO_ROOM;
        }
        for mark in before {
            let glyph = if mark == Articulation::Scoop {
                m::SCOOP
            } else {
                m::PLOP
            };
            out.glyph(glyph, left - glyph.advance - 0.1, g.top);
            left -= SIDE_MARK_ROOM;
        }
        let mut right = g.right;
        for mark in after {
            let glyph = if mark == Articulation::Fall {
                m::FALL
            } else {
                m::DOIT
            };
            out.glyph(glyph, right + 0.15, g.top);
            right += SIDE_MARK_ROOM;
        }
    }
    let center = g.x + g.head_w / 2.0;
    for mark in &src.articulations {
        let glyph = match mark {
            Articulation::UpBow => m::UP_BOW,
            Articulation::DownBow => m::DOWN_BOW,
            Articulation::Open => m::MUTE_OPEN,
            Articulation::Stopped => m::MUTE_CLOSED,
            Articulation::Harmonic => m::HARMONIC,
            Articulation::SnapPizzicato => m::SNAP_PIZZICATO,
            _ => continue,
        };
        // Clear of the staff, the stem and the marks already there.
        let x = center - glyph.advance / 2.0;
        let top = out.top_in(x, x + glyph.advance).unwrap_or(0.0).min(0.0);
        out.glyph(glyph, x, top - 0.4 + glyph.sw.1);
    }
}

/// Draws an arpeggio sign left of `left`, along the notes from `top` to
/// `bottom`.
pub(crate) fn draw_arpeggio(out: &mut Out, kind: ArpeggioKind, left: f32, top: f32, bottom: f32) {
    let x = left - 0.6;
    let (y0, y1) = (top - 0.6, bottom + 0.6);
    if kind == ArpeggioKind::Bracket {
        out.line(x, y0, x, y1, 0.16);
        out.line(x, y0, x + 0.4, y0, 0.16);
        out.line(x, y1, x + 0.4, y1, 0.16);
        return;
    }
    const WAVE: f32 = 0.5;
    const SWING: f32 = 0.35;
    let waves = ((y1 - y0) / WAVE).round().max(2.0) as usize;
    let step = (y1 - y0) / waves as f32;
    let mut ops = vec![PathOp::MoveTo { x, y: y0 }];
    for k in 0..waves {
        let y = y0 + step * k as f32;
        let side = if k % 2 == 0 { SWING } else { -SWING };
        ops.push(PathOp::CubicTo {
            x1: x + side,
            y1: y + step * 0.3,
            x2: x + side,
            y2: y + step * 0.7,
            x,
            y: y + step,
        });
    }
    out.path(ops, false, 0.2);
    let tip = match kind {
        ArpeggioKind::Up => Some((y0, -1.0)),
        ArpeggioKind::Down => Some((y1, 1.0)),
        _ => None,
    };
    if let Some((y, dir)) = tip {
        out.path(
            vec![
                PathOp::MoveTo { x: x - 0.4, y },
                PathOp::LineTo { x: x + 0.4, y },
                PathOp::LineTo {
                    x,
                    y: y + dir * 0.9,
                },
                PathOp::Close,
            ],
            true,
            0.0,
        );
    }
}
