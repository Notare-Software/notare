//! Where everything is on the page, for an editor that turns a click into a
//! staff, a bar, a note or a mark.

use notare_model::Fraction;

use crate::draw::Engraver;
use crate::engrave::{GeomMap, LinePlan};

/// Where things are in a layout, for the editor's hit testing: staves, bars
/// and events, in staff spaces like the display list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorMap {
    /// Every staff on every line.
    pub staves: Vec<StaffBox>,
    /// Every bar on every line.
    pub bars: Vec<BarBox>,
    /// Every event drawn, except grace notes. A rest that only fills a gap
    /// has a [`notare_engine::bars::gap_rest_id`].
    pub events: Vec<EventBox>,
    /// Every notehead of those events.
    pub notes: Vec<NoteBox>,
    /// Every text, line, clef and signature that can be selected.
    pub marks: Vec<MarkBox>,
}

/// Something drawn that is not a note, by what it is in its section.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkRef {
    /// A text, by id.
    Text(String),
    /// A line, by id.
    Line(String),
    /// The key signature at a position.
    Key(Fraction),
    /// The time signature at a position.
    Time(Fraction),
    /// The tempo mark at a position.
    Tempo(Fraction),
    /// The staff's clef at a position.
    Clef(Fraction),
    /// The Rehearsal Mark at a position.
    RehearsalMark(Fraction),
    /// The Chord Symbol at a position.
    Chord(Fraction),
    /// The change of instrument of the staff's player at a position.
    Instrument(Fraction),
    /// The label of a cue on the staff, by id.
    Cue(String),
}

/// Where a [`MarkRef`] is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkBox {
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// The staff it is drawn on: the top one for system marks.
    pub staff: String,
    /// What it is.
    pub what: MarkRef,
    /// Left edge.
    pub left: f32,
    /// Top edge.
    pub top: f32,
    /// Right edge.
    pub right: f32,
    /// Bottom edge.
    pub bottom: f32,
}

/// One staff on one line.
#[derive(Debug, Clone, PartialEq)]
pub struct StaffBox {
    /// Line index.
    pub line: usize,
    /// Instrument id.
    pub instrument: String,
    /// Staff id.
    pub staff: String,
    /// y of the top staff line, or of where it would be on a staff with fewer
    /// than five lines, which are in the middle of that space.
    pub top: f32,
    /// From there to the bottom staff line: 4, or more on a tab staff.
    pub height: f32,
    /// The clef at the start of the line.
    pub clef: notare_model::Clef,
}

/// One bar on one line.
#[derive(Debug, Clone, PartialEq)]
pub struct BarBox {
    /// Line index.
    pub line: usize,
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// Section time of the bar's start.
    pub start: Fraction,
    /// Section time of the bar's end.
    pub end: Fraction,
    /// x of the barline before it.
    pub left: f32,
    /// x of the barline after it.
    pub right: f32,
    /// Section time to x for each rhythmic column, ending with the bar end.
    pub columns: Vec<(Fraction, f32)>,
}

impl BarBox {
    /// x of a section-time position in the bar.
    pub fn x(&self, at: Fraction) -> f32 {
        let cols = &self.columns;
        match cols.iter().position(|c| c.0 >= at) {
            None => self.right,
            Some(0) => cols[0].1,
            Some(i) if cols[i].0 == at => cols[i].1,
            Some(i) => {
                let (a0, x0) = cols[i - 1];
                let (a1, x1) = cols[i];
                let t = ((at - a0).to_f64() / (a1 - a0).to_f64()) as f32;
                x0 + (x1 - x0) * t
            }
        }
    }
}

/// One notehead.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteBox {
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// Staff id.
    pub staff: String,
    /// Event id.
    pub event: String,
    /// Its place in the event's notes.
    pub note: usize,
    /// Left edge.
    pub left: f32,
    /// Top edge.
    pub top: f32,
    /// Right edge.
    pub right: f32,
    /// Bottom edge.
    pub bottom: f32,
}

/// One drawn event.
#[derive(Debug, Clone, PartialEq)]
pub struct EventBox {
    /// Arrangement entry index (in performance order).
    pub entry: usize,
    /// Staff id.
    pub staff: String,
    /// Event id.
    pub id: String,
    /// Left edge of the notehead or rest.
    pub x: f32,
    /// Width of the notehead or rest.
    pub width: f32,
    /// Top of the highest notehead.
    pub top: f32,
    /// Bottom of the lowest notehead.
    pub bottom: f32,
}

impl Engraver<'_, '_> {
    /// Staves, bars and events for the editor's hit testing.
    pub(crate) fn editor_map(
        &self,
        lines: &[LinePlan],
        staff_tops: &[Vec<(usize, f32)>],
        geoms: &[GeomMap],
    ) -> EditorMap {
        let mut map = EditorMap::default();
        for (li, line) in lines.iter().enumerate() {
            for &(s, top) in &staff_tops[li] {
                let st = &self.staves[s];
                let first = &self.bars[line.from];
                map.staves.push(StaffBox {
                    line: li,
                    instrument: st.inst.id.clone(),
                    staff: st.staff.id.clone(),
                    top,
                    height: st.shape().height(),
                    clef: st.clef_at(first.section, first.start()),
                });
                for ((entry, id), g) in &geoms[s] {
                    if g.line != li {
                        continue;
                    }
                    map.events.push(EventBox {
                        entry: *entry,
                        staff: st.staff.id.clone(),
                        id: id.clone(),
                        x: g.x,
                        width: g.head_w,
                        top: top + g.top,
                        bottom: top + g.bottom,
                    });
                }
            }
            for b in line.from..line.to {
                let bar = &self.bars[b];
                let n = bar.cols.len();
                let columns = bar
                    .cols
                    .iter()
                    .enumerate()
                    .map(|(i, &(at, _))| {
                        let x = if i + 1 == n {
                            line.end_x(self.bars, b)
                        } else {
                            line.x(self.bars, b, at)
                        };
                        (at, x)
                    })
                    .collect();
                map.bars.push(BarBox {
                    line: li,
                    entry: bar.entry_index,
                    start: bar.start(),
                    end: bar.end(),
                    left: line.bar_x[b - line.from],
                    right: line.end_x(self.bars, b),
                    columns,
                });
            }
        }
        map.events.sort_by(|a, b| {
            (a.entry, &a.staff, a.x)
                .partial_cmp(&(b.entry, &b.staff, b.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        map
    }
}
