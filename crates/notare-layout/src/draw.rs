//! Draws every line: the music first, then the marks around it, then the
//! staves stacked down the page.

use notare_engine::tempo::TempoMap;
use notare_model::{Fraction, Score};

use crate::cues::CueMusic;
use crate::curves::SlurCurve;
use crate::display::{DISPLAY_LIST_VERSION, DisplayList, Item};
use crate::editor_map::{EditorMap, MarkBox, NoteBox};
use crate::engrave::{GeomMap, LinePlan, Seq, TupletMark};
use crate::out::Out;
use crate::prepare::{BarPlan, StaffRef};
use crate::timeline::{LineBox, Timeline};
use crate::{LayoutMode, Options, check, engrave, marks};

/// A layout being made: the score, what to show of it, and its bars.
pub(crate) struct Engraver<'a, 'b> {
    pub(crate) score: &'a Score,
    pub(crate) options: &'b Options,
    pub(crate) staves: &'b [StaffRef<'a>],
    pub(crate) bars: &'b [BarPlan<'a>],
    pub(crate) order: &'b [notare_engine::PerformedEntry<'a>],
    pub(crate) tempo: &'b TempoMap,
    pub(crate) mode: LayoutMode,
}

const TOP_MARGIN: f32 = 1.0;
const LINE_GAP: f32 = 2.5;
const STAFF_GAP: f32 = 1.5;
/// From the bottom of a staff to the top of the next.
const MIN_STAFF_GAP: f32 = 4.0;

impl Engraver<'_, '_> {
    /// The display list, the timeline and the editor map of the lines.
    pub(crate) fn draw(
        &mut self,
        lines: &[LinePlan],
        checks: Option<&mut Vec<check::StaffCheck>>,
    ) -> (DisplayList, Timeline, EditorMap) {
        let ns = self.staves.len();
        // Pass 1: the music of every staff on every line.
        let mut outs: Vec<Vec<Out>> = Vec::with_capacity(lines.len());
        let mut geoms: Vec<GeomMap> = vec![GeomMap::new(); ns];
        let mut seqs: Vec<[Vec<Seq>; 4]> = (0..ns).map(|_| Default::default()).collect();
        let mut tuplets: Vec<Vec<TupletMark>> = vec![Vec::new(); ns];
        let mut cues: Vec<CueMusic> = (0..ns).map(|s| self.cue_music(lines, s)).collect();
        for (li, line) in lines.iter().enumerate() {
            let mut row = Vec::new();
            for s in 0..ns {
                let mut out = Out::default();
                engrave::engrave_staff(
                    &mut out,
                    self.bars,
                    line,
                    li,
                    s,
                    &self.staves[s],
                    &mut geoms[s],
                    &mut seqs[s],
                    &mut tuplets[s],
                    self.options,
                    cues[s].on_line(li),
                );
                row.push(out);
            }
            outs.push(row);
        }
        // Pass 2: ties, slurs, tuplets outside the slurs, and everything
        // above and below the staves.
        for s in 0..ns {
            if self.staves[s].frets_only() {
                continue;
            }
            self.ties(&mut outs, lines, s, &seqs[s]);
            let slurs = self.slurs(&mut outs, lines, s, &geoms[s]);
            draw_tuplets(&mut outs, s, &mut tuplets[s], &slurs);
            for (li, row) in outs.iter_mut().enumerate() {
                if let Some(small) = cues[s].take(li) {
                    small.append_to(&mut row[s], 0.0, 0.0);
                }
            }
            // Notes that are stored as cues have their marks like any other.
            let small = cues[s].geoms.iter();
            let stored = small.filter(|((entry, id), _)| self.stored_on(s, *entry, id));
            geoms[s].extend(stored.map(|(key, g)| (key.clone(), *g)));
        }
        let mut music: Vec<Vec<usize>> = vec![vec![0; ns]; lines.len()];
        for (li, line) in lines.iter().enumerate() {
            for s in 0..ns {
                if !line.staves.contains(&s) {
                    continue;
                }
                let out = &mut outs[li][s];
                music[li][s] = out.ink.len();
                if self.staves[s].frets_only() {
                    // The staff it follows has the marks on the notes.
                    self.rows(
                        out,
                        lines,
                        li,
                        s,
                        &GeomMap::new(),
                        &[],
                        &CueMusic::default(),
                    );
                } else {
                    self.rows(out, lines, li, s, &geoms[s], &seqs[s][0], &cues[s]);
                }
            }
            if let Some(&top) = line.staves.first() {
                self.system_rows(&mut outs[li][top], line, li);
            }
        }

        let stack = self.stack(lines, outs, &geoms, &music, checks);
        let width = lines.iter().map(|l| l.right).fold(0.0, f32::max) + 0.5;
        let timeline = self.timeline(lines, stack.boxes);
        let map = EditorMap {
            marks: stack.marks,
            notes: stack.notes,
            ..self.editor_map(lines, &stack.staff_tops, &geoms)
        };
        (
            DisplayList {
                version: DISPLAY_LIST_VERSION,
                width,
                height: stack.height,
                items: stack.items,
            },
            timeline,
            map,
        )
    }

