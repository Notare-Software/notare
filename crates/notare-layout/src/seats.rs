//! Where the noteheads, accidentals and dots of one moment sit beside each
//! other: the 2nds of a chord, and the voices that share a staff (rules N1 to
//! N5 of `docs/layout-rules.md`).

use notare_model::{Fraction, Notehead, TimeSignature};

use crate::engrave::{STEM, beam_groups, group_stem_up, head_glyph, heads_width};
use crate::metrics as m;
use crate::prepare::{DNote, Ev, GHOST_ROOM, note_value};

/// Between the noteheads of two voices that stand side by side.
const VOICE_GAP: f32 = 0.15;
/// The same beside a note without a stem, which must not seem to have one.
const WHOLE_GAP: f32 = 0.25;
/// Between a notehead and its first dot, and from one dot to the next.
const DOT_GAP: f32 = 0.4;
const DOT_STEP: f32 = 0.5;
/// Between an accidental and the noteheads, and between two accidentals.
const ACCIDENTAL_GAP: f32 = 0.25;
const ACCIDENTAL_STEP: f32 = 0.1;
/// Accidentals closer than this, in half spaces, cannot share a column.
const ACCIDENTAL_REACH: i32 = 6;

/// Where the parts of an event sit. Every x is measured from the event's own
/// x, which is `dx` right of its column.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seat {
    /// How far the event moves right to stay clear of another voice.
    pub dx: f32,
    /// Left and right edge of each notehead, from the lowest up.
    pub heads: Vec<(f32, f32)>,
    /// Left edge of each note's accidental, with its brackets.
    pub accidentals: Vec<Option<f32>>,
    /// Left edge of the first dot, and the positions that get dots.
    pub dots_x: f32,
    pub dot_rows: Vec<i32>,
    /// The edges of all of it.
    pub left: f32,
    pub right: f32,
    /// A notehead at this moment is not in its usual place.
    pub displaced: bool,
}

impl Seat {
    /// Left edge of the noteheads.
    pub fn heads_left(&self) -> f32 {
        self.heads.iter().map(|h| h.0).fold(0.0, f32::min)
    }
}

/// The notes of a chord that go to the other side of the stem, for positions
/// from the lowest up. The lower note of a 2nd is always on the left.
pub(crate) fn flipped(positions: &[i32], up: bool) -> Vec<bool> {
    let mut out = vec![false; positions.len()];
    let step = |i: usize, before: usize, out: &mut Vec<bool>| {
        out[i] = (positions[i] - positions[before]).abs() <= 1 && !out[before];
    };
    if up {
        (1..positions.len()).for_each(|i| step(i, i - 1, &mut out));
    } else {
        (1..positions.len())
            .rev()
            .for_each(|i| step(i - 1, i, &mut out));
    }
    out
}

/// Puts accidentals, given as (position, width) from the highest down, in
/// columns left of `edge`. Returns the left edge of each. The highest is
/// closest to the notes.
pub(crate) fn stack(accidentals: &[(i32, f32)], edge: f32) -> Vec<f32> {
    let mut placed: Vec<(i32, f32, f32)> = Vec::new();
    for &(pos, width) in accidentals {
        let near: Vec<_> = placed
            .iter()
            .filter(|p| (p.0 - pos).abs() < ACCIDENTAL_REACH)
            .copied()
            .collect();
        let mut edges: Vec<f32> = near.iter().map(|p| p.1 - ACCIDENTAL_STEP).collect();
        edges.push(edge);
        edges.sort_by(|a, b| b.total_cmp(a));
        let free = |right: f32| {
            near.iter()
                .all(|p| right <= p.1 - ACCIDENTAL_STEP + 1e-4 || right - width >= p.2)
        };
        // Left of all of them is always free.
        let right = edges.into_iter().find(|e| free(*e)).unwrap_or(edge);
        placed.push((pos, right - width, right));
    }
    placed.into_iter().map(|p| p.1).collect()
}

/// The accidental of a note, and its width with brackets.
pub(crate) fn accidental(note: &DNote) -> Option<(m::GlyphMetrics, bool, f32)> {
    let (alter, courtesy) = note.accidental?;
    let glyph = match alter {
        -2 => m::DOUBLE_FLAT,
        -1 => m::FLAT,
        0 => m::NATURAL,
        1 => m::SHARP,
        _ => m::DOUBLE_SHARP,
    };
    let brackets = if courtesy {
        m::PAREN_LEFT.advance + m::PAREN_RIGHT.advance
    } else {
        0.0
    };
    Some((glyph, courtesy, glyph.advance + brackets))
}

