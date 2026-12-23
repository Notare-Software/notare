//! Commands that move notes in time, change their length or cut them, and the
//! splitting of notes for the meter when Force Duration is off.
//!
//! Notes tied to each other are one note here: a half note written as two
//! tied quarters moves, grows and shrinks as a half note, and is written
//! again where it lands.

use std::collections::HashSet;

use notare_model::{BeatGroups, Event, Fraction, Section, StaffContent, TimeSignature, Tuplet};

use super::lookup::find_event;
use super::place::{
    LeadsOn, bar_at, carry_on, clear_range, ensure_voice, forget_events, insert_sorted, is_plain,
    leads_on, next_event_number, piece, pieces, rest_event, tuplet_of,
};
use super::{EditError, Loc};
use crate::bars;

/// A note with everything tied to it, or a whole tuplet, taken out of a
/// voice to be written somewhere else.
struct Lifted {
    at: Fraction,
    dur: Fraction,
    /// The grace notes before it, then the note itself or the tuplet's notes.
    events: Vec<Event>,
    /// How the notes of the last tied piece led on.
    ends: Vec<LeadsOn>,
    tuplet: Option<Tuplet>,
}

/// True when the event at `i` is tied, with all its notes, to the one after it.
pub(super) fn joined(events: &[Event], i: usize) -> bool {
    let (Some(x), Some(y)) = (events.get(i), events.get(i + 1)) else {
        return false;
    };
    x.at + x.dur == y.at
        && !x.notes.is_empty()
        && x.notes.len() == y.notes.len()
        && x.notes.iter().all(|n| n.tie)
        && x.notes.iter().zip(&y.notes).all(|(a, b)| a.sounds_like(b))
        && y.grace.is_none()
        && x.grace.is_none()
}

/// The index range of the tied chain around an event.
pub(super) fn chain(events: &[Event], index: usize) -> (usize, usize) {
    let (mut first, mut last) = (index, index);
    while first > 0 && joined(events, first - 1) {
        first -= 1;
    }
    while joined(events, last) {
        last += 1;
    }
    (first, last)
}

/// Takes the notes the events belong to out of a voice, in order. What hangs
/// on a later piece of a tied note moves to its first piece.
fn lift(section: &mut Section, loc: &Loc, ids: &HashSet<String>) -> Vec<Lifted> {
    let Some(content) = section.staves.get_mut(&loc.staff) else {
        return Vec::new();
    };
    let Some(voice) = content.voices.get(loc.voice).cloned() else {
        return Vec::new();
    };
    let mut lifted = Vec::new();
    let mut gone: HashSet<String> = HashSet::new();
    let mut renamed: Vec<(String, String, Fraction)> = Vec::new();
    let mut i = 0;
    while i < voice.len() {
        // A grace note goes with the note it leads into.
        let mut main = i;
        while main + 1 < voice.len() && voice[main].grace.is_some() {
            main += 1;
        }
        let e = &voice[main];
        let tuplet = tuplet_of(content, loc.voice, &e.id).cloned();
        let position = |id: &str| voice.iter().position(|x| x.id == id);
        let (last, dur, ends, events) = if let Some(t) = &tuplet {
            let last = position(&t.to).unwrap_or(main).max(main);
            let end = voice[last].at + voice[last].dur;
            (last, end - e.at, Vec::new(), voice[i..=last].to_vec())
        } else {
            let (_, last) = chain(&voice, main);
            let end = voice[last].at + voice[last].dur;
            let mut events = voice[i..=main].to_vec();
            // A line may hold on to one note of a later piece.
            let first = events.last_mut().expect("the note");
            for later in &voice[main + 1..=last] {
                for (n, l) in first.notes.iter_mut().zip(&later.notes) {
                    n.id = n.id.take().or_else(|| l.id.clone());
                }
            }
            (last, end - e.at, leads_on(&voice[last]), events)
        };
        if voice[i..=last].iter().any(|x| ids.contains(&x.id)) {
            for x in &voice[i..=last] {
                gone.insert(x.id.clone());
                if tuplet.is_none() && !events.iter().any(|k| k.id == x.id) {
                    renamed.push((x.id.clone(), e.id.clone(), x.at - e.at));
                }
            }
            lifted.push(Lifted {
                at: e.at,
                dur,
                events,
                ends,
                tuplet,
            });
        }
        i = last + 1;
    }
    content.voices[loc.voice].retain(|e| !gone.contains(&e.id));
    content.tuplets.retain(|t| !gone.contains(&t.from));
    let rename = |id: &mut String| {
        if let Some((_, to, later)) = renamed.iter().find(|(from, ..)| from == id) {
            *id = to.clone();
            return *later;
        }
        Fraction::ZERO
    };
    for l in &mut section.lines {
        let later = rename(&mut l.from);
        l.from_after = l.from_after.map(|a| a + later);
        let later = rename(&mut l.to);
        l.to_after = l.to_after.map(|a| a + later);
    }
    for l in &mut section.lyrics {
        rename(&mut l.event);
    }
    for t in &mut section.texts {
        if let Some(e) = &mut t.event {
            rename(e);
        }
    }
    lifted
}

