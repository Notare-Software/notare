//! Checks a layout against the collision rules in `docs/layout-rules.md`:
//! no two marks overlap, no mark overlaps the music, and lyrics, dynamics,
//! expression text and Chord Symbols keep 0.5 staff spaces clear of bar
//! lines (rule H4).

use crate::out::{Mark, Out, Rect};

/// Bar line clearance in staff spaces (rule H4), less a rounding margin.
const BARLINE_CLEARANCE: f32 = 0.5 - 0.02;

/// One staff on one line, in display list coordinates.
#[derive(Debug, Clone)]
pub(crate) struct StaffCheck {
    pub marks: Vec<Mark>,
    pub barlines: Vec<(f32, f32)>,
    /// Notes, stems, beams, staff lines, ties and slurs.
    pub music: Vec<Rect>,
}

impl StaffCheck {
    /// The staff in `out`, whose first `music` ink boxes are its music,
    /// moved down to `top`.
    pub fn new(out: &Out, music: usize, top: f32) -> StaffCheck {
        StaffCheck {
            marks: out.marks.iter().map(|m| m.shifted(0.0, top)).collect(),
            barlines: out.barlines.clone(),
            music: out.ink[..music]
                .iter()
                .map(|r| r.shifted(0.0, top))
                .collect(),
        }
    }
}

/// Every broken rule, one line each.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn problems(staves: &[StaffCheck]) -> Vec<String> {
    let mut found = Vec::new();
    let all: Vec<&Mark> = staves.iter().flat_map(|s| &s.marks).collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            if a.parts.iter().any(|p| b.touches(p)) {
                found.push(format!(
                    "{:?} {:?} overlaps {:?} {:?}",
                    a.kind, a.rect, b.kind, b.rect
                ));
            }
        }
    }
    for staff in staves {
        for m in &staff.marks {
            if let Some(r) = staff.music.iter().find(|r| m.touches(r)) {
                found.push(format!(
                    "{:?} {:?} overlaps the music at {r:?}",
                    m.kind, m.rect
                ));
            }
            if !m.kind.keeps_off_barlines() {
                continue;
            }
            for &(x0, x1) in &staff.barlines {
                if m.rect.x0 < x1 + BARLINE_CLEARANCE && m.rect.x1 > x0 - BARLINE_CLEARANCE {
                    found.push(format!(
                        "{:?} {:?} is within 0.5 sp of the bar line at {x0:.2}",
                        m.kind, m.rect
                    ));
                }
            }
        }
    }
    found
}
