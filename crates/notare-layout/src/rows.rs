//! The rows of marks above and below one staff.

use notare_model::{LineKind, Syllabic, TextType};
use std::collections::HashMap;

use crate::display::{Align, TextStyle};
use crate::draw::Engraver;
use crate::editor_map::MarkRef;
use crate::engrave::{EvGeom, GeomMap, LinePlan, Seq};
use crate::out::{MarkKind, Out, Rect};
use crate::placement::{Row, pad};
use crate::prepare::{CHORD_SIZE, LYRIC_SIZE, StaffRef};
use crate::{metrics, prepare, smufl, text};

/// A text on this staff, and where it goes.
struct Placed {
    x: f32,
    head_w: f32,
    text: String,
    key: Option<(usize, String)>,
    entry: usize,
    id: String,
}

impl Placed {
    /// Where an expression starts: a word of dynamic letters is centered
    /// on its notehead (rule H5); other words start at the note.
    fn expression_x(&self) -> f32 {
        if is_dynamic(&self.text) {
            self.x + self.head_w / 2.0 - expression_width(&self.text) / 2.0
        } else {
            self.x
        }
    }
}

/// The texts on one staff of a line, by the row they go in.
#[derive(Default)]
struct Texts {
    /// Technique and plain text above the staff.
    above: Vec<(Placed, TextStyle)>,
    /// Expression text that the user moved above the staff.
    expressions_above: Vec<Placed>,
    /// Everything below the staff.
    below: Vec<Placed>,
}

/// One staff on one line, whose rows are being drawn. Each function draws
/// one kind of mark; [`StaffRows::draw`] has their order.
struct StaffRows<'e> {
    engraver: &'e Engraver<'e, 'e>,
    line: &'e LinePlan,
    li: usize,
    staff: &'e StaffRef<'e>,
    geoms: &'e GeomMap,
    voice0: &'e [Seq],
    /// The arrangement entries on this line.
    entries: Vec<usize>,
}

impl Engraver<'_, '_> {
    /// Everything above and below one staff on one line except the system
    /// rows: placed nearest the staff first, in the order of the vertical
    /// tables in `docs/layout-rules.md`.
    pub(crate) fn rows(
        &self,
        out: &mut Out,
        lines: &[LinePlan],
        li: usize,
        s: usize,
        geoms: &GeomMap,
        voice0: &[Seq],
    ) {
        let line = &lines[li];
        let mut entries: Vec<usize> = (line.from..line.to)
            .map(|b| self.bars[b].entry_index)
            .collect();
        entries.dedup();
        let rows = StaffRows {
            engraver: self,
            line,
            li,
            staff: &self.staves[s],
            geoms,
            voice0,
            entries,
        };
        rows.draw(out);
    }
}