/// Writes a lifted note over what is there. The first piece keeps its id.
fn put(
    section: &mut Section,
    loc: &Loc,
    from: Lifted,
    at: Fraction,
    dur: Fraction,
) -> Result<(), EditError> {
    if at < Fraction::ZERO {
        return Err(EditError::Invalid(
            "there is no room before the start of the section",
        ));
    }
    if let Some(tuplet) = from.tuplet {
        if bar_at(section, at).1 < at + from.dur {
            return Err(EditError::Invalid("a tuplet can't cross a barline"));
        }
        clear_range(section, loc, at, at + from.dur);
        let content = section.staves.entry(loc.staff.clone()).or_default();
        ensure_voice(content, loc.voice);
        for mut e in from.events {
            e.at = at + (e.at - from.at);
            insert_sorted(&mut content.voices[loc.voice], e);
        }
        content.tuplets.push(tuplet);
        return Ok(());
    }
    clear_range(section, loc, at, at + dur);
    let pieces = pieces(section, at, dur);
    let mut next = next_event_number(section);
    let content = section.staves.entry(loc.staff.clone()).or_default();
    ensure_voice(content, loc.voice);
    let voice = &mut content.voices[loc.voice];
    let mut events = from.events;
    let main = events.pop().expect("a note");
    let n = pieces.len();
    for (k, p_at) in pieces.into_iter().enumerate() {
        // The layout fills what a long rest leaves in voice 1.
        if main.notes.is_empty() && !main.slash && k > 0 && loc.voice == 0 {
            break;
        }
        let last = (k + 1 == n).then_some(from.ends.as_slice());
        let mut e = piece(&main, p_at, k == 0, last);
        if k > 0 {
            e.id = format!("e{next}");
            next += 1;
        }
        insert_sorted(voice, e);
    }
    // insert_sorted puts an event before a note at its place, so the grace
    // notes keep their order.
    for mut g in events {
        g.at = at;
        insert_sorted(voice, g);
    }
    Ok(())
}

/// Runs `f` while lifted notes are out of the section, without their ids
/// being given to new notes.
fn keeping_ids<T>(section: &mut Section, f: impl FnOnce(&mut Section) -> T) -> T {
    // A staff no score has, holding the highest id in use.
    const HOLD: &str = "";
    let id = format!("e{}", next_event_number(section));
    let hold = StaffContent {
        voices: vec![vec![rest_event(id, Fraction::ZERO, Fraction::new(1, 128))]],
        ..Default::default()
    };
    section.staves.insert(HOLD.to_owned(), hold);
    let out = f(section);
    section.staves.shift_remove(HOLD);
    out
}

