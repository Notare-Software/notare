//! Placing marks above and below a staff, following the layout rules in
//! `docs/layout-rules.md`.
//!
//! Every mark kind is a row. A row is drawn at baseline 0, then moved out
//! from the staff until each of its boxes clears the ink already there (the
//! skyline) by the row's padding, so the row stays level and never touches
//! anything placed before it. Rows are placed nearest the staff first, in the
//! order of the rules' tables, so the result never depends on drawing order.

use crate::out::{MarkKind, Out, Rect};

/// Padding between a row and the skyline it is placed on, in staff spaces
/// (the vertical tables in `docs/layout-rules.md`).
pub(crate) mod pad {
    /// Articulations, tuplets, fermatas, ornaments and technique text.
    pub const NOTE: f32 = 0.5;
    /// Ottava, trill, rit. and accel. lines.
    pub const SPAN: f32 = 0.6;
    /// Lyrics.
    pub const LYRICS: f32 = 1.0;
    /// Dynamics, hairpins and expression text.
    pub const DYNAMICS: f32 = 0.8;
    /// Pedal marks and lines.
    pub const PEDAL: f32 = 0.8;
    /// Chord Symbols.
    pub const CHORDS: f32 = 1.0;
    /// Tempo marks, Rehearsal Marks and system text.
    pub const SYSTEM: f32 = 1.0;
    /// Section names.
    pub const SECTION: f32 = 0.8;
}

/// Extra width searched on each side of a box when finding the skyline under
/// it, so marks do not sit corner to corner with ink beside them.
const SIDE: f32 = 0.2;

/// One row of marks under construction, drawn at baseline 0. A mark that
/// would overlap one already in the row goes to a further row, placed just
/// outside it, so overlap never stands (the last resort in the rules).
#[derive(Default)]
pub(crate) struct Row {
    rows: Vec<Out>,
}

impl Row {
    /// Draws one mark and returns its box (at baseline 0), or `None` if it
    /// drew nothing.
    pub fn add(&mut self, kind: MarkKind, draw: impl FnOnce(&mut Out)) -> Option<Rect> {
        let mut tmp = Out::default();
        draw(&mut tmp);
        let rect = tmp.ink.iter().copied().reduce(|a, b| a.union(&b))?;
        let free = |row: &Out| {
            !row.marks
                .iter()
                .any(|m| m.rect.x0 < rect.x1 && rect.x0 < m.rect.x1)
        };
        let i = self.rows.iter().position(free).unwrap_or(self.rows.len());
        if i == self.rows.len() {
            self.rows.push(Out::default());
        }
        let parts = tmp.ink.clone();
        tmp.mark(kind, rect, parts);
        tmp.append_to(&mut self.rows[i], 0.0, 0.0);
        Some(rect)
    }

    /// Draws ink that belongs to the row but is not a mark of its own:
    /// lyric hyphens and extender lines, which may cross bar lines.
    pub fn add_part(&mut self, draw: impl FnOnce(&mut Out)) {
        if self.rows.is_empty() {
            self.rows.push(Out::default());
        }
        draw(&mut self.rows[0]);
    }

    /// Places the row below the staff.
    pub fn below(self, out: &mut Out, pad: f32) {
        for row in self.rows {
            let y = row
                .ink
                .iter()
                .map(|r| {
                    let floor = out
                        .bottom_in(r.x0 - SIDE, r.x1 + SIDE)
                        .unwrap_or(4.0)
                        .max(4.0);
                    floor + pad - r.y0
                })
                .reduce(f32::max);
            if let Some(y) = y {
                row.append_to(out, 0.0, y);
            }
        }
    }

    /// Places the row above the staff. Returns the top of what it placed.
    pub fn above(self, out: &mut Out, pad: f32) -> Option<f32> {
        self.above_limit(out, pad, None)
    }

    /// Places the row above the staff and above `limit` (a y) everywhere,
    /// so an outer row stays outside the whole of an inner one. Returns the
    /// top of what it placed.
    pub fn above_limit(self, out: &mut Out, pad: f32, limit: Option<f32>) -> Option<f32> {
        let mut top: Option<f32> = None;
        for row in self.rows {
            let y = row
                .ink
                .iter()
                .map(|r| {
                    let ceiling = out
                        .top_in(r.x0 - SIDE, r.x1 + SIDE)
                        .unwrap_or(0.0)
                        .min(0.0)
                        .min(limit.unwrap_or(0.0));
                    ceiling - pad - r.y1
                })
                .reduce(f32::min);
            if let Some(y) = y {
                let t = row.ink.iter().map(|r| r.y0 + y).reduce(f32::min);
                top = top.into_iter().chain(t).reduce(f32::min);
                row.append_to(out, 0.0, y);
            }
        }
        top
    }
}
