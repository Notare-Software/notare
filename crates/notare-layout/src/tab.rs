//! Tab staves: the fret of every note as a number on its string. A tab staff
//! with music of its own also shows the rhythm, with stems below the strings.

use notare_engine::transpose::interval_from_semitones;
use notare_engine::transpose::transpose_pitch;
use notare_model::{Articulation, Event, Fraction, Notehead, Pitch, StemDirection, Tuning};

use crate::display::{Align, TextStyle};
use crate::engrave::{Beside, EvGeom, STEM, draw_flags, draw_rest, flag_count};
use crate::metrics::{self as m, GlyphMetrics};
use crate::out::{Head, Out, Rect};
use crate::prepare::{DNote, Ev, NOTEHEAD, StaffRef, head_width, note_value};
use crate::shape::{STRING_GAP, Shape};
use crate::text::text_width;
use crate::tremolo;

/// The size of the numbers.
pub(crate) const FRET_SIZE: f32 = 1.6;
/// The size of the numbers of grace notes.
const GRACE_SIZE: f32 = 1.1;
/// The height of a digit, as a part of its size.
const DIGIT_HEIGHT: f32 = 0.727;
/// Room between a number and the string beside it.
const NUMBER_ROOM: f32 = 0.12;
/// How far below the strings a stem starts.
const STEM_ROOM: f32 = 0.85;

/// What a tab staff shows for a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fret {
    /// The fret, counted from the capo.
    At(u8),
    /// No string can play it.
    None,
    /// It is tied to the note before, whose number stands for both.
    Tied,
}

/// The notes of an event on their strings. `transpose` is the viewer's
/// transpose: frets come from the pitch that sounds, so the transposition of
/// the instrument plays no part. `tied_in` are the pitches tied to it.
pub(crate) fn notes(
    staff: &StaffRef<'_>,
    event: &Event,
    transpose: i32,
    tied_in: &[Pitch],
) -> Vec<DNote> {
    let interval = interval_from_semitones(transpose);
    let sounding: Vec<(usize, Pitch, &notare_model::Note)> = event
        .notes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| Some((i, transpose_pitch(n.pitch()?, interval), n)))
        .collect();
    let wanted: Vec<_> = sounding
        .iter()
        .map(|(_, p, n)| (p.midi(), n.string))
        .collect();
    let tuning = staff.tuning();
    let places = tuning.map_or_else(|| vec![None; wanted.len()], |t| t.place(&wanted));
    let mut taken: Vec<u8> = places.iter().flatten().map(|p| p.string).collect();
    let mut out = Vec::new();
    for ((index, pitch, note), place) in sounding.into_iter().zip(places) {
        // A note no string can play still has to stand somewhere.
        let string = place.map_or_else(
            || {
                let string = nearest(tuning, pitch, &taken);
                taken.push(string);
                string
            },
            |p| p.string,
        );
        out.push(DNote {
            pos: string_pos(string),
            pitch,
            accidental: None,
            tie: note.tie,
            index,
            head: note.head.unwrap_or(Notehead::Normal),
            ghost: note.ghost,
            stem: None,
            fret: Some(match place {
                _ if tied_in.contains(&pitch) => Fret::Tied,
                Some(p) => Fret::At(p.fret),
                None => Fret::None,
            }),
        });
    }
    out
}

/// The free string whose open pitch is nearest, or the first one.
fn nearest(tuning: Option<&Tuning>, pitch: Pitch, taken: &[u8]) -> u8 {
    let strings = tuning.map_or(&[][..], |t| t.strings.as_slice());
    (1u8..)
        .zip(strings)
        .filter(|(s, _)| !taken.contains(s))
        .min_by_key(|(_, open)| (open.midi() - pitch.midi()).abs())
        .map_or(1, |(s, _)| s)
}

/// The staff position of a string, in the half spaces notes are placed by.
fn string_pos(string: u8) -> i32 {
    let down = f32::from(string.max(1) - 1) * STRING_GAP;
    8 - (down * 2.0) as i32
}

/// The string at a staff position, from 0 for the top one.
fn string_at(pos: i32) -> usize {
    ((8 - pos) as f32 / 2.0 / STRING_GAP) as usize
}

/// Whether the event is played as harmonics.
pub(crate) fn is_harmonic(ev: &Ev<'_>) -> bool {
    ev.src
        .is_some_and(|s| s.articulations.contains(&Articulation::Harmonic))
}

