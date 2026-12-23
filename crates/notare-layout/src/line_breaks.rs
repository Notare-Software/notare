//! Breaking the song into lines and placing the bars on each one.

use notare_model::Fraction;

use crate::draw::Engraver;
use crate::engrave::LinePlan;
use crate::prepare::BarPlan;
use crate::system::NAME_SIZE;
use crate::{LayoutMode, prepare, text};

/// Width of a bar when it is not the first on its line.
fn bar_width(bar: &BarPlan<'_>) -> f32 {
    bar.lead + bar.content
}

impl Engraver<'_, '_> {
    pub(crate) fn names_width(&self, short: bool) -> f32 {
        // Any bar can start a line after the first, with any instrument that a
        // player changes to.
        let bars = &self.bars[..if short { self.bars.len() } else { 1 }];
        let mut names: Vec<&str> = bars
            .iter()
            .flat_map(|b| b.in_use.iter().zip(self.staves))
            .filter(|(_, staff)| staff.first_of_inst)
            .filter_map(|(i, _)| if short { i.short_name } else { Some(i.name) })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
            .iter()
            .map(|name| text::text_width(name, NAME_SIZE, false))
            .fold(0.0, f32::max)
    }

    pub(crate) fn has_brackets(&self) -> bool {
        !self.score.brackets.is_empty() || self.staves.iter().any(|s| s.inst_staves > 1)
    }

    pub(crate) fn left_margin(&self, first: bool) -> f32 {
        let names = self.names_width(!first || self.mode == LayoutMode::Wrapped && !first);
        let bracket = if self.has_brackets() { 1.6 } else { 0.6 };
        if names > 0.0 {
            names + 1.0 + bracket
        } else {
            bracket
        }
    }

    pub(crate) fn header_width(&self, bar: &BarPlan<'_>, with_time: bool) -> f32 {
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

    pub(crate) fn break_lines(&mut self, width: f32) -> Vec<LinePlan> {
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
                // Keep a merged pick-up with the bar it completes, and a
                // multi-bar rest whole.
                let mut group_end = to + 1;
                let mut group_w = w;
                while group_end < n && self.bars[group_end - 1].joined_to_next() {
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
    pub(crate) fn shown_staves(&self, from: usize, to: usize) -> Vec<usize> {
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
    pub(crate) fn place(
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

    pub(crate) fn bar_of(&self, entry: usize, at: Fraction) -> Option<usize> {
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
}