/// Whether the voices of a bar have their stems on opposite sides.
pub(crate) fn several_voices(cell: &[Ev<'_>]) -> bool {
    cell.iter().any(|e| e.voice > 0 && !e.is_rest())
}

/// One event while its moment is worked out.
struct Block {
    /// Its place in the cell.
    index: usize,
    up: bool,
    value: Fraction,
    dots: u32,
    positions: Vec<i32>,
    heads: Vec<(f32, f32)>,
    /// Room for the brackets of its noteheads.
    ghost: f32,
    dx: f32,
    dots_x: f32,
    dot_rows: Vec<i32>,
}

impl Block {
    fn new(ev: &Ev<'_>, index: usize, up: bool) -> Block {
        let (value, dots) = note_value(ev.written);
        let shapes: Vec<Notehead> = if ev.slash {
            vec![Notehead::Slash]
        } else {
            ev.notes.iter().map(|n| n.head).collect()
        };
        let positions: Vec<i32> = if ev.slash {
            vec![4]
        } else {
            ev.notes.iter().map(|n| n.pos).collect()
        };
        let widest = if ev.slash {
            head_glyph(Notehead::Slash, value).map_or(0.0, |g| g.advance)
        } else {
            heads_width(&ev.notes, value)
        };
        let heads = shapes
            .iter()
            .zip(flipped(&positions, up))
            .map(|(&shape, flipped)| {
                let own = head_glyph(shape, value).map_or(widest, |g| g.advance);
                // Heads of several widths line up at the stem.
                let left = match (up, flipped) {
                    (true, false) => widest - own,
                    (true, true) => widest - STEM,
                    (false, false) => 0.0,
                    (false, true) => STEM - own,
                };
                (left, left + own)
            })
            .collect();
        let ghost = ev.notes.iter().any(|n| n.ghost);
        Block {
            index,
            up,
            value,
            dots,
            positions,
            heads,
            ghost: if ghost { GHOST_ROOM } else { 0.0 },
            dx: 0.0,
            dots_x: 0.0,
            dot_rows: Vec::new(),
        }
    }

    fn whole(&self) -> bool {
        self.value >= Fraction::new(1, 1)
    }

    fn left(&self) -> f32 {
        self.heads.iter().map(|h| h.0).fold(0.0, f32::min) - self.ghost
    }

    fn right(&self) -> f32 {
        self.heads.iter().map(|h| h.1).fold(0.0, f32::max) + self.ghost
    }

    /// The width of the dots, from the edge of the noteheads.
    fn dots_width(&self) -> f32 {
        if self.dots == 0 {
            0.0
        } else {
            DOT_GAP + DOT_STEP * self.dots as f32
        }
    }

    /// Pairs of noteheads of two events that touch or overlap in height.
    fn close<'b>(&'b self, other: &'b Block) -> impl Iterator<Item = (usize, usize)> + 'b {
        let theirs = move |i: usize| (0..other.positions.len()).map(move |j| (i, j));
        (0..self.positions.len())
            .flat_map(theirs)
            .filter(|&(i, j)| (self.positions[i] - other.positions[j]).abs() <= 1)
    }

    /// Whether the two can stand in one column, sharing the noteheads they
    /// have in common.
    fn fits(&self, other: &Block, cell: &[Ev<'_>]) -> bool {
        self.close(other).all(|(i, j)| {
            let (a, b) = (self.heads[i], other.heads[j]);
            if a.1 <= b.0 || b.1 <= a.0 {
                return true;
            }
            let (ea, eb) = (&cell[self.index], &cell[other.index]);
            let same_note = match (ea.notes.get(i), eb.notes.get(j)) {
                (Some(a), Some(b)) => a.pitch == b.pitch && a.head == b.head && a.ghost == b.ghost,
                (None, None) => true,
                _ => false,
            };
            let half = Fraction::new(1, 2);
            same_note
                && a == b
                && self.dots == other.dots
                && !self.whole()
                && !other.whole()
                && (self.value >= half) == (other.value >= half)
        })
    }

    /// The least `dx` that puts the event right of `other`.
    fn beside(&self, other: &Block) -> f32 {
        let gap = if self.whole() || other.whole() {
            WHOLE_GAP
        } else {
            VOICE_GAP
        } + self.ghost
            + other.ghost;
        let heads = other
            .close(self)
            .map(|(i, j)| other.dx + other.heads[i].1 + gap - self.heads[j].0);
        // Dots of the other one alone stay next to it, in between.
        let dots = other.dot_rows.iter().flat_map(|row| {
            let near = self.positions.iter().zip(&self.heads);
            near.filter(move |(pos, _)| self.dots == 0 && (row - **pos).abs() <= 1)
                .map(|(_, head)| {
                    other.dx + other.right() + other.dots_width() + VOICE_GAP - head.0 + self.ghost
                })
        });
        heads.chain(dots).fold(0.0, f32::max)
    }
}

/// Works out the seats of every event of a staff in one bar.
pub(crate) fn assign(cell: &mut [Ev<'_>], time: TimeSignature, start: Fraction, bottom: i32) {
    let mut blocks = Vec::new();
    let several = several_voices(cell);
    let voices = cell.iter().map(|e| e.voice).max().map_or(0, |v| v + 1);
    for v in 0..voices {
        let indexes: Vec<usize> = (0..cell.len()).filter(|&i| cell[i].voice == v).collect();
        let events: Vec<&Ev<'_>> = indexes.iter().map(|&i| &cell[i]).collect();
        for group in beam_groups(&events, time, start) {
            let up = group_stem_up(&events, &group, several, v);
            for i in group {
                if !events[i].is_rest() {
                    blocks.push(Block::new(events[i], indexes[i], up));
                }
            }
        }
    }
    // The order of the voices stays within each moment.
    blocks.sort_by_key(|b| cell[b.index].at);
    let mut rest = blocks.as_mut_slice();
    while let Some(first) = rest.first() {
        let at = cell[first.index].at;
        let count = rest.iter().take_while(|b| cell[b.index].at == at).count();
        let (moment, after) = rest.split_at_mut(count);
        seat_moment(cell, moment, bottom);
        rest = after;
    }
}

/// Seats the events of all voices that start together.
fn seat_moment(cell: &mut [Ev<'_>], blocks: &mut [Block], bottom: i32) {
    seat_dot_rows(blocks, bottom);
    // The upper voice keeps its place and the lower one goes right of it. The
    // other way around where they cross, so that no stem runs through a note.
    if let [upper, lower, ..] = blocks
        && upper.up
        && !lower.up
        && upper.positions.first() < lower.positions.last()
        && !upper.fits(lower, cell)
    {
        blocks.swap(0, 1);
    }
    for i in 1..blocks.len() {
        let (before, own) = blocks.split_at_mut(i);
        let own = &mut own[0];
        if before.iter().any(|b| b.dx > 0.0 || !own.fits(b, cell)) {
            own.dx = before.iter().map(|b| own.beside(b)).fold(0.0, f32::max);
        }
    }
    let moved = blocks.iter().any(|b| b.dx > 0.0);
    let displaced = moved
        || blocks
            .iter()
            .any(|b| flipped(&b.positions, b.up).contains(&true));

    // Dots line up right of everything when the notes on the right have them.
    let last = blocks
        .iter()
        .max_by(|a, b| (a.dx + a.right()).total_cmp(&(b.dx + b.right())));
    let edge = last
        .filter(|b| moved && b.dots > 0)
        .map(|b| b.dx + b.right());
    for block in blocks.iter_mut() {
        block.dots_x = edge.map_or(block.right(), |edge| edge - block.dx) + DOT_GAP;
    }

    // Accidentals go left of all the noteheads, whichever voice they are in.
    let left = |b: &Block| b.dx + b.left();
    let edge = blocks.iter().map(left).fold(f32::INFINITY, f32::min);
    // (position, alteration, width, block, note), from the highest down.
    let mut wanted: Vec<(i32, i8, f32, usize, usize)> = Vec::new();
    for (b, block) in blocks.iter().enumerate() {
        for (n, note) in cell[block.index].notes.iter().enumerate() {
            if let (Some((_, _, width)), Some((alter, _))) = (accidental(note), note.accidental) {
                wanted.push((note.pos, alter, width, b, n));
            }
        }
    }
    wanted.sort_by_key(|w| std::cmp::Reverse((w.0, w.1)));
    // One that two voices share is drawn in one place.
    let mut columns: Vec<(i32, i8, f32)> = Vec::new();
    for w in &wanted {
        match columns.last_mut().filter(|c| (c.0, c.1) == (w.0, w.1)) {
            Some(same) => same.2 = same.2.max(w.2),
            None => columns.push((w.0, w.1, w.2)),
        }
    }
    let sizes: Vec<(i32, f32)> = columns.iter().map(|c| (c.0, c.2)).collect();
    let lefts = stack(&sizes, edge - ACCIDENTAL_GAP);
    let accidental_x = |b: usize, n: usize| {
        let w = wanted.iter().find(|w| (w.3, w.4) == (b, n))?;
        let column = columns.iter().position(|c| (c.0, c.1) == (w.0, w.1))?;
        Some(lefts[column] + columns[column].2 - w.2)
    };

    let all_left = lefts.iter().copied().fold(edge, f32::min);
    let block_right = |b: &Block| {
        let dots = if b.dots > 0 {
            b.dots_x - DOT_GAP + b.dots_width()
        } else {
            0.0
        };
        b.right().max(dots)
    };
    let all_right = blocks
        .iter()
        .map(|b| b.dx + block_right(b))
        .fold(0.0, f32::max);
    for (b, block) in blocks.iter().enumerate() {
        let count = cell[block.index].notes.len();
        let accidentals: Vec<Option<f32>> = (0..count)
            .map(|n| accidental_x(b, n).map(|x| x - block.dx))
            .collect();
        let own_left = accidentals.iter().flatten().copied();
        let (left, right) = if displaced {
            (all_left - block.dx, all_right - block.dx)
        } else {
            (own_left.fold(block.left(), f32::min), block_right(block))
        };
        cell[block.index].seat = Seat {
            dx: block.dx,
            heads: block.heads.clone(),
            accidentals,
            dots_x: block.dots_x,
            dot_rows: block.dot_rows.clone(),
            left,
            right,
            displaced,
        };
    }
}

/// Finds a space for every dot: a note's own space, or the one above a note
/// on a line. The one below it when a note of a 2nd has that already.
fn seat_dot_rows(blocks: &mut [Block], bottom: i32) {
    // (position, block) of every dotted note, notes in spaces first.
    let mut notes: Vec<(bool, i32, usize)> = Vec::new();
    for (b, block) in blocks.iter().enumerate().filter(|b| b.1.dots > 0) {
        let on_line = |pos: i32| (pos - bottom) % 2 == 0;
        notes.extend(block.positions.iter().map(|&p| (on_line(p), p, b)));
    }
    notes.sort_by_key(|n| (n.0, std::cmp::Reverse(n.1)));
    // (row, the position of the note it is for).
    let mut taken: Vec<(i32, i32)> = Vec::new();
    for (on_line, pos, b) in notes {
        let rows = if on_line {
            vec![pos + 1, pos - 1]
        } else {
            vec![pos]
        };
        let free = |row: &i32| taken.iter().all(|t| t.0 != *row || t.1 == pos);
        // In a cluster with more notes than spaces, some share a dot.
        if let Some(row) = rows.into_iter().find(free) {
            taken.push((row, pos));
            if !blocks[b].dot_rows.contains(&row) {
                blocks[b].dot_rows.push(row);
            }
        }
    }
    for block in blocks {
        block.dot_rows.sort_unstable();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notare_model::Pitch;

    const BLACK: f32 = m::NOTEHEAD_BLACK.advance;
    const HALF: f32 = m::NOTEHEAD_HALF.advance;

    fn note(pos: i32, accidental: Option<i8>) -> DNote {
        DNote {
            pos,
            pitch: Pitch::from_diatonic_index(30 + pos),
            accidental: accidental.map(|a| (a, false)),
            tie: false,
            index: 0,
            head: Notehead::Normal,
            ghost: false,
            stem: None,
            fret: None,
        }
    }

    /// A written value, and notes with their accidentals.
    type Written<'a> = ((i64, i64), &'a [(i32, Option<i8>)]);

    /// Seats events that start together, given as (written value, notes), the
    /// first in the upper voice.
    fn seats(events: &[Written<'_>]) -> Vec<Seat> {
        let start = Fraction::new(0, 1);
        let mut cell: Vec<Ev<'_>> = Vec::new();
        for (voice, ((num, den), notes)) in events.iter().enumerate() {
            let mut ev = Ev::rest(start, Fraction::new(*num, *den), false);
            ev.voice = voice;
            ev.notes = notes.iter().map(|n| note(n.0, n.1)).collect();
            cell.push(ev);
        }
        let time = TimeSignature {
            beats: 4,
            beat_type: 4,
            groups: Default::default(),
            symbol: None,
        };
        assign(&mut cell, time, start, 0);
        cell.into_iter().map(|ev| ev.seat).collect()
    }

    const QUARTER: (i64, i64) = (1, 4);

    #[test]
    fn the_lower_note_of_a_second_is_on_the_left() {
        assert_eq!(flipped(&[1, 2], true), [false, true]);
        assert_eq!(flipped(&[8, 9], false), [true, false]);
        // Clusters alternate from the note the stem starts at.
        assert_eq!(flipped(&[1, 2, 3], true), [false, true, false]);
        assert_eq!(flipped(&[1, 2, 3, 4], false), [true, false, true, false]);
        // F and F sharp stand side by side as well.
        assert_eq!(flipped(&[1, 1], true), [false, true]);
        assert_eq!(flipped(&[1, 3, 5], true), [false; 3]);
    }

    #[test]
    fn the_lower_voice_goes_right_of_the_upper_one() {
        let s = seats(&[(QUARTER, &[(3, None)]), (QUARTER, &[(2, None)])]);
        assert_eq!(s[0].dx, 0.0);
        assert!((s[1].dx - BLACK - VOICE_GAP).abs() < 1e-4);
        // A 3rd stays in one column.
        let s = seats(&[(QUARTER, &[(4, None)]), (QUARTER, &[(2, None)])]);
        assert_eq!((s[0].dx, s[1].dx), (0.0, 0.0));
        // Where they cross, the upper voice moves.
        let s = seats(&[(QUARTER, &[(2, None)]), (QUARTER, &[(3, None)])]);
        assert!(s[0].dx > BLACK && s[1].dx == 0.0);
    }

    #[test]
    fn voices_share_only_the_same_notehead() {
        let dx = |a, b| seats(&[(a, &[(2, None)]), (b, &[(2, None)])])[1].dx;
        assert_eq!(dx(QUARTER, QUARTER), 0.0);
        assert_eq!(dx(QUARTER, (1, 8)), 0.0);
        assert!(dx(QUARTER, (1, 2)) > BLACK);
        assert!(dx((1, 2), (3, 4)) > HALF);
        assert!(dx((1, 1), (1, 1)) > HALF);
    }

    #[test]
    fn every_dot_has_its_own_space() {
        let rows = |notes| seats(&[((3, 4), notes)])[0].dot_rows.clone();
        assert_eq!(rows(&[(1, None), (2, None)]), [1, 3]);
        assert_eq!(rows(&[(2, None), (3, None)]), [1, 3]);
        assert_eq!(rows(&[(2, None), (4, None)]), [3, 5]);
        // Right of both noteheads.
        let s = &seats(&[((3, 4), &[(1, None), (2, None)])])[0];
        assert!(s.dots_x > s.heads[1].1);
        // Between two voices both columns of dots are one.
        let s = seats(&[((3, 4), &[(4, None)]), ((3, 4), &[(3, None)])]);
        assert!((s[0].dots_x - s[1].dx - s[1].dots_x).abs() < 1e-4);
        assert_eq!(
            (&s[0].dot_rows[..], &s[1].dot_rows[..]),
            (&[5][..], &[3][..])
        );
        // Those of the left voice alone stay beside it.
        let s = seats(&[((3, 8), &[(5, None)]), (QUARTER, &[(4, None)])]);
        assert!(s[0].dots_x < BLACK + DOT_GAP + 0.01);
        assert!(s[1].dx > s[0].dots_x + m::AUGMENTATION_DOT.advance);
    }

    #[test]
    fn accidentals_are_left_of_every_notehead() {
        // Stem down, so the lower notehead is left of the stem.
        let s = &seats(&[(QUARTER, &[(7, Some(-1)), (8, Some(1))])])[0];
        let (low, high) = (s.accidentals[0].unwrap(), s.accidentals[1].unwrap());
        assert!(high + m::SHARP.advance < s.heads[0].0);
        assert!(low + m::FLAT.advance < high);
        assert_eq!(s.left, low);
        // Between voices the lower one's goes left of both notes too.
        let s = seats(&[(QUARTER, &[(3, Some(1))]), (QUARTER, &[(2, Some(1))])]);
        let lower = s[1].dx + s[1].accidentals[0].unwrap();
        assert!(lower + m::SHARP.advance < s[0].accidentals[0].unwrap());
        // An octave apart they share a column.
        assert_eq!(
            stack(&[(9, 1.0), (5, 1.0), (2, 1.0)], 0.0),
            [-1.0, -2.1, -1.0]
        );
    }
}