/// The number of a note on a tab staff. `None` when it shows none.
pub(crate) fn label(note: &DNote, harmonic: bool) -> Option<String> {
    let fret = match note.fret? {
        Fret::Tied => return None,
        Fret::None => "?".to_owned(),
        Fret::At(_) if note.head == Notehead::Cross => "X".to_owned(),
        Fret::At(fret) if harmonic || note.head == Notehead::Diamond => format!("<{fret}>"),
        Fret::At(fret) => fret.to_string(),
    };
    Some(if note.ghost {
        format!("({fret})")
    } else {
        fret
    })
}

/// The width of a number with the room around it.
pub(crate) fn label_width(label: &str, size: f32) -> f32 {
    text_width(label, size, false) + 2.0 * NUMBER_ROOM
}

/// The TAB clef for a number of strings, and its scale.
fn clef(shape: Shape) -> (GlyphMetrics, f32) {
    let glyph = if shape.lines() < 5 {
        m::TAB_CLEF_4
    } else {
        m::TAB_CLEF_6
    };
    (glyph, shape.height() * 0.85 / (glyph.ne.1 - glyph.sw.1))
}

/// Draws the TAB clef and returns its right edge.
pub(crate) fn draw_clef(out: &mut Out, shape: Shape, x: f32) -> f32 {
    let (glyph, scale) = clef(shape);
    let off = (glyph.ne.1 + glyph.sw.1) / 2.0 * scale;
    out.glyph_scaled(glyph, x, shape.middle() + off, scale);
    x + glyph.advance * scale
}

/// The number strings are left out behind: (string from 0, from, to).
pub(crate) type Gaps = Vec<(usize, f32, f32)>;

/// Draws the numbers of an event around `center` and returns the width of the
/// widest one.
fn draw_numbers(out: &mut Out, ev: &Ev<'_>, center: f32, size: f32, gaps: &mut Gaps) -> f32 {
    let harmonic = is_harmonic(ev);
    let mut widest = 0.0f32;
    for note in &ev.notes {
        let Some(label) = label(note, harmonic) else {
            continue;
        };
        let (y, w) = (out.y_of(note.pos), label_width(&label, size));
        let half = w / 2.0;
        widest = widest.max(w);
        out.text(
            &label,
            center,
            y + size * DIGIT_HEIGHT / 2.0,
            size,
            Align::Center,
            TextStyle::Plain,
        );
        gaps.push((string_at(note.pos), center - half, center + half));
        // Grace notes are no part of the event the editor selects.
        if let Some(src) = ev.src.filter(|s| s.grace.is_none()) {
            out.heads.push(Head {
                entry: out.entry,
                event: src.id.clone(),
                note: note.index,
                rect: Rect::new(center - half, center + half, y - 0.6, y + 0.6),
            });
        }
    }
    widest
}

/// The middle of an event's numbers: that of the notehead at `x` on a
/// notation staff.
fn center_of(ev: &Ev<'_>, x: f32) -> f32 {
    x + head_width(ev) / 2.0
}

/// Draws the frets of an event and of the grace notes before it, and nothing
/// else. `None` when it has no notes.
pub(crate) fn draw_frets(
    out: &mut Out,
    ev: &Ev<'_>,
    x: f32,
    line: usize,
    gaps: &mut Gaps,
) -> Option<EvGeom> {
    let mut gx = x - 1.3 * ev.graces.len() as f32;
    let left = gx;
    for grace in &ev.graces {
        draw_numbers(out, grace, gx + 0.4, GRACE_SIZE, gaps);
        gx += 1.3;
    }
    let top = ev.notes.iter().map(|n| n.pos).max()?;
    let bottom = ev.notes.iter().map(|n| n.pos).min()?;
    let center = center_of(ev, x);
    let w = draw_numbers(out, ev, center, FRET_SIZE, gaps).max(NOTEHEAD);
    Some(EvGeom {
        line,
        x: center - w / 2.0,
        head_w: w,
        top: out.y_of(top),
        bottom: out.y_of(bottom),
        stem_up: false,
        stem_end: None,
        stem_from: out.y_of(bottom),
        centered: true,
        left: left.min(center - w / 2.0),
        right: center + w / 2.0,
        is_rest: false,
    })
}

