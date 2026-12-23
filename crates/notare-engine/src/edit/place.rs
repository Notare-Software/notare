//! Writing notes into a voice: cutting them at barlines, making room, filling
//! gaps with rests, and keeping what was attached to them.

use notare_model::{
    Event, Fraction, Line, Note, Pitch, Section, StaffContent, Text, TremoloKind, Tuplet,
};

use super::command::Loc;
use super::time;
use crate::bars;

/// The plain note values, longest first: breve to 128th, each also dotted.
const PLAIN: [(i64, i64); 18] = [
    (3, 1),
    (2, 1),
    (3, 2),
    (1, 1),
    (3, 4),
    (1, 2),
    (3, 8),
    (1, 4),
    (3, 16),
    (1, 8),
    (3, 32),
    (1, 16),
    (3, 64),
    (1, 32),
    (3, 128),
    (1, 64),
    (3, 256),
    (1, 128),
];

/// True when a duration can be written as one note (plain or dotted).
pub fn is_plain(dur: Fraction) -> bool {
    PLAIN.iter().any(|&(n, d)| Fraction::new(n, d) == dur)
}

/// True for a double-dotted note value (7/4 of a plain value).
fn is_double_dotted(dur: Fraction) -> bool {
    let base = Fraction::new(dur.num() * 4, dur.den() * 7);
    let power_of_two = |n: i64| n > 0 && n & (n - 1) == 0;
    (base.num() == 1 && power_of_two(base.den())) || base == Fraction::new(2, 1)
}

/// Splits a length into plain values, longest first.
pub(super) fn plain_values(mut len: Fraction) -> Vec<Fraction> {
    let mut out = Vec::new();
    while len > Fraction::ZERO {
        let Some(v) = PLAIN
            .iter()
            .map(|&(n, d)| Fraction::new(n, d))
            .find(|v| *v <= len)
        else {
            // Shorter than a 128th: keep the remainder as it is.
            out.push(len);
            break;
        };
        out.push(v);
        len = len - v;
    }
    out
}

/// Bar starts of a section from 0 up to at least `upto`, continuing with full
/// bars past the end of the music.
pub fn bar_starts(section: &Section, upto: Fraction) -> Vec<Fraction> {
    let bars = bars::section_bars(section);
    let mut starts: Vec<Fraction> = bars.iter().map(|b| b.start).collect();
    let (mut at, time) = bars
        .last()
        .map(|b| (b.start + b.full.max(b.length), b.time))
        .unwrap_or((Fraction::ZERO, *section.time));
    // A short last bar is only short because the music ends there; past it
    // the bar is full.
    if let Some(last) = bars.last()
        && last.pickup
    {
        at = last.end();
    }
    while at <= upto {
        starts.push(at);
        at = at + time.bar_length();
    }
    starts.dedup();
    starts
}

/// The bar containing `at`: (start, end).
pub fn bar_at(section: &Section, at: Fraction) -> (Fraction, Fraction) {
    let starts = bar_starts(section, at + section.time.bar_length() * 2);
    let i = starts.iter().rposition(|s| *s <= at).unwrap_or(0);
    let start = starts[i];
    let end = starts
        .get(i + 1)
        .copied()
        .unwrap_or(start + bars::time_at(section, start).bar_length());
    (start, end)
}

pub(super) fn note(pitch: Pitch) -> Note {
    Note::new(pitch)
}

/// Plain notes of these pitches.
pub(super) fn notes(pitches: Vec<Pitch>) -> Vec<Note> {
    pitches.into_iter().map(note).collect()
}

/// How a note leads on from its last written piece.
#[derive(Clone, Copy, Default)]
pub(super) struct LeadsOn {
    tie: bool,
    let_ring: bool,
}

/// How each note of an event leads on.
pub(super) fn leads_on(event: &Event) -> Vec<LeadsOn> {
    let of = |n: &Note| LeadsOn {
        tie: n.tie,
        let_ring: n.let_ring,
    };
    event.notes.iter().map(of).collect()
}

