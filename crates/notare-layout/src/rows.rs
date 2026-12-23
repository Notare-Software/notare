//! The rows of marks above and below one staff.

use notare_model::{Fraction, LineKind, Syllabic, TextType};
use std::collections::HashMap;

use crate::cues::CueMusic;
use crate::display::{Align, TextStyle};
use crate::draw::Engraver;
use crate::editor_map::MarkRef;
use crate::engrave::{EvGeom, GeomMap, LinePlan, Seq};
use crate::out::{MarkKind, Out, Rect};
use crate::placement::{Row, pad};
use crate::prepare::{CHORD_SIZE, LYRIC_SIZE, StaffRef};
use crate::{cues, diagram, metrics, prepare, smufl, text};

/// The size of Technique and plain text.
const TEXT_SIZE: f32 = 1.4;

/// A text on this staff, and where it goes.
struct Placed {
    x: f32,
    head_w: f32,
    text: String,
    style: TextStyle,
    key: Option<(usize, String)>,
    entry: usize,
    size: f32,
    /// What it is, if it can be selected.
    what: Option<MarkRef>,
}

impl Placed {
    /// The kind of mark it is. Only an expression can be a dynamic.
    fn kind(&self) -> MarkKind {
        match self.style {
            TextStyle::Expression if is_dynamic(&self.text) => MarkKind::Dynamic,
            TextStyle::Expression => MarkKind::Expression,
            _ => MarkKind::Technique,
        }
    }

    /// Draws the text at baseline 0. A word of dynamic letters is centered
    /// on its notehead (rule H5); other words start at the note.
    fn draw(&self, out: &mut Out) {
        let draw = |o: &mut Out| match self.kind() {
            MarkKind::Dynamic => {
                let x = self.x + self.head_w / 2.0 - expression_width(&self.text) / 2.0;
                draw_expression(o, &self.text, x, 0.0);
            }
            MarkKind::Expression => draw_expression(o, &self.text, self.x, 0.0),
            _ => o.text(&self.text, self.x, 0.0, self.size, Align::Start, self.style),
        };
        match &self.what {
            Some(what) => out.selectable(self.entry, what.clone(), draw),
            None => draw(out),
        }
    }
}

/// The texts on one staff of a line, by the row they go in.
#[derive(Default)]
struct Texts {
    /// Technique and plain text above the staff.
    above: Vec<Placed>,
    /// Expression text that the user moved above the staff.
    expressions_above: Vec<Placed>,
    /// Everything below the staff.
    below: Vec<Placed>,
}

/// One staff on one line, whose rows are being drawn. Each function draws
/// one kind of mark; [`StaffRows::draw`] has their order.
struct StaffRows<'e> {
    engraver: &'e Engraver<'e, 'e>,
    lines: &'e [LinePlan],
    line: &'e LinePlan,
    li: usize,
    staff: &'e StaffRef<'e>,
    geoms: &'e GeomMap,
    voice0: &'e [Seq],
    /// The cue notes of the staff.
    cues: &'e CueMusic,
    /// The staff's place among those shown.
    s: usize,
    /// The middle of each notehead: ((entry, event, note), y).
    heads: Vec<((usize, String, usize), f32)>,
    /// The arrangement entries on this line.
    entries: Vec<usize>,
}

