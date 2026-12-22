//! Draws every line: the music first, then the marks around it, then the
//! staves stacked down the page.

use notare_engine::tempo::TempoMap;
use notare_model::Score;

use crate::curves::SlurCurve;
use crate::display::{DISPLAY_LIST_VERSION, DisplayList, Item};
use crate::editor_map::{EditorMap, MarkBox};
use crate::engrave::{GeomMap, LinePlan, Seq, TupletMark};
use crate::out::Out;
use crate::prepare::{BarPlan, StaffRef};
use crate::timeline::{LineBox, Timeline};
use crate::{LayoutMode, Options, check, engrave};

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
const MIN_STAFF_DISTANCE: f32 = 8.0;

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
                );
                row.push(out);
            }
            outs.push(row);
        }
        // Pass 2: ties, slurs, tuplets outside the slurs, and everything
        // above and below the staves.
        for s in 0..ns {
            self.ties(&mut outs, lines, s, &seqs[s]);
            let slurs = self.slurs(&mut outs, lines, s, &geoms[s]);
            draw_tuplets(&mut outs, s, &mut tuplets[s], &slurs);
        }
        let mut music: Vec<Vec<usize>> = vec![vec![0; ns]; lines.len()];
        for (li, line) in lines.iter().enumerate() {
            for s in 0..ns {
                if !line.staves.contains(&s) {
                    continue;
                }
                let out = &mut outs[li][s];
                music[li][s] = out.ink.len();
                self.rows(out, lines, li, s, &geoms[s], &seqs[s][0]);
            }
            if let Some(&top) = line.staves.first() {
                self.system_rows(&mut outs[li][top], line, li);
            }
        }

        let stack = self.stack(lines, outs, &music, checks);
        let width = lines.iter().map(|l| l.right).fold(0.0, f32::max) + 0.5;
        let timeline = self.timeline(lines, stack.boxes);
        let map = EditorMap {
            marks: stack.marks,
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
        music: &[Vec<usize>],
        mut checks: Option<&mut Vec<check::StaffCheck>>,
    ) -> Stack {
        let mut list_out = Out::default();
        let mut marks = Vec::new();
        let mut y = TOP_MARGIN;
        let mut boxes = Vec::new();
        let mut staff_tops: Vec<Vec<(usize, f32)>> = Vec::new();
        for (li, line) in lines.iter().enumerate() {
            let mut tops = Vec::new();
            let mut line_top = f32::INFINITY;
            let mut line_bottom: f32 = y;
            let mut prev: Option<(f32, f32)> = None; // (staff top, bottom bound)
            for &s in &line.staves {
                let out = &outs[li][s];
                let t = out.top.unwrap_or(0.0).min(0.0);
                let b = out.bottom.unwrap_or(4.0).max(4.0);
                let top = match prev {
                    None => y - t,
                    Some((ptop, pbottom)) => {
                        (pbottom + STAFF_GAP - t).max(ptop + MIN_STAFF_DISTANCE)
                    }
                };
                line_top = line_top.min(top + t);
                line_bottom = line_bottom.max(top + b);
                prev = Some((top, top + b));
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
                out.append_to(&mut list_out, 0.0, top);
            }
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
            boxes,
            staff_tops,
        }
    }
}

/// The lines of a layout, stacked down the page.
struct Stack {
    items: Vec<Item>,
    height: f32,
    marks: Vec<MarkBox>,
    boxes: Vec<LineBox>,
    /// The staves on each line, with where their top line is.
    staff_tops: Vec<Vec<(usize, f32)>>,
}

/// Draws the tuplets of staff `s`, outside its slurs.
fn draw_tuplets(outs: &mut [Vec<Out>], s: usize, tuplets: &mut [TupletMark], slurs: &[SlurCurve]) {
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