/// Takes off what belongs only where a note starts, for a piece that carries
/// it on.
pub(super) fn carry_on(event: &mut Event) {
    event.articulations.clear();
    event.arpeggio = None;
    for note in &mut event.notes {
        note.id = None;
        note.accidental = None;
        note.fingering = None;
    }
}

/// One of the tied pieces an event is written as. `last` holds how its notes
/// lead on from the last piece; the pieces before it are tied to the next. A
/// piece after the first needs an id of its own.
pub(super) fn piece(
    main: &Event,
    (at, dur): (Fraction, Fraction),
    first: bool,
    last: Option<&[LeadsOn]>,
) -> Event {
    let mut e = main.clone();
    e.at = at;
    e.dur = dur;
    if !first {
        carry_on(&mut e);
    }
    // A tremolo between two notes needs each of them in one piece.
    if !(first && last.is_some())
        && e.tremolo
            .as_ref()
            .is_some_and(|t| t.kind == TremoloKind::WithNext)
    {
        e.tremolo = None;
    }
    for (i, note) in e.notes.iter_mut().enumerate() {
        let on = match last {
            Some(ends) => ends.get(i).copied().unwrap_or_default(),
            None => LeadsOn {
                tie: true,
                let_ring: false,
            },
        };
        note.tie = on.tie;
        note.let_ring = on.let_ring;
    }
    e
}

pub(super) fn rest_event(id: String, at: Fraction, dur: Fraction) -> Event {
    Event {
        id,
        at,
        dur,
        ..Default::default()
    }
}

pub(super) fn ensure_voice(content: &mut StaffContent, voice: usize) {
    while content.voices.len() <= voice {
        content.voices.push(Vec::new());
    }
}

/// Inserts an event keeping the voice in order (grace notes before the event
/// at the same position).
pub(super) fn insert_sorted(voice: &mut Vec<Event>, event: Event) {
    let i = voice
        .iter()
        .position(|e| e.at > event.at || (e.at == event.at && e.grace.is_none()))
        .unwrap_or(voice.len());
    voice.insert(i, event);
}

/// Fills the rest of a section's last bar with rests when the music stops
/// part way through it. The rests go on the staff whose music ends last.
pub fn fill_last_bar(section: &mut Section) {
    let Some(last) = bars::section_bars(section).last().copied() else {
        return;
    };
    if last.pickup || !last.is_short() {
        return;
    }
    let from = last.end();
    let to = last.start + last.full;
    let Some(staff) = section
        .staves
        .iter()
        .filter(|(_, c)| {
            c.voices
                .iter()
                .flatten()
                .any(|e| e.grace.is_none() && e.at + e.dur == from)
        })
        .map(|(id, _)| id.clone())
        .next()
    else {
        return;
    };
    let rests = pieces(section, from, to - from);
    let base = next_event_number(section);
    let content = section.staves.get_mut(&staff).expect("found");
    ensure_voice(content, 0);
    for (k, (at, dur)) in rests.into_iter().enumerate() {
        insert_sorted(
            &mut content.voices[0],
            rest_event(format!("e{}", base + k as u64), at, dur),
        );
    }
}

/// Gives a section with no music `bars` empty bars after its pick-up, with a
/// bar rest in the last one.
pub(super) fn pad_bars(section: &mut Section, staff: &str, bars: usize) {
    if bars < 2 {
        return;
    }
    let bar = section.time.bar_length();
    let at = section.pickup.unwrap_or(Fraction::ZERO) + bar * (bars as i64 - 1);
    let id = format!("e{}", next_event_number(section));
    let content = section.staves.entry(staff.to_owned()).or_default();
    ensure_voice(content, 0);
    insert_sorted(&mut content.voices[0], rest_event(id, at, bar));
}