    /// Puts the staves of every line under each other, and the lines too.
    /// `music` counts the ink boxes of each staff that are its music.
    fn stack(
        &self,
        lines: &[LinePlan],
        mut outs: Vec<Vec<Out>>,
        geoms: &[GeomMap],
        music: &[Vec<usize>],
        mut checks: Option<&mut Vec<check::StaffCheck>>,
    ) -> Stack {
        let mut list_out = Out::default();
        let mut marks = Vec::new();
        let mut notes = Vec::new();
        let mut y = TOP_MARGIN;
        let mut boxes = Vec::new();
        let mut staff_tops: Vec<Vec<(usize, f32)>> = Vec::new();
        for (li, line) in lines.iter().enumerate() {
            let mut tops = Vec::new();
            let mut line_top = f32::INFINITY;
            let mut line_bottom: f32 = y;
            let mut prev: Option<(f32, f32)> = None; // (staff bottom, bottom bound)
            for &s in &line.staves {
                let out = &outs[li][s];
                let t = out.top.unwrap_or(0.0).min(0.0);
                let height = self.staves[s].shape().height();
                let b = out.bottom.unwrap_or(height).max(height);
                let top = match prev {
                    None => y - t,
                    Some((staff, bound)) => (bound + STAFF_GAP - t).max(staff + MIN_STAFF_GAP),
                };
                line_top = line_top.min(top + t);
                line_bottom = line_bottom.max(top + b);
                prev = Some((top + height, top + b));
                tops.push((s, top));
            }
            for &(s, top) in &tops {
                if let Some(checks) = checks.as_deref_mut() {
                    checks.push(check::StaffCheck::new(&outs[li][s], music[li][s], top));
                }
                let mut out = std::mem::take(&mut outs[li][s]);
                for (entry, what, r) in std::mem::take(&mut out.refs) {
                    marks.push(MarkBox {
                        entry,
                        staff: self.staves[s].staff.id.clone(),
                        what,
                        left: r.x0,
                        top: top + r.y0,
                        right: r.x1,
                        bottom: top + r.y1,
                    });
                }
                notes.extend(std::mem::take(&mut out.heads).into_iter().map(|h| NoteBox {
                    entry: h.entry,
                    staff: self.staves[s].staff.id.clone(),
                    event: h.event,
                    note: h.note,
                    left: h.rect.x0,
                    top: top + h.rect.y0,
                    right: h.rect.x1,
                    bottom: top + h.rect.y1,
                }));
                out.append_to(&mut list_out, 0.0, top);
            }
            self.wide_arpeggios(&mut list_out, li, &tops, geoms);
            self.connect(&mut list_out, line, &tops);
            boxes.push(LineBox {
                top: line_top,
                bottom: line_bottom,
                left: line.left,
                right: line.right,
            });
            staff_tops.push(tops);
            y = line_bottom + LINE_GAP;
        }
        Stack {
            items: list_out.items,
            height: y - LINE_GAP + TOP_MARGIN,
            marks,
            notes,
            boxes,
            staff_tops,
        }
    }
}

