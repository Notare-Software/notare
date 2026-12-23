//! What belongs to all the staves of a line: brackets, names and joined
//! barlines at the left, and the rows above the top staff.

use notare_model::Fraction;

use crate::display::{Align, TextStyle};
use crate::draw::Engraver;
use crate::editor_map::MarkRef;
use crate::engrave::LinePlan;
use crate::out::{MarkKind, Out};
use crate::placement::{Row, pad};
use crate::{LayoutMode, metrics, prepare, text};

pub(crate) const NAME_SIZE: f32 = 1.5;

/// Section names: larger than the other text above the staff, so they read as headings.
const SECTION_NAME_SIZE: f32 = 2.0;

enum SystemItem<'a> {
    Tempo(&'a notare_model::Tempo),
    Mark(&'a str),
    Text(&'a str),
}

impl Engraver<'_, '_> {
    /// Brackets, braces, names, the opening line and barlines joined across grouped staves.
    pub(crate) fn connect(&self, out: &mut Out, line: &LinePlan, tops: &[(usize, f32)]) {
        if tops.is_empty() {
            return;
        }
        // The ends of the barlines on a staff.
        let above = |i: usize| tops[i].1 + self.staves[tops[i].0].shape().barline_top();
        let below = |i: usize| tops[i].1 + self.staves[tops[i].0].shape().barline_bottom();
        if tops.len() > 1 {
            out.line(line.left, above(0), line.left, below(tops.len() - 1), 0.16);
        }
        for &(a, b, brace) in &self.groups(tops) {
            let (ya, yb) = (above(a), below(b));
            if brace {
                let scale = (yb - ya) / 4.0;
                out.glyph_scaled(
                    metrics::BRACE,
                    line.left - 0.4 - metrics::BRACE.advance * scale,
                    yb,
                    scale,
                );
            } else {
                let x = line.left - 0.9;
                out.line(x, ya - 0.2, x, yb + 0.2, 0.5);
                out.glyph(metrics::BRACKET_TOP, x - 0.25, ya - 0.2);
                out.glyph(metrics::BRACKET_BOTTOM, x - 0.25, yb + 0.2);
            }
            self.joined_barlines(out, line, &tops[a..=b]);
        }
        self.instrument_names(out, line, tops);
    }

    /// Staves joined by barlines: those of one instrument, and brackets. As
    /// (first, last index in `tops`, brace).
    fn groups(&self, tops: &[(usize, f32)]) -> Vec<(usize, usize, bool)> {
        let mut groups: Vec<(usize, usize, bool)> = Vec::new();
        let mut i = 0;
        while i < tops.len() {
            let st = &self.staves[tops[i].0];
            let mut j = i;
            while j + 1 < tops.len() && std::ptr::eq(self.staves[tops[j + 1].0].inst, st.inst) {
                j += 1;
            }
            if j > i {
                groups.push((i, j, true));
            }
            i = j + 1;
        }
        for bracket in &self.score.brackets {
            if matches!(bracket.bracket_type, notare_model::BracketType::Other(_)) {
                continue;
            }
            let idx: Vec<usize> = tops
                .iter()
                .enumerate()
                .filter(|(_, t)| bracket.instruments.contains(&self.staves[t.0].inst.id))
                .map(|(i, _)| i)
                .collect();
            if let (Some(&a), Some(&b)) = (idx.first(), idx.last()) {
                groups.push((
                    a,
                    b,
                    bracket.bracket_type == notare_model::BracketType::Brace,
                ));
            }
        }
        groups
    }

    /// Barlines through the gaps between the staves of a group.
    fn joined_barlines(&self, out: &mut Out, line: &LinePlan, tops: &[(usize, f32)]) {
        for pair in tops.windows(2) {
            let shape = |t: (usize, f32)| self.staves[t.0].shape();
            let y1 = pair[0].1 + shape(pair[0]).barline_bottom();
            let y2 = pair[1].1 + shape(pair[1]).barline_top();
            for bi in line.from..line.to {
                let bar = &self.bars[bi];
                if bar.joined_to_next() {
                    continue;
                }
                let x = line.end_x(self.bars, bi);
                match bar.end_barline {
                    notare_model::BarlineType::Final => {
                        out.line(x - 0.95, y1, x - 0.95, y2, 0.16);
                        out.line(x - 0.25, y1, x - 0.25, y2, 0.5);
                    }
                    notare_model::BarlineType::Double => {
                        out.line(x - 0.55, y1, x - 0.55, y2, 0.16);
                        out.line(x, y1, x, y2, 0.16);
                    }
                    notare_model::BarlineType::Dashed => out.dashed(x, y1, x, y2, 0.5, 0.25),
                    notare_model::BarlineType::Dotted => out.dashed(x, y1, x, y2, 0.16, 0.34),
                    // These stay on each staff.
                    notare_model::BarlineType::Short
                    | notare_model::BarlineType::Tick
                    | notare_model::BarlineType::Hidden => {}
                    notare_model::BarlineType::Single | notare_model::BarlineType::Other(_) => {
                        out.line(x, y1, x, y2, 0.16);
                    }
                }
            }
        }
    }

    /// The names of the instruments in use: full on the first line, short
    /// after it.
    fn instrument_names(&self, out: &mut Out, line: &LinePlan, tops: &[(usize, f32)]) {
        let first_line = line.from == 0;
        for &(s, top) in tops {
            let st = &self.staves[s];
            if !st.first_of_inst {
                continue;
            }
            let in_use = self.bars[line.from].in_use[s];
            let name = if first_line {
                Some(in_use.name)
            } else {
                in_use.short_name
            };
            let Some(name) = name else { continue };
            let span = if st.inst_staves > 1 {
                tops.iter()
                    .filter(|t| std::ptr::eq(self.staves[t.0].inst, st.inst))
                    .map(|t| t.1 + self.staves[t.0].shape().height())
                    .fold(top, f32::max)
                    - top
            } else {
                st.shape().height()
            };
            let x = line.left - if self.has_brackets() { 1.6 } else { 0.6 } - 0.4;
            out.text(
                name,
                x,
                top + span / 2.0 + NAME_SIZE * 0.35,
                NAME_SIZE,
                Align::End,
                TextStyle::InstrumentName,
            );
        }
    }

    /// Bar numbers, tempo marks, Rehearsal Marks, system text and section
    /// names above the top staff, after everything else above it.
    pub(crate) fn system_rows(&self, out: &mut Out, line: &LinePlan, li: usize) {
        // Bar number at the start of each Wrapped line after the first.
        if self.mode == LayoutMode::Wrapped && li > 0 {
            let number = self.bars[line.from].perf.number.to_string();
            let mut row = Row::default();
            row.add(MarkKind::BarNumber, |o| {
                o.text(
                    &number,
                    line.left,
                    0.0,
                    1.2,
                    Align::Start,
                    TextStyle::BarNumber,
                )
            });
            row.above(out, pad::NOTE);
        }
        // The numbers are those of the tables in `docs/layout-rules.md`.
        // 7. Section names.
        self.section_names(out, line);
        // 8. Tempo marks, Rehearsal Marks and system text, outside the section
        // names, never overlapping each other (H7).
        let mut row = Row::default();
        let mut cursor = f32::NEG_INFINITY;
        for (x, item, entry, what) in self.system_items(line) {
            let x = x.max(cursor + 1.0);
            let rect = row.add(MarkKind::System, |o| {
                o.selectable(entry, what, |o| match item {
                    SystemItem::Mark(text) => {
                        o.boxed_text(text, x, 0.0, 1.6, TextStyle::RehearsalMark);
                    }
                    SystemItem::Text(text) => {
                        o.text(text, x, 0.0, 1.4, Align::Start, TextStyle::Plain);
                    }
                    SystemItem::Tempo(t) => {
                        draw_tempo(o, t, x, 0.0);
                    }
                })
            });
            if let Some(rect) = rect {
                cursor = rect.x1;
            }
        }
        row.above(out, pad::SYSTEM);
    }

    /// Section names, over the first full bar of the section: a pick-up is
    /// left unlabeled.
    fn section_names(&self, out: &mut Out, line: &LinePlan) {
        let mut names = Row::default();
        for b in line.from..line.to {
            let bar = &self.bars[b];
            let after_pickup = b > 0 && {
                let prev = &self.bars[b - 1];
                prev.section_start && prev.perf.bar.pickup && prev.entry_index == bar.entry_index
            };
            let first_full = !bar.perf.bar.pickup && (bar.section_start || after_pickup);
            // A section that is only a pick-up keeps its name there.
            let pickup_only = bar.section_start
                && bar.perf.bar.pickup
                && self
                    .bars
                    .get(b + 1)
                    .is_none_or(|n| n.entry_index != bar.entry_index);
            if first_full || pickup_only {
                let x = if b == line.from {
                    line.left
                } else {
                    line.bar_x[b - line.from] + 0.3
                };
                names.add(MarkKind::SectionName, |o| {
                    o.text(
                        &bar.section.name,
                        x,
                        0.0,
                        SECTION_NAME_SIZE,
                        Align::Start,
                        TextStyle::SectionName,
                    )
                });
            }
        }
        names.above_at_least(out, pad::SECTION, pad::SECTION - pad::SECTION_MIN);
    }

    /// The tempo marks, Rehearsal Marks and system text on a line, from left
    /// to right, as (x, item, arrangement entry, what it is).
    fn system_items(&self, line: &LinePlan) -> Vec<(f32, SystemItem<'_>, usize, MarkRef)> {
        let mut items: Vec<_> = Vec::new();
        for b in line.from..line.to {
            let bar = &self.bars[b];
            let section = bar.section;
            if bar.section_start
                && let Some(t) = &section.tempo
            {
                items.push((
                    line.x(self.bars, b, bar.start()) - 1.0,
                    SystemItem::Tempo(t),
                    bar.entry_index,
                    MarkRef::Tempo(bar.start()),
                ));
            }
            for change in &section.tempo_changes {
                if change.at >= bar.start() && change.at < bar.end() {
                    items.push((
                        line.x(self.bars, b, change.at) - 1.0,
                        SystemItem::Tempo(&change.tempo),
                        bar.entry_index,
                        MarkRef::Tempo(change.at),
                    ));
                }
            }
            for mark in &section.rehearsal_marks {
                if mark.at >= bar.start() && mark.at < bar.end() {
                    items.push((
                        line.x(self.bars, b, mark.at) - 1.2,
                        SystemItem::Mark(&mark.text),
                        bar.entry_index,
                        MarkRef::RehearsalMark(mark.at),
                    ));
                }
            }
            for t in &section.texts {
                if let (true, Some(at)) = (t.system, t.at)
                    && at >= bar.start()
                    && at < bar.end()
                {
                    items.push((
                        line.x(self.bars, b, at),
                        SystemItem::Text(&t.text),
                        bar.entry_index,
                        MarkRef::Text(t.id.clone()),
                    ));
                }
            }
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        items
    }
}

/// Tempo text in bold, then the metronome mark. Returns the width.
fn draw_tempo(out: &mut Out, tempo: &notare_model::Tempo, x: f32, y: f32) -> f32 {
    let mut cx = x;
    if let Some(text) = &tempo.text {
        out.text(text, cx, y, 1.5, Align::Start, TextStyle::Tempo);
        cx += text::text_width(text, 1.5, true) + 0.6;
    }
    if tempo.metronome.unwrap_or(true) {
        let (note, dotted) = match prepare::note_value(tempo.beat_unit) {
            (v, d) if v >= Fraction::new(1, 1) => (metrics::MET_NOTE_WHOLE, d),
            (v, d) if v >= Fraction::new(1, 2) => (metrics::MET_NOTE_HALF_UP, d),
            (v, d) if v >= Fraction::new(1, 4) => (metrics::MET_NOTE_QUARTER_UP, d),
            (_, d) => (metrics::MET_NOTE_8TH_UP, d),
        };
        let scale = 0.7;
        out.glyph_scaled(note, cx, y, scale);
        cx += note.advance * scale + 0.2;
        if dotted > 0 {
            out.glyph_scaled(metrics::MET_AUGMENTATION_DOT, cx, y, scale);
            cx += 0.6;
        }
        let bpm = if tempo.bpm.fract() == 0.0 {
            format!("{}", tempo.bpm as i64)
        } else {
            format!("{}", tempo.bpm)
        };
        // The equals sign as two strokes: every renderer draws lines the same
        // way, while a text "=" moves by a pixel with each one's hinting.
        let size = 1.5;
        let eq = text::text_width("= ", size, true);
        let (x0, x1) = (cx + 0.2 + 0.08 * size, cx + 0.2 + 0.52 * size);
        for h in [0.24, 0.45] {
            out.line(x0, y - h * size, x1, y - h * size, 0.1 * size);
        }
        out.text(&bpm, cx + 0.2 + eq, y, size, Align::Start, TextStyle::Tempo);
        cx += 0.2 + eq + text::text_width(&bpm, size, true);
    }
    cx - x
}