impl StaffRows<'_> {
    /// The rows in order, nearest the staff first. The numbers are those of
    /// the tables in `docs/layout-rules.md`.
    fn draw(&self, out: &mut Out) {
        let texts = self.texts();
        let (ottava_above, ottava_below) = self.ottavas();

        // ---- Above the staff ----
        // 3. Technique and plain text.
        self.texts_above(out, texts.above);
        // 4. Ottava lines (8va and 15ma above, 8vb and 15mb below).
        ottava_above.above(out, pad::SPAN);
        // 5. Trills, rit. and accel.
        self.note_lines(out);
        // Dynamics placed above by the user (R5) come next.
        self.dynamics_above(out, &texts.expressions_above);
        // 6. Chord Symbols.
        self.chord_symbols(out);

        // ---- Below the staff ----
        // 3. Ottava lines below.
        ottava_below.below(out, pad::SPAN);
        // 4. Lyrics, nearest the notes.
        self.lyrics(out);
        // 5. Dynamics, hairpins and expression text, below the lyrics.
        self.dynamics_below(out, &texts.below);
        // 6. Pedal lines, below everything else.
        self.pedals(out);
    }

    /// Text on this staff: Technique and plain text above, Expression
    /// text (dynamics) below, unless placed otherwise.
    fn texts(&self) -> Texts {
        let mut texts = Texts::default();
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            for t in &section.texts {
                if t.system {
                    continue;
                }
                let (x, head_w, key) = if let Some(ev) = &t.event {
                    match self.geoms.get(&(entry, ev.clone())) {
                        Some(g) if g.line == self.li => (g.x, g.head_w, Some((entry, ev.clone()))),
                        _ => continue,
                    }
                } else if t.staff.as_deref() == Some(self.staff.staff.id.as_str()) {
                    let Some(at) = t.at else { continue };
                    let Some(b) = self.engraver.bar_of(entry, at) else {
                        continue;
                    };
                    if b < self.line.from || b >= self.line.to {
                        continue;
                    }
                    (
                        self.line.x(self.engraver.bars, b, at),
                        metrics::NOTEHEAD_BLACK.advance,
                        None,
                    )
                } else {
                    continue;
                };
                let x = x + t.offset.map_or(0.0, |o| o.x as f32);
                let expression = t.text_type == TextType::Expression;
                let below = match t.placement {
                    Some(notare_model::Placement::Below) => true,
                    Some(notare_model::Placement::Above) => false,
                    None => expression,
                };
                let item = Placed {
                    x,
                    head_w,
                    text: t.text.clone(),
                    key: key.filter(|_| expression),
                    entry,
                    id: t.id.clone(),
                };
                if expression {
                    if below {
                        texts.below.push(item);
                    } else {
                        texts.expressions_above.push(item);
                    }
                } else {
                    let style = if t.text_type == TextType::Technique {
                        TextStyle::Technique
                    } else {
                        TextStyle::Plain
                    };
                    if below {
                        texts.below.push(item);
                    } else {
                        texts.above.push((item, style));
                    }
                }
            }
        }
        texts
    }

    /// Technique and plain text, each on its own.
    fn texts_above(&self, out: &mut Out, texts: Vec<(Placed, TextStyle)>) {
        for (item, style) in texts {
            let mut row = Row::default();
            row.add(MarkKind::Technique, |o| {
                o.selectable(item.entry, MarkRef::Text(item.id), |o| {
                    o.text(&item.text, item.x, 0.0, 1.4, Align::Start, style)
                })
            });
            row.above(out, pad::NOTE);
        }
    }

    /// The ottava lines above the staff, and those below it.
    fn ottavas(&self) -> (Row, Row) {
        let mut ottava_above = Row::default();
        let mut ottava_below = Row::default();
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            for l in &section.lines {
                let glyph = match l.kind() {
                    Some(LineKind::Ottava8va) => metrics::OTTAVA_ALTA,
                    Some(LineKind::Ottava8vb) => metrics::OTTAVA_BASSA_BA,
                    Some(LineKind::Ottava15ma) => metrics::QUINDICESIMA_ALTA,
                    Some(LineKind::Ottava15mb) => metrics::QUINDICESIMA_BASSA,
                    _ => continue,
                };
                let Some((a, b, x1, x2)) = self.span(entry, l) else {
                    continue;
                };
                let below = matches!(l.kind(), Some(LineKind::Ottava8vb | LineKind::Ottava15mb));
                let (starts, ends) = (a.line == self.li, b.line == self.li);
                let row = if below {
                    &mut ottava_below
                } else {
                    &mut ottava_above
                };
                row.add(MarkKind::Ottava, |o| {
                    o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                        if starts {
                            o.glyph(glyph, x1, 0.0);
                        }
                        let start = x1 + if starts { glyph.advance + 0.3 } else { 0.0 };
                        o.dashed(start, -0.6, x2, -0.6, 0.5, 0.4);
                        if ends {
                            let hook = if below { -1.0 } else { 1.0 };
                            o.line(x2, -0.6, x2, -0.6 + hook, 0.16);
                        }
                    });
                });
            }
        }
        (ottava_above, ottava_below)
    }

    /// Trills, rit. and accel. above the staff, and glissandos, which are
    /// drawn between the notes.
    fn note_lines(&self, out: &mut Out) {
        let mut spans = Row::default();
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            for l in &section.lines {
                let Some(
                    kind
                    @ (LineKind::Trill | LineKind::Rit | LineKind::Accel | LineKind::Glissando),
                ) = l.kind()
                else {
                    continue;
                };
                let Some((a, b, x1, x2)) = self.span(entry, l) else {
                    continue;
                };
                let starts = a.line == self.li;
                let ends = b.line == self.li;
                match kind {
                    LineKind::Trill => {
                        spans.add(MarkKind::Trill, |o| {
                            o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                                let mut x = x1;
                                if starts {
                                    o.glyph(metrics::ORNAMENT_TRILL, x, 0.0);
                                    x += metrics::ORNAMENT_TRILL.advance + 0.2;
                                }
                                let w = metrics::WIGGLE_TRILL.advance;
                                let end = if ends { x2 + 1.0 } else { x2 };
                                while x + w <= end {
                                    o.glyph(metrics::WIGGLE_TRILL, x, -0.3);
                                    x += w;
                                }
                            });
                        });
                    }
                    LineKind::Rit | LineKind::Accel => {
                        spans.add(MarkKind::TempoLine, |o| {
                            o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                                let mut x = x1;
                                if starts {
                                    let label = if kind == LineKind::Rit {
                                        "rit."
                                    } else {
                                        "accel."
                                    };
                                    o.text(label, x, 0.0, 1.4, Align::Start, TextStyle::Technique);
                                    x += text::text_width(label, 1.4, false) + 0.4;
                                }
                                if x2 > x + 0.5 {
                                    o.dashed(x, -0.4, x2, -0.4, 0.5, 0.4);
                                }
                            });
                        });
                    }
                    _ => {
                        let ya = (a.top + a.bottom) / 2.0;
                        let yb = (b.top + b.bottom) / 2.0;
                        let (sx, sy) = if starts {
                            (a.x + a.head_w + 0.3, ya)
                        } else {
                            (self.line.left + self.line.header, yb)
                        };
                        let (ex, ey) = if ends { (b.x - 0.3, yb) } else { (x2, ya) };
                        if ex > sx {
                            out.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                                o.line(sx, sy, ex, ey, 0.16);
                            });
                        }
                    }
                }
            }
        }
        spans.above(out, pad::SPAN);
    }

    /// Expression text that the user moved above the staff.
    fn dynamics_above(&self, out: &mut Out, texts: &[Placed]) {
        let mut dyn_above = Row::default();
        for item in texts {
            dyn_above.add(expression_kind(&item.text), |o| {
                o.selectable(item.entry, MarkRef::Text(item.id.clone()), |o| {
                    draw_expression(o, &item.text, item.expression_x(), 0.0)
                })
            });
        }
        dyn_above.above(out, pad::DYNAMICS);
    }

    /// Chord Symbols, on the staves that show them.
    fn chord_symbols(&self, out: &mut Out) {
        if !self.staff.inst.show_chord_symbols {
            return;
        }
        let mut chords = Row::default();
        for b in self.line.from..self.line.to {
            let bar = &self.engraver.bars[b];
            for chord in &bar.section.chord_symbols {
                if chord.at >= bar.start() && chord.at < bar.end() {
                    let label = prepare::chord_label(
                        chord,
                        self.engraver.options,
                        bar.section,
                        self.staff.inst,
                    );
                    // Centered on the beat's notehead (rule H6).
                    let x = self.line.x(self.engraver.bars, b, chord.at)
                        + metrics::NOTEHEAD_BLACK.advance / 2.0
                        + chord.offset.map_or(0.0, |o| o.x as f32);
                    chords.add(MarkKind::ChordSymbol, |o| {
                        o.selectable(bar.entry_index, MarkRef::Chord(chord.at), |o| {
                            o.text(
                                &label,
                                x,
                                0.0,
                                CHORD_SIZE,
                                Align::Center,
                                TextStyle::ChordSymbol,
                            )
                        });
                    });
                }
            }
        }
        chords.above(out, pad::CHORDS);
    }

    /// Lyrics with their hyphens and extender lines.
    fn lyrics(&self, out: &mut Out) {
        let mut lyric_row = Row::default();
        for &entry in &self.entries {
            let performed = &self.engraver.order[entry];
            let lyrics = performed
                .entry
                .lyrics
                .as_ref()
                .unwrap_or(&performed.section.lyrics);
            let mut placed: Vec<(&notare_model::Lyric, EvGeom, usize)> = lyrics
                .iter()
                .filter_map(|l| {
                    let g = self.geoms.get(&(entry, l.event.clone()))?;
                    let idx = self.voice0.iter().position(|q| {
                        q.entry == entry && q.id.as_deref() == Some(l.event.as_str())
                    })?;
                    Some((l, *g, idx))
                })
                .collect();
            placed.sort_by_key(|p| p.2);
            for (k, (lyric, g, idx)) in placed.iter().enumerate() {
                let next = placed.get(k + 1);
                let cx = g.x + g.head_w / 2.0;
                let w = text::text_width(&lyric.text, LYRIC_SIZE, false);
                if g.line == self.li {
                    lyric_row.add(MarkKind::Lyric, |o| {
                        o.text(
                            &lyric.text,
                            cx,
                            0.0,
                            LYRIC_SIZE,
                            Align::Center,
                            TextStyle::Lyric,
                        )
                    });
                }
                let hyphen = matches!(lyric.syllabic, Some(Syllabic::Begin | Syllabic::Middle));
                let end_x = cx + w / 2.0;
                if hyphen {
                    if let Some((nl, ng, _)) = next {
                        let nw = text::text_width(&nl.text, LYRIC_SIZE, false);
                        let start = ng.x + ng.head_w / 2.0 - nw / 2.0;
                        if g.line == self.li && ng.line == self.li {
                            let mid = (end_x + start) / 2.0;
                            lyric_row
                                .add_part(|o| o.line(mid - 0.35, -0.5, mid + 0.35, -0.5, 0.14));
                        } else if g.line == self.li {
                            lyric_row
                                .add_part(|o| o.line(end_x + 0.4, -0.5, end_x + 1.1, -0.5, 0.14));
                        }
                    }
                } else if lyric.extend && g.line == self.li {
                    // Through the following notes up to the next syllable.
                    let stop = next.map_or(self.voice0.len(), |n| n.2);
                    let last = self.voice0[*idx..stop]
                        .iter()
                        .take_while(|q| q.entry == entry)
                        .filter(|q| !q.geom.is_rest && q.geom.line == self.li)
                        .last();
                    if let Some(last) = last {
                        let x2 = last.geom.x + last.geom.head_w;
                        if x2 > end_x + 0.5 {
                            lyric_row.add_part(|o| o.line(end_x + 0.2, 0.1, x2, 0.1, 0.16));
                        }
                    }
                }
            }
        }
        lyric_row.below(out, pad::LYRICS);
    }

    /// Dynamics and expression text, and the hairpins between them.
    fn dynamics_below(&self, out: &mut Out, texts: &[Placed]) {
        let mut dyn_row = Row::default();
        let mut dyn_at: HashMap<(usize, String), Rect> = HashMap::new();
        for item in texts {
            let rect = dyn_row.add(expression_kind(&item.text), |o| {
                o.selectable(item.entry, MarkRef::Text(item.id.clone()), |o| {
                    draw_expression(o, &item.text, item.expression_x(), 0.0)
                })
            });
            if let (Some(rect), Some(key)) = (rect, &item.key) {
                dyn_at.entry(key.clone()).or_insert(rect);
            }
        }
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            for l in &section.lines {
                let cresc = match l.kind() {
                    Some(LineKind::Crescendo) => true,
                    Some(LineKind::Diminuendo) => false,
                    _ => continue,
                };
                let Some((a, b, _, _)) = self.span(entry, l) else {
                    continue;
                };
                // Clear of a dynamic at either end (rule H5).
                let mut x1 = if a.line == self.li {
                    dyn_at
                        .get(&(entry, l.from.clone()))
                        .map_or(a.x, |r| r.x1 + 0.4)
                } else {
                    self.line.left + self.line.header
                };
                let x2 = if b.line == self.li {
                    dyn_at
                        .get(&(entry, l.to.clone()))
                        .map_or(b.x + b.head_w, |r| r.x0 - 0.4)
                } else {
                    self.line.right - 0.5
                };
                if x2 - x1 < 2.0 {
                    x1 = x2 - 2.0;
                }
                let niente = l.niente;
                dyn_row.add(MarkKind::Hairpin, |o| {
                    o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                        let y = -0.5;
                        let open = 0.6;
                        let (wide, narrow) = if cresc { (x2, x1) } else { (x1, x2) };
                        o.line(narrow, y, wide, y - open, 0.16);
                        o.line(narrow, y, wide, y + open, 0.16);
                        if niente {
                            o.circle(narrow + if cresc { -0.25 } else { 0.25 }, y, 0.25, 0.16);
                        }
                    });
                });
            }
        }
        dyn_row.below(out, pad::DYNAMICS);
    }

    /// Pedal lines.
    fn pedals(&self, out: &mut Out) {
        let mut pedal = Row::default();
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            for l in section
                .lines
                .iter()
                .filter(|l| l.kind() == Some(LineKind::Pedal))
            {
                let Some((a, b, x1, x2)) = self.span(entry, l) else {
                    continue;
                };
                let (starts, ends) = (a.line == self.li, b.line == self.li);
                pedal.add(MarkKind::Pedal, |o| {
                    let mut x = x1;
                    if starts {
                        o.glyph(metrics::PEDAL_PED, x, 0.0);
                        x += metrics::PEDAL_PED.advance + 0.3;
                    }
                    let end = if ends { x2 + 0.5 } else { x2 };
                    if end > x {
                        o.line(x, 0.0, end, 0.0, 0.16);
                    }
                    if ends {
                        o.line(end, 0.0, end, -1.0, 0.16);
                    }
                });
            }
        }
        pedal.below(out, pad::PEDAL);
    }

    /// Where a line runs on this line: its first and last events, and the x
    /// range it covers there. `None` when it is not on this line or its
    /// events are not on this staff.
    fn span(&self, entry: usize, l: &notare_model::Line) -> Option<(EvGeom, EvGeom, f32, f32)> {
        let a = *self.geoms.get(&(entry, l.from.clone()))?;
        let b = *self.geoms.get(&(entry, l.to.clone()))?;
        if a.line > self.li || b.line < self.li {
            return None;
        }
        let x1 = if a.line == self.li {
            a.x
        } else {
            self.line.left + self.line.header
        };
        let x2 = if b.line == self.li {
            b.x + b.head_w
        } else {
            self.line.right - 0.5
        };
        Some((a, b, x1, x2))
    }
}