impl Engraver<'_, '_> {
    /// Arpeggio signs that go on to another staff, on line `li` with its
    /// staves at `tops`.
    fn wide_arpeggios(&self, out: &mut Out, li: usize, tops: &[(usize, f32)], geoms: &[GeomMap]) {
        for (entry, performed) in self.order.iter().enumerate() {
            let section = performed.section;
            for &(s, top) in tops {
                let Some(content) = section.staves.get(&self.staves[s].staff.id) else {
                    continue;
                };
                for event in content.voices.iter().flatten() {
                    let Some(arpeggio) = &event.arpeggio else {
                        continue;
                    };
                    let Some(to_staff) = &arpeggio.to_staff else {
                        continue;
                    };
                    let on_line = |s: usize, id: &str| {
                        geoms[s]
                            .get(&(entry, id.to_owned()))
                            .filter(|g| g.line == li && !g.is_rest)
                    };
                    let Some(g) = on_line(s, &event.id) else {
                        continue;
                    };
                    let (mut left, mut y0, mut y1) = (g.left, top + g.top, top + g.bottom);
                    let other = tops
                        .iter()
                        .find(|t| self.staves[t.0].staff.id == *to_staff)
                        .zip(section.staves.get(to_staff));
                    if let Some((&(s, top), content)) = other {
                        let there = content.voices.iter().flatten();
                        for e in there.filter(|e| e.at == event.at && e.grace.is_none()) {
                            if let Some(g) = on_line(s, &e.id) {
                                left = left.min(g.left);
                                y0 = y0.min(top + g.top);
                                y1 = y1.max(top + g.bottom);
                            }
                        }
                    }
                    marks::draw_arpeggio(out, arpeggio.kind, left, y0, y1);
                }
            }
        }
    }

    /// The line a place in an arrangement entry is on, and its x.
    pub(crate) fn point(
        &self,
        lines: &[LinePlan],
        entry: usize,
        at: Fraction,
    ) -> Option<(usize, f32)> {
        let b = self.bar_of(entry, at)?;
        let li = lines.iter().position(|l| l.from <= b && b < l.to)?;
        Some((li, lines[li].x(self.bars, b, at)))
    }

    /// The left edge of an arrangement entry's music.
    pub(crate) fn entry_start(&self, lines: &[LinePlan], entry: usize) -> Option<(usize, f32)> {
        let b = self.bars.iter().position(|b| b.entry_index == entry)?;
        let li = lines.iter().position(|l| l.from <= b && b < l.to)?;
        let line = &lines[li];
        let x = if b == line.from {
            line.left + line.header - 0.5
        } else {
            line.content_x(self.bars, b)
        };
        Some((li, x))
    }

    /// The barline at the end of an arrangement entry.
    pub(crate) fn entry_end(&self, lines: &[LinePlan], entry: usize) -> Option<(usize, f32)> {
        let b = self.bars.iter().rposition(|b| b.entry_index == entry)?;
        let li = lines.iter().position(|l| l.from <= b && b < l.to)?;
        Some((li, lines[li].end_x(self.bars, b)))
    }
}

/// The lines of a layout, stacked down the page.
struct Stack {
    items: Vec<Item>,
    height: f32,
    marks: Vec<MarkBox>,
    notes: Vec<NoteBox>,
    boxes: Vec<LineBox>,
    /// The staves on each line, with where their top line is.
    staff_tops: Vec<Vec<(usize, f32)>>,
}

/// Draws the tuplets of staff `s`, outside its slurs.
pub(crate) fn draw_tuplets(
    outs: &mut [Vec<Out>],
    s: usize,
    tuplets: &mut [TupletMark],
    slurs: &[SlurCurve],
) {
    for mark in tuplets {
        // Move the bracket out past any slur on its side beneath it.
        for slur in slurs
            .iter()
            .filter(|c| c.line == mark.line && c.above == mark.up)
        {
            for &(x, y) in &slur.points {
                if x < mark.x0 - 0.3 || x > mark.x1 + 0.3 {
                    continue;
                }
                mark.y = if mark.up {
                    mark.y.min(y - 1.0)
                } else {
                    mark.y.max(y + 1.6)
                };
            }
        }
        mark.draw(&mut outs[mark.line][s]);
    }
}