/// The voices the events are in, with the events of each.
fn by_voice(section: &Section, section_id: &str, events: &[String]) -> Vec<(Loc, HashSet<String>)> {
    let mut out: Vec<(Loc, HashSet<String>)> = Vec::new();
    for id in events {
        let Some((staff, voice, _)) = find_event(section, id) else {
            continue;
        };
        let loc = Loc {
            section: section_id.to_owned(),
            staff,
            voice,
        };
        match out.iter_mut().find(|(l, _)| *l == loc) {
            Some((_, ids)) => {
                ids.insert(id.clone());
            }
            None => out.push((loc, HashSet::from([id.clone()]))),
        }
    }
    out
}

/// Moves notes later (or earlier) in time, over what is there.
pub(super) fn move_by(
    section: &mut Section,
    section_id: &str,
    events: &[String],
    by: Fraction,
) -> Result<(), EditError> {
    for (loc, ids) in by_voice(section, section_id, events) {
        keeping_ids(section, |section| {
            for note in lift(section, &loc, &ids) {
                let (at, dur) = (note.at + by, note.dur);
                put(section, &loc, note, at, dur)?;
            }
            Ok::<_, EditError>(())
        })?;
    }
    Ok(())
}

/// Gives notes new lengths. A note that grows writes over what follows, but
/// not over the next note being changed.
pub(super) fn set_lengths(
    section: &mut Section,
    section_id: &str,
    events: &[String],
    length: impl Fn(Fraction) -> Fraction,
) -> Result<(), EditError> {
    for (loc, ids) in by_voice(section, section_id, events) {
        keeping_ids(section, |section| {
            let notes = lift(section, &loc, &ids);
            if notes.iter().any(|n| n.tuplet.is_some()) {
                return Err(EditError::Invalid(
                    "a note in a tuplet keeps the tuplet's length",
                ));
            }
            let starts: Vec<Fraction> = notes.iter().map(|n| n.at).collect();
            for (i, note) in notes.into_iter().enumerate() {
                let at = note.at;
                let mut dur = length(note.dur);
                if dur <= Fraction::ZERO {
                    dur = note.dur;
                }
                if let Some(next) = starts.get(i + 1) {
                    dur = dur.min(*next - at);
                }
                put(section, &loc, note, at, dur)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Cuts notes into separate notes of the same pitches at each position
/// `cuts` gives for a note's start and end.
pub(super) fn split(
    section: &mut Section,
    section_id: &str,
    events: &[String],
    cuts: impl Fn(Fraction, Fraction) -> Vec<Fraction>,
) -> Result<bool, EditError> {
    let mut any = false;
    for (loc, ids) in by_voice(section, section_id, events) {
        keeping_ids(section, |section| {
            for note in lift(section, &loc, &ids) {
                let (at, end) = (note.at, note.at + note.dur);
                let mut stops: Vec<Fraction> = if note.tuplet.is_some() {
                    Vec::new()
                } else {
                    cuts(at, end)
                };
                stops.retain(|c| *c > at && *c < end);
                stops.sort();
                stops.dedup();
                any |= !stops.is_empty();
                stops.push(end);
                let main = note.events.last().expect("a note").clone();
                let ends = note.ends.clone();
                let mut first = Some(note);
                let mut from = at;
                for to in stops {
                    let mut part = first.take().unwrap_or_else(|| {
                        let mut e = main.clone();
                        e.id = format!("e{}", next_event_number(section));
                        carry_on(&mut e);
                        Lifted {
                            at: from,
                            dur: to - from,
                            events: vec![e],
                            ends: Vec::new(),
                            tuplet: None,
                        }
                    });
                    part.ends = if to == end { ends.clone() } else { Vec::new() };
                    let dur = to - from;
                    put(section, &loc, part, from, dur)?;
                    from = to;
                }
            }
            Ok::<_, EditError>(())
        })?;
    }
    Ok(any)
}

/// Makes room for `by` at `at` in some voices only: their later notes move
/// along, up to `until`, where they are cut off.
pub(super) fn open_gap(
    section: &mut Section,
    locs: &[Loc],
    at: Fraction,
    by: Fraction,
    until: Option<Fraction>,
) -> Result<(), EditError> {
    for loc in locs {
        let Some(voice) = section
            .staves
            .get(&loc.staff)
            .and_then(|c| c.voices.get(loc.voice))
        else {
            continue;
        };
        // Rests after the last note are only there to fill the bars.
        let last = voice.iter().rposition(|e| !e.notes.is_empty() || e.slash);
        let ids: HashSet<String> = voice[..last.map_or(0, |i| i + 1)]
            .iter()
            .filter(|e| e.at >= at && until.is_none_or(|u| e.at < u))
            .map(|e| e.id.clone())
            .collect();
        if ids.is_empty() {
            continue;
        }
        keeping_ids(section, |section| {
            for note in lift(section, loc, &ids) {
                let to = note.at + by;
                let end = until.map_or(to + note.dur, |u| u.min(to + note.dur));
                if note.at < at {
                    // A note tied in from before the caret stays.
                    let (from, dur) = (note.at, note.dur);
                    put(section, loc, note, from, dur)?;
                } else if to >= end || (note.tuplet.is_some() && end < to + note.dur) {
                    let gone: Vec<String> = note.events.iter().map(|e| e.id.clone()).collect();
                    forget_events(section, &gone);
                } else {
                    put(section, loc, note, to, end - to)?;
                }
            }
            Ok::<_, EditError>(())
        })?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The standard way to write a length in a meter

fn half(x: Fraction) -> Fraction {
    Fraction::new(x.num(), x.den() * 2)
}

/// Where each written piece of a note starts, and its length.
type Pieces = Vec<(Fraction, Fraction)>;

/// A stretch of a bar that is `units` notes of `unit` long.
#[derive(Clone, Copy)]
struct Span {
    start: Fraction,
    units: i64,
    unit: Fraction,
    /// Inside a dotted beat, where off-beat notes are always split.
    compound: bool,
    /// The groups of a bar in a meter such as 2+3/8.
    groups: BeatGroups,
}

impl Span {
    fn end(self) -> Fraction {
        self.start + self.unit * self.units
    }

    /// The next smaller stretches: half bars, then beats, then halves of
    /// beats. A bar of 5 or 7 goes straight to its beats, and one written in
    /// groups to those.
    fn parts(self) -> Vec<Span> {
        if !self.groups.is_empty() {
            let mut start = self.start;
            let groups = self.groups.as_slice().iter().map(|&n| {
                let part = Span {
                    start,
                    units: i64::from(n),
                    unit: self.unit,
                    compound: n == 3,
                    groups: BeatGroups::NONE,
                };
                start = part.end();
                part
            });
            return groups.collect();
        }
        let (count, units, unit) = match self.units {
            1 => (2, 1, half(self.unit)),
            n if n > 3 && n % 3 == 0 => {
                let beats = n / 3;
                if beats > 2 && beats & (beats - 1) == 0 {
                    (2, n / 2, self.unit)
                } else {
                    (beats, 3, self.unit)
                }
            }
            n if n & (n - 1) == 0 => (2, n / 2, self.unit),
            n => (n, 1, self.unit),
        };
        (0..count)
            .map(|k| Span {
                start: self.start + unit * (units * k),
                units,
                unit,
                compound: self.compound || (self.units > 3 && self.units % 3 == 0),
                groups: BeatGroups::NONE,
            })
            .collect()
    }

    /// Splits `[a, b)` into written notes.
    fn write(self, a: Fraction, b: Fraction, rest: bool, out: &mut Vec<(Fraction, Fraction)>) {
        let len = b - a;
        if len <= Fraction::ZERO {
            return;
        }
        if is_plain(len) && a == self.start && b == self.end() {
            out.push((a, len));
            return;
        }
        // Positions finer than a 256th are not on any beat.
        if self.end() - self.start < Fraction::new(1, 256) {
            out.push((a, len));
            return;
        }
        let parts = self.parts();
        if let Some(part) = parts.iter().find(|p| p.start <= a && b <= p.end()) {
            part.write(a, b, rest, out);
            return;
        }
        let on = |x: Fraction| x == self.end() || parts.iter().any(|p| p.start == x);
        let dotted_beats = !self.groups.is_empty() || (self.units > 3 && self.units % 3 == 0);
        // An off-beat note as long as a beat, from the middle of one to the
        // middle of the next (eighth, quarter, eighth).
        let syncopated = !rest
            && !self.compound
            && !dotted_beats
            && parts[0].units == 1
            && len == parts[0].unit
            && parts.iter().any(|p| a == p.start + half(p.unit));
        let written =
            is_plain(len) && ((on(a) && on(b)) || (a == self.start && !dotted_beats) || syncopated);
        if written {
            out.push((a, len));
            return;
        }
        let inside = |p: &&Span| p.start > a && p.start < b;
        let cut = if on(a) {
            parts.iter().rfind(inside)
        } else {
            parts.iter().find(inside)
        };
        let cut = cut.expect("it crosses a part").start;
        self.write(a, cut, rest, out);
        self.write(cut, b, rest, out);
    }
}

/// How `[a, b)` of a bar is written, positions counted from the bar's start.
fn written(time: TimeSignature, a: Fraction, b: Fraction, rest: bool) -> Vec<(Fraction, Fraction)> {
    let mut out = Vec::new();
    Span {
        start: Fraction::ZERO,
        units: i64::from(time.beats),
        unit: Fraction::new(1, i64::from(time.beat_type)),
        compound: false,
        groups: if time.has_whole_groups() {
            time.groups
        } else {
            BeatGroups::NONE
        },
    }
    .write(a, b, rest, &mut out);
    out
}

/// Force Duration off: rewrites the notes a command wrote (those not in
/// `old`, or changed since) the standard way for the meter.
pub(super) fn split_for_meter(section: &mut Section, old: Option<&Section>) {
    let staves: Vec<(String, usize)> = super::passage::voices(section);
    for (staff, n) in staves {
        for v in 0..n {
            let before: std::collections::HashMap<&str, (Fraction, Fraction)> = old
                .and_then(|s| s.staves.get(&staff))
                .and_then(|c| c.voices.get(v))
                .into_iter()
                .flatten()
                .map(|e| (e.id.as_str(), (e.at, e.dur)))
                .collect();
            split_voice(section, &staff, v, &before);
        }
    }
}

fn split_voice(
    section: &mut Section,
    staff: &str,
    v: usize,
    before: &std::collections::HashMap<&str, (Fraction, Fraction)>,
) {
    let content = &section.staves[staff];
    let events = content.voices[v].clone();
    let touched = |e: &Event| {
        e.grace.is_none()
            && !e.slash
            && before.get(e.id.as_str()) != Some(&(e.at, e.dur))
            && tuplet_of(content, v, &e.id).is_none()
    };
    // The notes to write again: where each is and its new pieces.
    let mut runs: Vec<(usize, usize, Pieces)> = Vec::new();
    let mut i = 0;
    while i < events.len() {
        if !touched(&events[i]) {
            i += 1;
            continue;
        }
        // Pieces of one note, tied by the command that wrote them.
        let mut last = i;
        while last + 1 < events.len()
            && chain(&events, last).1 > last
            && touched(&events[last + 1])
            && !before.contains_key(events[last + 1].id.as_str())
        {
            last += 1;
        }
        let e = &events[i];
        let end = events[last].at + events[last].dur;
        let mut parts = Vec::new();
        let mut at = e.at;
        while at < end {
            let (start, bar_end) = bar_at(section, at);
            let time = bars::time_at(section, start);
            let full = time.bar_length();
            // A pick-up holds the last beats of a bar.
            let pickup = section.pickup.is_some_and(|p| start < p && bar_end <= p);
            let mut zero = if pickup { bar_end - full } else { start };
            // An irregular bar may go on past a full bar of its meter, whose
            // beats then start again.
            while zero + full <= at {
                zero = zero + full;
            }
            let stop = end.min(bar_end).min(zero + full);
            if stop <= at {
                break;
            }
            parts.extend(
                written(time, at - zero, stop - zero, e.notes.is_empty())
                    .into_iter()
                    .map(|(a, d)| (a + zero, d)),
            );
            at = stop;
        }
        let same = parts.len() == last - i + 1
            && parts
                .iter()
                .zip(&events[i..=last])
                .all(|((a, d), x)| *a == x.at && *d == x.dur);
        if !same && !parts.is_empty() {
            runs.push((i, last, parts));
        }
        i = last + 1;
    }
    let mut next = next_event_number(section);
    for (first, last, parts) in runs.into_iter().rev() {
        let main = events[first].clone();
        let ends = leads_on(&events[last]);
        let n = parts.len();
        let written = parts.into_iter().enumerate().map(|(k, at)| {
            let end = (k + 1 == n).then_some(ends.as_slice());
            let mut e = piece(&main, at, k == 0, end);
            if k > 0 {
                e.id = events
                    .get(first + k)
                    .filter(|_| first + k <= last)
                    .map_or_else(
                        || {
                            next += 1;
                            format!("e{}", next - 1)
                        },
                        |x| x.id.clone(),
                    );
            }
            e
        });
        let written: Vec<Event> = written.collect();
        let spare: Vec<String> = events[first..=last]
            .iter()
            .skip(written.len())
            .map(|e| e.id.clone())
            .collect();
        section.staves.get_mut(staff).expect("listed").voices[v].splice(first..=last, written);
        forget_events(section, &spare);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    /// Lengths in units of `1/den`.
    fn lens(beats: u32, beat_type: u32, den: i64, a: i64, b: i64) -> Vec<Fraction> {
        let time = TimeSignature::new(beats, beat_type);
        written(time, f(a, den), f(b, den), false)
            .into_iter()
            .map(|p| p.1)
            .collect()
    }

    #[test]
    fn notes_show_the_groups_of_the_meter() {
        let mut time = TimeSignature::new(5, 8);
        time.groups = notare_model::BeatGroups::new(&[2, 3]).unwrap();
        assert_eq!(
            written(time, f(0, 1), f(1, 2), false),
            vec![(f(0, 1), f(1, 4)), (f(1, 4), f(1, 4))]
        );
        assert_eq!(
            written(time, f(1, 4), f(5, 8), false),
            vec![(f(1, 4), f(3, 8))]
        );
    }

    #[test]
    fn notes_show_the_middle_of_a_four_four_bar() {
        assert_eq!(lens(4, 4, 4, 1, 3), vec![f(1, 4), f(1, 4)]);
        assert_eq!(lens(4, 4, 4, 0, 3), vec![f(3, 4)]);
        assert_eq!(lens(4, 4, 4, 0, 4), vec![f(1, 1)]);
        assert_eq!(lens(4, 4, 4, 1, 4), vec![f(1, 4), f(1, 2)]);
        assert_eq!(lens(4, 4, 8, 3, 5), vec![f(1, 8), f(1, 8)]);
        assert_eq!(
            lens(4, 4, 8, 1, 3),
            vec![f(1, 4)],
            "eighth, quarter, eighth"
        );
        assert_eq!(lens(4, 4, 8, 1, 4), vec![f(1, 8), f(1, 4)]);
        assert_eq!(lens(4, 4, 8, 0, 3), vec![f(3, 8)]);
    }

    #[test]
    fn notes_show_the_beats_of_other_meters() {
        assert_eq!(lens(3, 4, 4, 1, 3), vec![f(1, 2)]);
        assert_eq!(lens(2, 2, 4, 1, 3), vec![f(1, 2)], "cut time counts halves");
        assert_eq!(lens(6, 8, 8, 0, 4), vec![f(3, 8), f(1, 8)]);
        assert_eq!(lens(6, 8, 8, 0, 6), vec![f(3, 4)]);
        assert_eq!(lens(6, 8, 8, 2, 4), vec![f(1, 8), f(1, 8)]);
        assert_eq!(lens(12, 8, 8, 3, 9), vec![f(3, 8), f(3, 8)]);
        assert_eq!(lens(5, 4, 4, 0, 5), vec![f(1, 1), f(1, 4)]);
    }
}