/// The next free event number in a section (`e<n>`).
pub(super) fn next_event_number(section: &Section) -> u64 {
    section
        .staves
        .values()
        .flat_map(|c| c.voices.iter().flatten())
        .filter_map(|e| e.id.strip_prefix('e')?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
        + 1
}

/// The events tied together with the one at `index` of a voice, as indexes.
pub fn tied_chain(voice: &[Event], index: usize) -> std::ops::RangeInclusive<usize> {
    let (first, last) = time::chain(voice, index);
    first..=last
}

pub(super) fn tuplet_of<'a>(
    content: &'a StaffContent,
    voice: usize,
    id: &str,
) -> Option<&'a Tuplet> {
    let events = content.voices.get(voice)?;
    let index = events.iter().position(|e| e.id == id)?;
    content.tuplets.iter().find(|t| {
        let from = events.iter().position(|e| e.id == t.from);
        let to = events.iter().position(|e| e.id == t.to);
        matches!((from, to), (Some(f), Some(t)) if f <= index && index <= t)
    })
}

/// Removes references to deleted events: lyrics, texts, lines, tuplets.
pub(super) fn forget_events(section: &mut Section, gone: &[String]) {
    let gone = |id: &str| gone.iter().any(|g| g == id);
    section.lyrics.retain(|l| !gone(&l.event));
    section
        .texts
        .retain(|t| !t.event.as_deref().is_some_and(&gone));
    section.lines.retain(|l| !gone(&l.from) && !gone(&l.to));
    for content in section.staves.values_mut() {
        content.tuplets.retain(|t| !gone(&t.from) && !gone(&t.to));
    }
}

/// Clears `[from, to)` in one voice: events inside are removed, events that
/// start before and run into it are shortened, and tuplets it touches are
/// removed whole. Returns the ids removed.
pub(super) fn clear_range(
    section: &mut Section,
    loc: &Loc,
    from: Fraction,
    to: Fraction,
) -> Vec<String> {
    let Some(content) = section.staves.get_mut(&loc.staff) else {
        return Vec::new();
    };
    let Some(events) = content.voices.get(loc.voice) else {
        return Vec::new();
    };
    // Tuplets that overlap the range go whole.
    let mut doomed: Vec<String> = Vec::new();
    for t in &content.tuplets {
        let (Some(a), Some(b)) = (
            events.iter().position(|e| e.id == t.from),
            events.iter().position(|e| e.id == t.to),
        ) else {
            continue;
        };
        let start = events[a].at;
        let end = events[b].at + events[b].dur;
        if start < to && end > from {
            doomed.extend(events[a..=b].iter().map(|e| e.id.clone()));
        }
    }
    let events = &mut content.voices[loc.voice];
    let mut trimmed = Vec::new();
    for e in events.iter_mut() {
        if doomed.contains(&e.id) {
            continue;
        }
        if e.grace.is_some() {
            if e.at >= from && e.at < to {
                doomed.push(e.id.clone());
            }
            continue;
        }
        let end = e.at + e.dur;
        if e.at >= from && e.at < to {
            doomed.push(e.id.clone());
        } else if e.at < from && end > from {
            // Runs into the range: shorten it to end at `from`.
            trimmed.push((e.id.clone(), e.at, from - e.at));
        }
    }
    events.retain(|e| !doomed.contains(&e.id));
    forget_events(section, &doomed);
    // A shortened note becomes a chain of tied plain values.
    for (id, at, len) in trimmed {
        rewrite_as_tied(section, loc, &id, at, len);
    }
    doomed
}

/// Rewrites event `id` to last `len` from `at`, as plain values tied
/// together and split at barlines.
fn rewrite_as_tied(section: &mut Section, loc: &Loc, id: &str, at: Fraction, len: Fraction) {
    let pieces = pieces(section, at, len);
    let mut next = next_event_number(section);
    let content = section.staves.get_mut(&loc.staff).expect("staff exists");
    let voice = &mut content.voices[loc.voice];
    let Some(i) = voice.iter().position(|e| e.id == id) else {
        return;
    };
    let original = voice.remove(i);
    let rest = original.notes.is_empty();
    let ends = leads_on(&original);
    for (k, at) in pieces.iter().enumerate() {
        // Rests left over are dropped: voice 1 fills its gaps with rests.
        if rest && k > 0 {
            break;
        }
        let last = (k + 1 == pieces.len()).then_some(ends.as_slice());
        let mut e = piece(&original, *at, k == 0, last);
        if k > 0 {
            e.id = format!("e{next}");
            next += 1;
        }
        insert_sorted(voice, e);
    }
}