/// Whether every word of an expression is dynamic letters (`mf`, `sfz`).
pub(crate) fn is_dynamic(text: &str) -> bool {
    let mut words = text.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| smufl::dynamic_glyphs(w).is_some())
}

/// The kind of mark an expression is.
fn expression_kind(text: &str) -> MarkKind {
    if is_dynamic(text) {
        MarkKind::Dynamic
    } else {
        MarkKind::Expression
    }
}

/// Width of an expression as [`draw_expression`] draws it.
pub(crate) fn expression_width(text: &str) -> f32 {
    text.split_whitespace()
        .enumerate()
        .map(|(i, word)| {
            let gap = if i > 0 { 0.5 } else { 0.0 };
            gap + smufl::dynamic_glyphs(word).map_or_else(
                || text::text_width(word, 1.4, false),
                |glyphs| glyphs.iter().map(|g| g.advance).sum(),
            )
        })
        .sum()
}

/// Expression text: dynamic letters in the music font, other words as text.
fn draw_expression(out: &mut Out, text: &str, x: f32, y: f32) {
    let mut cx = x;
    for (i, word) in text.split_whitespace().enumerate() {
        if i > 0 {
            cx += 0.5;
        }
        if let Some(glyphs) = smufl::dynamic_glyphs(word) {
            for g in glyphs {
                out.glyph(g, cx, y);
                cx += g.advance;
            }
        } else {
            out.text(word, cx, y, 1.4, Align::Start, TextStyle::Expression);
            cx += text::text_width(word, 1.4, false);
        }
    }
}