/// The way the stems of a group go: below the strings, unless there are more
/// voices or the user turned them.
pub(crate) fn stem_up(events: &[&Ev<'_>], group: &[usize], multi: bool, voice: usize) -> bool {
    if multi {
        return voice.is_multiple_of(2);
    }
    let mut stems = group.iter().filter_map(|&i| events[i].src?.stem);
    stems.any(|dir| dir == StemDirection::Up)
}

/// How an event stands among the others of its bar.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Among {
    pub up: bool,
    pub beamed: bool,
    pub multi: bool,
    pub voice: usize,
    pub line: usize,
    /// The cue notes a rest makes way for.
    pub beside: Option<Beside>,
}

/// Draws an event of a tab staff that shows the rhythm: its frets, and the
/// stem outside the strings. A half note has a short stem and a whole note
/// has none.
pub(crate) fn draw_event(
    out: &mut Out,
    ev: &Ev<'_>,
    x: f32,
    shape: Shape,
    among: Among,
    gaps: &mut Gaps,
) -> EvGeom {
    let Among {
        up, beamed, line, ..
    } = among;
    if ev.is_rest() {
        return draw_rest(out, ev, x, shape, among);
    }
    let frets = draw_frets(out, ev, x, line, gaps);
    let (value, dots) = note_value(ev.written);
    let mut g = frets.unwrap_or_else(|| {
        // A rhythm slash.
        let head = crate::engrave::head_glyph(Notehead::Slash, value);
        let w = head.map_or(NOTEHEAD, |g| g.advance);
        if let Some(head) = head {
            out.glyph(head, x, shape.middle());
        }
        EvGeom {
            line,
            x,
            head_w: w,
            top: 0.0,
            bottom: 0.0,
            stem_up: up,
            stem_end: None,
            stem_from: 0.0,
            centered: true,
            left: x,
            right: x + w,
            is_rest: false,
        }
    });
    let edge = shape.height();
    // Marks around the note stay off the strings.
    g.top = 0.0;
    g.bottom = edge;
    g.stem_up = up;
    g.stem_from = if up { -STEM_ROOM } else { edge + STEM_ROOM };
    let dir = if up { -1.0 } else { 1.0 };
    let stem = ev.src.and_then(|s| s.stem);
    let has_stem = value < Fraction::new(1, 1) && stem != Some(StemDirection::None);
    let sx = g.stem_x();
    if has_stem && beamed {
        g.stem_end = Some(g.stem_from);
    } else if has_stem {
        let flags = flag_count(value);
        let len = if value >= Fraction::new(1, 2) {
            1.3
        } else {
            let strokes = tremolo::stem_length(ev, flags);
            (2.6 + 0.75 * flags.saturating_sub(1) as f32).max(strokes)
        };
        let to = g.stem_from + dir * len;
        out.line(sx, g.stem_from, sx, to, STEM);
        draw_flags(out, flags, up, sx, to);
        g.stem_end = Some(to);
    }
    // Dots stand by the start of the stem, or after the number without one.
    let (dx, dy) = if has_stem {
        (sx + 0.4, g.stem_from + dir * 0.4)
    } else {
        (g.right + 0.3, shape.middle())
    };
    for d in 0..dots {
        out.glyph(m::AUGMENTATION_DOT, dx + d as f32 * 0.5, dy);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_positions_agree() {
        for string in 1..=12u8 {
            let pos = string_pos(string);
            assert_eq!(string_at(pos), usize::from(string) - 1);
            assert!((Out::default().y_of(pos) - f32::from(string - 1) * STRING_GAP).abs() < 1e-6);
        }
    }

    #[test]
    fn labels() {
        let note = |fret, head, ghost| DNote {
            pos: 8,
            pitch: Pitch::from_diatonic_index(30),
            accidental: None,
            tie: false,
            index: 0,
            head,
            ghost,
            stem: None,
            fret: Some(fret),
        };
        let normal = Notehead::Normal;
        let shown = |n: DNote, harmonic| label(&n, harmonic);
        assert_eq!(
            shown(note(Fret::At(12), normal, false), false).unwrap(),
            "12"
        );
        assert_eq!(
            shown(note(Fret::At(3), normal, true), false).unwrap(),
            "(3)"
        );
        assert_eq!(
            shown(note(Fret::At(12), normal, false), true).unwrap(),
            "<12>"
        );
        assert_eq!(
            shown(note(Fret::At(3), Notehead::Cross, false), false).unwrap(),
            "X"
        );
        assert_eq!(shown(note(Fret::None, normal, false), false).unwrap(), "?");
        assert_eq!(shown(note(Fret::Tied, normal, false), false), None);
    }
}