/// Splits `[at, at + len)` at barlines and into plain values.
pub(super) fn pieces(section: &Section, at: Fraction, len: Fraction) -> Vec<(Fraction, Fraction)> {
    let end = at + len;
    let starts = bar_starts(section, end);
    let mut cuts: Vec<Fraction> = starts.into_iter().filter(|s| *s > at && *s < end).collect();
    cuts.push(end);
    let mut out = Vec::new();
    let mut cursor = at;
    for cut in cuts {
        for v in plain_values(cut - cursor) {
            out.push((cursor, v));
            cursor = cursor + v;
        }
    }
    out
}

/// Writes an event in overwrite mode. Returns its id and where it ends.
pub(super) fn place(
    section: &mut Section,
    loc: &Loc,
    at: Fraction,
    dur: Fraction,
    notes: Vec<Note>,
) -> (String, Fraction) {
    let end = at + dur;
    // Writing over an event of exactly this place and length keeps its id, so
    // lyrics, tuplets and lines stay attached (a note typed into a triplet).
    if let Some(content) = section.staves.get_mut(&loc.staff) {
        if let Some(voice) = content.voices.get_mut(loc.voice)
            && let Some(e) = voice
                .iter_mut()
                .find(|e| e.grace.is_none() && e.at == at && e.dur == dur)
        {
            set_notes(e, notes);
            return (e.id.clone(), end);
        }
        // Inside a tuplet, a note takes the place of the tuplet member that
        // starts there.
        let member = content.voices.get(loc.voice).and_then(|voice| {
            voice
                .iter()
                .find(|e| e.grace.is_none() && e.at == at)
                .filter(|e| tuplet_of(content, loc.voice, &e.id).is_some())
                .map(|e| (e.id.clone(), e.dur))
        });
        if let Some((id, member_dur)) = member {
            let voice = &mut content.voices[loc.voice];
            let e = voice.iter_mut().find(|e| e.id == id).expect("found");
            set_notes(e, notes);
            return (id, at + member_dur);
        }
    }
    clear_range(section, loc, at, end);
    let mut pieces = pieces(section, at, dur);
    // A double-dotted value typed inside one bar is written as typed.
    if is_double_dotted(dur) && bar_at(section, at).1 >= end {
        pieces = vec![(at, dur)];
    }
    let base = next_event_number(section);
    let content = section.staves.entry(loc.staff.clone()).or_default();
    ensure_voice(content, loc.voice);
    let voice = &mut content.voices[loc.voice];
    let mut first = None;
    let n = pieces.len();
    let mut main = rest_event(String::new(), at, dur);
    set_notes(&mut main, notes);
    let ends = leads_on(&main);
    for (k, p_at) in pieces.into_iter().enumerate() {
        let id = format!("e{}", base + k as u64);
        let last = (k + 1 == n).then_some(ends.as_slice());
        let mut e = piece(&main, p_at, k == 0, last);
        e.id = id.clone();
        if main.notes.is_empty() && k > 0 {
            // A long rest is written once; the layout fills the remainder.
            if loc.voice == 0 {
                break;
            }
        }
        insert_sorted(voice, e);
        first.get_or_insert(id);
    }
    (first.expect("at least one piece"), end)
}

/// What hangs on an event whose duration changes: [`place`] writes a new
/// event over it, and these carry its marks across.
pub(super) struct Attached {
    event: Event,
    graces: Vec<Event>,
    lyrics: Vec<notare_model::Lyric>,
    texts: Vec<Text>,
    lines: Vec<Line>,
}

