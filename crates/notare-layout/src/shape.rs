//! The lines of a staff: how many there are and where. Most staves have five,
//! a tab staff has one for each string, and a percussion staff can have fewer.

use notare_model::{StaffType, Tuning};

use crate::engrave::STAFF_LINE;
use crate::out::Out;
use crate::prepare::StaffRef;

/// The distance between the strings of a tab staff.
pub(crate) const STRING_GAP: f32 = 1.5;
/// The strings of a tab staff that does not say what they are.
const GUITAR_STRINGS: usize = 6;

/// The lines of one staff. Everything is measured from the top line of a
/// staff of five; fewer lines are in the middle of that space, so that rests
/// and time signatures stand on them as usual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shape {
    lines: usize,
    tab: bool,
}

impl StaffRef<'_> {
    /// The tuning of a fretted instrument's staff.
    pub fn tuning(&self) -> Option<&Tuning> {
        let own = self.staff.tuning.as_ref();
        own.or_else(|| self.followed()?.tuning.as_ref())
    }

    /// The lines of the staff.
    pub fn shape(&self) -> Shape {
        let lines = self.staff.lines.map(usize::from);
        match self.staff.staff_type {
            StaffType::Tab => Shape {
                lines: self
                    .tuning()
                    .map(|t| t.strings.len())
                    .or(lines)
                    .unwrap_or(GUITAR_STRINGS)
                    .max(1),
                tab: true,
            },
            StaffType::Percussion => Shape {
                lines: lines.unwrap_or(5).max(1),
                tab: false,
            },
            // Pitches need the five lines of their clef.
            _ => Shape {
                lines: 5,
                tab: false,
            },
        }
    }
}

impl Shape {
    fn gap(self) -> f32 {
        if self.tab { STRING_GAP } else { 1.0 }
    }

    /// The height of the lines.
    fn span(self) -> f32 {
        (self.lines - 1) as f32 * self.gap()
    }

    /// y of the top line.
    fn top(self) -> f32 {
        if self.tab {
            0.0
        } else {
            2.0 - self.span() / 2.0
        }
    }

    /// y of a line, from 0 for the top one.
    pub fn line(self, i: usize) -> f32 {
        self.top() + i as f32 * self.gap()
    }

    /// The number of lines.
    pub fn lines(self) -> usize {
        self.lines
    }

    /// The room the staff takes, from y 0: that of five lines, or more.
    pub fn height(self) -> f32 {
        if self.tab {
            self.span().max(1.0)
        } else {
            self.span().max(4.0)
        }
    }

    /// The staff position of the bottom line, in half spaces above that of a
    /// staff of five lines.
    pub fn bottom_pos(self) -> i32 {
        5 - self.lines as i32
    }

    /// The staff position of the top line.
    pub fn top_pos(self) -> i32 {
        self.bottom_pos() + 2 * (self.lines as i32 - 1)
    }

    /// y of the middle of the staff.
    pub fn middle(self) -> f32 {
        self.top() + self.span() / 2.0
    }

    /// y of the line a whole rest hangs from: the second from the top, or the
    /// top one of a small staff.
    pub fn whole_rest(self) -> f32 {
        let line = if self.tab {
            (self.lines - 1) / 2
        } else {
            usize::from(self.lines > 3)
        };
        self.line(line)
    }

    /// y of the upper end of the barlines. They reach past a single line.
    pub fn barline_top(self) -> f32 {
        self.top() - if self.lines == 1 { 1.0 } else { 0.0 }
    }

    /// y of the lower end of the barlines.
    pub fn barline_bottom(self) -> f32 {
        self.top() + self.span() + if self.lines == 1 { 1.0 } else { 0.0 }
    }

    /// Draws the staff lines from `left` to `right`, leaving out the `gaps`:
    /// (line, from, to).
    pub fn draw(self, out: &mut Out, left: f32, right: f32, gaps: &[(usize, f32, f32)]) {
        for i in 0..self.lines {
            let y = self.line(i);
            let mut own: Vec<_> = gaps.iter().filter(|g| g.0 == i).collect();
            own.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut x = left;
            for &&(_, from, to) in &own {
                if from > x {
                    out.line(x, y, from, y, STAFF_LINE);
                }
                x = x.max(to);
            }
            if right > x {
                out.line(x, y, right, y, STAFF_LINE);
            }
        }
    }
}