impl Engraver<'_, '_> {
    /// Everything above and below one staff on one line except the system
    /// rows: placed nearest the staff first, in the order of the vertical
    /// tables in `docs/layout-rules.md`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rows(
        &self,
        out: &mut Out,
        lines: &[LinePlan],
        li: usize,
        s: usize,
        geoms: &GeomMap,
        voice0: &[Seq],
        cues: &CueMusic,
    ) {
        let line = &lines[li];
        let mut entries: Vec<usize> = (line.from..line.to)
            .map(|b| self.bars[b].entry_index)
            .collect();
        entries.dedup();
        let rows = StaffRows {
            engraver: self,
            lines,
            line,
            li,
            staff: &self.staves[s],
            geoms,
            voice0,
            cues,
            s,
            heads: out
                .heads
                .iter()
                .map(|h| {
                    let middle = (h.rect.y0 + h.rect.y1) / 2.0;
                    ((h.entry, h.event.clone(), h.note), middle)
                })
                .collect(),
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
        self.capo(out);

        // ---- Above the staff ----
        // 3. Fingerings, then Technique and plain text.
        self.fingerings(out);
        self.texts_above(out, &self.cue_names());
        self.texts_above(out, &texts.above);
        self.cue_labels(out);
        // 4. Ottava lines (8va and 15ma above, 8vb and 15mb below).
        ottava_above.above(out, pad::SPAN);
        // 5. Trills, rit. and accel.
        self.note_lines(out);
        // Dynamics placed above by the user (R5) come next.
        self.dynamics_above(out, &texts.expressions_above);
        // 6. Chord Symbols.
        self.chord_symbols(out);
        // 7. Chord Diagrams.
        self.chord_diagrams(out);

        // ---- Below the staff ----
        // 3. Ottava lines below.
        ottava_below.below(out, pad::SPAN);
        // 4. Lyrics, nearest the notes.
        self.lyrics(out, self.geoms, self.voice0, LYRIC_SIZE);
        self.lyrics(
            out,
            &self.cues.geoms,
            &self.cues.seqs[0],
            LYRIC_SIZE * cues::SIZE,
        );
        // 5. Dynamics, hairpins and text, below the lyrics.
        self.dynamics_below(out, &texts.below);
        // 6. Pedal lines, below everything else.
        self.pedals(out);
    }

    /// Where the capo goes, at the start above the instrument's first staff.
    fn capo(&self, out: &mut Out) {
        if self.line.from != 0 || !self.staff.first_of_inst {
            return;
        }
        let tunings = self
            .staff
            .inst
            .staves
            .iter()
            .filter_map(|s| s.tuning.as_ref());
        let capo = tunings.map(|t| t.capo).max().unwrap_or(0);
        if capo > 0 {
            let x = self.line.left + self.line.header;
            let mut row = Row::default();
            row.add(MarkKind::Technique, |o| {
                let text = format!("Capo {capo}");
                o.text(&text, x, 0.0, 1.4, Align::Start, TextStyle::Technique);
            });
            row.above(out, pad::NOTE);
        }
    }

    /// The names where the player changes instrument.
    fn instrument_names(&self) -> Vec<Placed> {
        let bars = self.engraver.bars;
        let on_line = (self.line.from..self.line.to).flat_map(|b| {
            let names = bars[b].names.iter().map(move |name| (b, name));
            names.filter(|(_, name)| name.staff == self.staff.staff.id)
        });
        on_line
            .map(|(b, name)| Placed {
                x: self.line.x(bars, b, name.at),
                head_w: metrics::NOTEHEAD_BLACK.advance,
                text: name.text.clone(),
                style: TextStyle::Technique,
                key: None,
                entry: bars[b].entry_index,
                size: TEXT_SIZE,
                what: name.stored.then_some(MarkRef::Instrument(name.at)),
            })
            .collect()
    }

    /// The names over cue notes.
    fn cue_names(&self) -> Vec<Placed> {
        let bars = self.engraver.bars;
        let on_line = (self.line.from..self.line.to).flat_map(|b| {
            let names = &bars[b].cues[self.s].names;
            names.iter().map(move |name| (b, name))
        });
        on_line
            .map(|(b, (at, name))| Placed {
                x: self.line.x(bars, b, *at),
                head_w: metrics::NOTEHEAD_BLACK.advance,
                text: name.clone(),
                style: TextStyle::Plain,
                key: None,
                entry: bars[b].entry_index,
                size: cues::NAME_SIZE,
                what: None,
            })
            .collect()
    }

    /// The labels that show the editor where the cues of this staff are.
    fn cue_labels(&self, out: &mut Out) {
        let Engraver { score, options, .. } = self.engraver;
        if !options.cue_labels {
            return;
        }
        let mut row = Row::default();
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            let content = section.staves.get(&self.staff.staff.id);
            for cue in content.into_iter().flat_map(|c| &c.cues) {
                let Some((x0, x1, starts, ends)) = self.stretch(entry, cue.at, cue.at + cue.dur)
                else {
                    continue;
                };
                let size = cues::NAME_SIZE;
                let named = |full| format!("Cue: {}", cues::label(score, section, cue, full));
                let width = |name: &str| 0.8 + text::text_width(name, size, false);
                let full = named(true);
                let fits = x0 + width(&full) < x1;
                let name = if fits { full } else { named(false) };
                row.add(MarkKind::Technique, |o| {
                    o.selectable(entry, MarkRef::Cue(cue.id.clone()), |o| {
                        let mut x = x0;
                        if starts {
                            o.line(x0, -0.4, x0, 0.5, 0.16);
                            o.text(&name, x0 + 0.4, 0.0, size, Align::Start, TextStyle::Plain);
                            x += width(&name);
                        }
                        if x1 > x {
                            o.line(x, -0.4, x1, -0.4, 0.16);
                        }
                        if ends {
                            o.line(x1, -0.4, x1, 0.5, 0.16);
                        }
                    });
                });
            }
        }
        row.above(out, pad::SPAN);
    }

    /// Where a stretch of an arrangement entry is on this line: its x from
    /// and to, and whether it starts and ends here.
    fn stretch(
        &self,
        entry: usize,
        from: Fraction,
        to: Fraction,
    ) -> Option<(f32, f32, bool, bool)> {
        let bars = self.engraver.bars;
        let on_line = |b: &usize| {
            let bar = &bars[*b];
            bar.entry_index == entry && bar.start() < to && bar.end() > from
        };
        let first = (self.line.from..self.line.to).find(on_line)?;
        let last = (self.line.from..self.line.to).rfind(on_line)?;
        let starts = bars[first].start() <= from;
        let ends = to <= bars[last].end();
        let x0 = if starts {
            self.line.x(bars, first, from)
        } else {
            self.line.left + self.line.header
        };
        let x1 = if ends && to < bars[last].end() {
            self.line.x(bars, last, to)
        } else {
            self.line.end_x(bars, last)
        };
        Some((x0, x1 - 0.5, starts, ends))
    }

    /// Text on this staff: Technique and plain text above, Expression
    /// text (dynamics) below, unless placed otherwise.
    fn texts(&self) -> Texts {
        let mut texts = Texts {
            above: self.instrument_names(),
            ..Default::default()
        };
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
                let x = x + t.offset.as_ref().map_or(0.0, |o| o.x as f32);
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
                    style: match t.text_type {
                        TextType::Expression => TextStyle::Expression,
                        TextType::Technique => TextStyle::Technique,
                        TextType::Plain | TextType::Other(_) => TextStyle::Plain,
                    },
                    key: key.filter(|_| expression),
                    entry,
                    size: TEXT_SIZE,
                    what: Some(MarkRef::Text(t.id.clone())),
                };
                if below {
                    texts.below.push(item);
                } else if expression {
                    texts.expressions_above.push(item);
                } else {
                    texts.above.push(item);
                }
            }
        }
        texts
    }

    /// Fingerings, stacked over each chord with the highest note's on top.
    /// Those of a second voice and of the lower staves of an instrument go
    /// below.
    fn fingerings(&self, out: &mut Out) {
        for &entry in &self.entries {
            let section = self.engraver.order[entry].section;
            let Some(content) = section.staves.get(&self.staff.staff.id) else {
                continue;
            };
            for (v, voice) in content.voices.iter().enumerate() {
                let below = v % 2 == 1 || !self.staff.first_of_inst;
                for event in voice {
                    let fingers: Vec<&str> = event
                        .notes
                        .iter()
                        .filter_map(|n| n.fingering.as_deref())
                        .collect();
                    let Some(g) = self
                        .geoms
                        .get(&(entry, event.id.clone()))
                        .filter(|g| g.line == self.li && !fingers.is_empty())
                    else {
                        continue;
                    };
                    let mut row = Row::default();
                    row.add(MarkKind::Fingering, |o| {
                        for (k, finger) in fingers.iter().rev().enumerate() {
                            draw_fingering(o, finger, g.x + g.head_w / 2.0, k as f32 * 1.25);
                        }
                    });
                    if below {
                        row.below(out, pad::FINGERING);
                    } else {
                        row.above(out, pad::FINGERING);
                    }
                }
            }
        }
    }

    /// Technique and plain text, each on its own.
    fn texts_above(&self, out: &mut Out, texts: &[Placed]) {
        for item in texts {
            let mut row = Row::default();
            row.add(item.kind(), |o| item.draw(o));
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
                let Some(span) = self.span(entry, l) else {
                    continue;
                };
                let (x1, x2, starts, ends) = (span.x1, span.x2, span.starts, span.ends);
                let below = matches!(l.kind(), Some(LineKind::Ottava8vb | LineKind::Ottava15mb));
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
                let Some(Span {
                    a,
                    b,
                    x1,
                    x2,
                    starts,
                    ends,
                }) = self.span(entry, l)
                else {
                    continue;
                };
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
                        let ya = self.note_y(entry, &l.from, l.from_note.as_ref(), &a);
                        let yb = self.note_y(entry, &l.to, l.to_note.as_ref(), &b);
                        let (sx, sy) = if starts {
                            (a.right + 0.3, ya)
                        } else {
                            (self.line.left + self.line.header, yb)
                        };
                        let (ex, ey) = if ends { (b.left - 0.3, yb) } else { (x2, ya) };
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
            dyn_above.add(item.kind(), |o| item.draw(o));
        }
        dyn_above.above(out, pad::DYNAMICS);
    }

    /// Chord Symbols, on the staves that show them.
    fn chord_symbols(&self, out: &mut Out) {
        if !self.staff.inst.show_chord_symbols || self.staff.frets_only() {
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
                    let x = self.chord_x(b, chord);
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

    /// The middle of a Chord Symbol: that of the beat's notehead (rule H6).
    fn chord_x(&self, bar: usize, chord: &notare_model::ChordSymbol) -> f32 {
        self.line.x(self.engraver.bars, bar, chord.at)
            + metrics::NOTEHEAD_BLACK.advance / 2.0
            + chord.offset.as_ref().map_or(0.0, |o| o.x as f32)
    }

    /// Chord Diagrams, each above its Chord Symbol. A chord without a known
    /// shape has its symbol alone.
    fn chord_diagrams(&self, out: &mut Out) {
        if self.staff.frets_only() {
            return;
        }
        let mut diagrams = Row::default();
        for b in self.line.from..self.line.to {
            let bar = &self.engraver.bars[b];
            for chord in &bar.section.chord_symbols {
                if chord.at < bar.start() || chord.at >= bar.end() {
                    continue;
                }
                let (options, inst) = (self.engraver.options, self.staff.inst);
                let score = self.engraver.score;
                let shape = prepare::chord_shape(score, chord, options, bar.section, inst);
                if let Some(shape) = shape {
                    let x = self.chord_x(b, chord);
                    diagrams.add(MarkKind::ChordDiagram, |o| {
                        o.selectable(bar.entry_index, MarkRef::Chord(chord.at), |o| {
                            diagram::draw(o, &shape, x);
                        });
                    });
                }
            }
        }
        diagrams.above(out, pad::DIAGRAMS);
    }

    /// The lyrics of the notes in `geoms`, with their hyphens and extender
    /// lines.
    fn lyrics(&self, out: &mut Out, geoms: &GeomMap, voice0: &[Seq], size: f32) {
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
                    let g = geoms.get(&(entry, l.event.clone()))?;
                    let idx = voice0.iter().position(|q| {
                        q.entry == entry && q.id.as_deref() == Some(l.event.as_str())
                    })?;
                    Some((l, *g, idx))
                })
                .collect();
            placed.sort_by_key(|p| p.2);
            for (k, (lyric, g, idx)) in placed.iter().enumerate() {
                let next = placed.get(k + 1);
                let cx = g.x + g.head_w / 2.0;
                let w = text::text_width(&lyric.text, size, false);
                if g.line == self.li {
                    lyric_row.add(MarkKind::Lyric, |o| {
                        o.text(&lyric.text, cx, 0.0, size, Align::Center, TextStyle::Lyric)
                    });
                }
                let hyphen = matches!(lyric.syllabic, Some(Syllabic::Begin | Syllabic::Middle));
                let end_x = cx + w / 2.0;
                if hyphen {
                    if let Some((nl, ng, _)) = next {
                        let nw = text::text_width(&nl.text, size, false);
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
                    let stop = next.map_or(voice0.len(), |n| n.2);
                    let last = voice0[*idx..stop]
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

    /// Dynamics and text below the staff, and the hairpins between them.
    fn dynamics_below(&self, out: &mut Out, texts: &[Placed]) {
        let mut dyn_row = Row::default();
        let mut dyn_at: HashMap<(usize, String), Rect> = HashMap::new();
        for item in texts {
            let rect = dyn_row.add(item.kind(), |o| item.draw(o));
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
                let Some(span) = self.span(entry, l) else {
                    continue;
                };
                // Clear of a dynamic at either end (rule H5).
                let dynamic = |id: &String| dyn_at.get(&(entry, id.clone()));
                let mut x1 = match dynamic(&l.from) {
                    Some(r) if span.starts && l.from_after.is_none() => r.x1 + 0.4,
                    _ => span.x1,
                };
                let x2 = match dynamic(&l.to) {
                    Some(r) if span.ends && l.to_after.is_none() => r.x0 - 0.4,
                    _ => span.x2,
                };
                if x2 - x1 < 2.0 {
                    x1 = x2 - 2.0;
                }
                // One that goes on into the next section is half open there.
                let tip = if cresc { l.from_previous } else { l.into_next };
                let mouth = if cresc { l.into_next } else { l.from_previous };
                let niente = l.niente && !tip;
                dyn_row.add(MarkKind::Hairpin, |o| {
                    o.selectable(entry, MarkRef::Line(l.id.clone()), |o| {
                        let y = -0.5;
                        let open = if mouth { 0.3 } else { 0.6 };
                        let shut = if tip { 0.3 } else { 0.0 };
                        let (wide, narrow) = if cresc { (x2, x1) } else { (x1, x2) };
                        o.line(narrow, y - shut, wide, y - open, 0.16);
                        o.line(narrow, y + shut, wide, y + open, 0.16);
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
                let Some(span) = self.span(entry, l) else {
                    continue;
                };
                let (x1, x2, starts, ends) = (span.x1, span.x2, span.starts, span.ends);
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

    /// Where a line runs on this line of music. `None` when it is not on it
    /// or its events are not on this staff.
    fn span(&self, entry: usize, l: &notare_model::Line) -> Option<Span> {
        let mut a = *self.geoms.get(&(entry, l.from.clone()))?;
        let mut b = *self.geoms.get(&(entry, l.to.clone()))?;
        // Ends that are not at a note: partway through one, or at the edge of
        // the section.
        let partway = |id: &str, after: Option<Fraction>| {
            let at = self.event(entry, id)?.at + after?;
            self.engraver.point(self.lines, entry, at)
        };
        let from = if l.from_previous {
            self.engraver.entry_start(self.lines, entry)
        } else {
            partway(&l.from, l.from_after)
        };
        let to = if l.into_next {
            let end = self.engraver.entry_end(self.lines, entry);
            end.map(|(line, x)| (line, x - 0.3))
        } else {
            partway(&l.to, l.to_after)
        };
        for (g, place) in [(&mut a, from), (&mut b, to)] {
            if let Some((line, x)) = place {
                *g = EvGeom {
                    line,
                    x,
                    head_w: 0.0,
                    left: x,
                    right: x,
                    ..*g
                };
            }
        }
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
        Some(Span {
            a,
            b,
            x1,
            x2,
            starts: a.line == self.li && !l.from_previous,
            ends: b.line == self.li && !l.into_next,
        })
    }

    /// A stored event of this staff.
    fn event(&self, entry: usize, id: &str) -> Option<&notare_model::Event> {
        let section = self.engraver.order[entry].section;
        let voices = &section.staves.get(&self.staff.staff.id)?.voices;
        voices.iter().flatten().find(|e| e.id == id)
    }

    /// The height a line meets an event at: that of the note it names, or the
    /// middle of the chord.
    fn note_y(&self, entry: usize, event: &str, note: Option<&String>, g: &EvGeom) -> f32 {
        let named = note.and_then(|id| {
            let e = self.event(entry, event)?;
            let i = e.notes.iter().position(|n| n.id.as_ref() == Some(id))?;
            self.heads
                .iter()
                .find(|h| h.0 == (entry, event.to_owned(), i))
                .map(|h| h.1)
        });
        named.unwrap_or((g.top + g.bottom) / 2.0)
    }
}

/// Where a line runs on one line of music.
struct Span {
    /// The events at its ends, or the places standing for them.
    a: EvGeom,
    b: EvGeom,
    /// The x range it covers here.
    x1: f32,
    x2: f32,
    /// It starts here, and it ends here.
    starts: bool,
    ends: bool,
}

/// A fingering centered on `x`: digits in the music font, anything else as
/// text.
fn draw_fingering(out: &mut Out, finger: &str, x: f32, y: f32) {
    let glyphs: Option<Vec<_>> = finger
        .chars()
        .map(|c| {
            Some(match c {
                '0' => metrics::FINGERING_0,
                '1' => metrics::FINGERING_1,
                '2' => metrics::FINGERING_2,
                '3' => metrics::FINGERING_3,
                '4' => metrics::FINGERING_4,
                '5' => metrics::FINGERING_5,
                _ => return None,
            })
        })
        .collect();
    let Some(glyphs) = glyphs else {
        out.text(finger, x, y, 1.2, Align::Center, TextStyle::Plain);
        return;
    };
    let mut gx = x - glyphs.iter().map(|g| g.advance).sum::<f32>() / 2.0;
    for g in glyphs {
        out.glyph(g, gx, y);
        gx += g.advance;
    }
}

/// Whether every word of an expression is dynamic letters (`mf`, `sfz`).
pub(crate) fn is_dynamic(text: &str) -> bool {
    let mut words = text.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| smufl::dynamic_glyphs(w).is_some())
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