impl Attached {
    pub(super) fn of(section: &Section, loc: &Loc, index: usize) -> Self {
        let voice = &section.staves[&loc.staff].voices[loc.voice];
        let event = voice[index].clone();
        let on = |id: &str| id == event.id;
        Attached {
            graces: voice[..index]
                .iter()
                .filter(|e| e.grace.is_some() && e.at == event.at)
                .cloned()
                .collect(),
            lyrics: section
                .lyrics
                .iter()
                .filter(|l| on(&l.event))
                .cloned()
                .collect(),
            texts: section
                .texts
                .iter()
                .filter(|t| t.event.as_deref().is_some_and(on))
                .cloned()
                .collect(),
            lines: section
                .lines
                .iter()
                .filter(|l| on(&l.from) || on(&l.to))
                .cloned()
                .collect(),
            event,
        }
    }

    /// Puts back what [`place`] dropped, on event `id`.
    pub(super) fn restore(self, section: &mut Section, loc: &Loc, id: &str) {
        let mut next = next_event_number(section);
        let voice = &mut section
            .staves
            .get_mut(&loc.staff)
            .expect("just written")
            .voices[loc.voice];
        let Some(i) = voice.iter().position(|e| e.id == id) else {
            return;
        };
        let e = &mut voice[i];
        e.articulations = self.event.articulations;
        e.stem = self.event.stem;
        e.beam = self.event.beam;
        e.slash = self.event.slash;
        e.tremolo = self.event.tremolo;
        e.arpeggio = self.event.arpeggio;
        e.cue = self.event.cue;
        e.extra = self.event.extra;
        let kept = |id: &str| voice.iter().any(|e| e.id == id);
        if !self.graces.iter().any(|g| kept(&g.id)) {
            for mut g in self.graces.into_iter().rev() {
                g.id = format!("e{next}");
                next += 1;
                voice.insert(i, g);
            }
        }
        let all: Vec<String> = section
            .staves
            .values()
            .flat_map(|c| c.voices.iter().flatten().map(|e| e.id.clone()))
            .collect();
        let old = &self.event.id;
        for mut l in self.lyrics {
            l.event = id.to_owned();
            if !section.lyrics.contains(&l) {
                section.lyrics.push(l);
            }
        }
        for mut t in self.texts {
            t.event = Some(id.to_owned());
            if !section.texts.iter().any(|x| x.id == t.id) {
                section.texts.push(t);
            }
        }
        for mut l in self.lines {
            for end in [&mut l.from, &mut l.to] {
                if end == old {
                    *end = id.to_owned();
                }
            }
            if all.contains(&l.from)
                && all.contains(&l.to)
                && !section.lines.iter().any(|x| x.id == l.id)
            {
                section.lines.push(l);
            }
        }
    }
}

fn set_notes(e: &mut Event, notes: Vec<Note>) {
    e.notes = notes;
    e.sort_notes();
    if e.notes.is_empty() {
        e.articulations.clear();
    }
}

/// Insert mode: moves everything at or after `at` to the right by `by`.
pub(super) fn shift_after(section: &mut Section, at: Fraction, by: Fraction) {
    let shift = |x: &mut Fraction| {
        if *x >= at {
            *x = *x + by;
        }
    };
    for content in section.staves.values_mut() {
        for e in content.voices.iter_mut().flatten() {
            shift(&mut e.at);
        }
        for c in &mut content.clef_changes {
            shift(&mut c.at);
        }
        for c in &mut content.cues {
            shift(&mut c.at);
        }
    }
    for c in &mut section.irregular_bars {
        shift(&mut c.at);
    }
    for c in &mut section.instrument_changes {
        shift(&mut c.at);
    }
    for c in &mut section.chord_symbols {
        shift(&mut c.at);
    }
    for c in &mut section.key_changes {
        shift(&mut c.at);
    }
    for c in &mut section.time_changes {
        shift(&mut c.at);
    }
    for c in &mut section.tempo_changes {
        shift(&mut c.at);
    }
    for c in &mut section.barlines {
        shift(&mut c.at);
    }
    for c in &mut section.rehearsal_marks {
        shift(&mut c.at);
    }
    for t in &mut section.texts {
        if let Some(a) = &mut t.at {
            shift(a);
        }
    }
}
