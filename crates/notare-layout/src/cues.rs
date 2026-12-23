//! Cue notes: music of another instrument, drawn small in a player's own part
//! while they rest, so that they know when to come in.
//!
//! The notes stay where they are written. A cue only says which stretch of
//! which staff to show, so it follows every edit there.

use notare_engine::bars::{PerformedBar, gap_rests};
use notare_engine::transpose::transpose_pitch;
use notare_model::{Clef, Cue, Event, Fraction, Notehead, Pitch, Score, Section, StaffType};

use crate::Options;
use crate::draw::{Engraver, draw_tuplets};
use crate::engrave::{CLEF_CHANGE, GeomMap, LinePlan, Seq, clef_glyph, engrave_cues};
use crate::out::Out;
use crate::prepare::{
    BarPlan, Builder, DNote, Ev, Reading, StaffRef, display_interval, tremolo_pairs, tuplet_scales,
};

/// The size of cue notes beside the player's own.
pub(crate) const SIZE: f32 = 0.7;
/// The size of the name over them.
pub(crate) const NAME_SIZE: f32 = 1.2;
/// A cue that needs more ledger lines than this in the reader's clef gets one
/// of its own.
const MOST_LEDGER_LINES: i32 = 3;
/// Between a clef and what comes after it.
const CLEF_GAP: f32 = 0.5;

/// What a small note belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InCue {
    /// The place of its cue in the staff's cues. `None` for a note that is
    /// stored as a cue on the staff itself.
    index: Option<usize>,
    /// The way all of its stems go, away from the player's rests.
    pub stems_up: bool,
    /// The clef of the cue, when the reader's does not suit it.
    clef: Option<Clef>,
}

impl InCue {
    /// It is stored on the staff itself.
    pub fn is_stored(self) -> bool {
        self.index.is_none()
    }
}

/// A clef drawn for cue notes: theirs before them, or the reader's after.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CueClef {
    /// It stands before this position, which can be the end of the bar.
    pub at: Fraction,
    pub clef: Clef,
    /// Room for the accidentals between it and the notes.
    pub room: f32,
}

impl CueClef {
    fn width(self) -> f32 {
        clef_glyph(self.clef).0.advance * CLEF_CHANGE + CLEF_GAP
    }

    /// The room before the notes at its position.
    pub fn space(self) -> f32 {
        self.width() + self.room + 0.3
    }

    /// Its x, when the notes at its position are at `x`.
    pub fn x(self, x: f32) -> f32 {
        x - self.room - self.width()
    }
}

/// The cue notes of one staff in one bar.
#[derive(Debug, Clone, Default)]
pub(crate) struct CueBar<'a> {
    pub events: Vec<Ev<'a>>,
    /// The clef that is still in force at the start of the bar.
    pub clef_before: Option<Clef>,
    pub clefs: Vec<CueClef>,
    /// The name of the instrument that plays, where a cue starts.
    pub names: Vec<(Fraction, String)>,
}

/// The cue notes of one staff once they are drawn, at the size they have on
/// it.
#[derive(Default)]
pub(crate) struct CueMusic {
    /// What was drawn on each line. Empty when the staff has no cue notes.
    outs: Vec<Out>,
    pub geoms: GeomMap,
    pub seqs: [Vec<Seq>; 4],
}

impl CueMusic {
    /// What was drawn on a line.
    pub fn on_line(&self, li: usize) -> Option<&Out> {
        self.outs.get(li)
    }

    /// Hands over what was drawn on a line, to put it on the staff.
    pub fn take(&mut self, li: usize) -> Option<Out> {
        self.outs.get_mut(li).map(std::mem::take)
    }
}

impl Engraver<'_, '_> {
    /// Draws the cue notes of staff `s` on every line, with their ties, slurs
    /// and tuplets. They are drawn at the usual size on a larger staff, and
    /// then made smaller.
    pub(crate) fn cue_music(&self, lines: &[LinePlan], s: usize) -> CueMusic {
        let mut music = CueMusic::default();
        if self.bars.iter().all(|bar| bar.cues[s].events.is_empty()) {
            return music;
        }
        let larger = lines.iter().map(|line| line.smaller(self.bars, SIZE));
        let lines: Vec<LinePlan> = larger.collect();
        let mut outs: Vec<Vec<Out>> = Vec::new();
        let mut geoms = GeomMap::new();
        let mut tuplets = Vec::new();
        for (li, line) in lines.iter().enumerate() {
            let mut out = Out::smaller(SIZE);
            let (staff, seqs) = (&self.staves[s], &mut music.seqs);
            let bars = self.bars;
            engrave_cues(
                &mut out,
                bars,
                line,
                li,
                s,
                staff,
                &mut geoms,
                seqs,
                &mut tuplets,
            );
            outs.push(vec![out]);
        }
        self.ties(&mut outs, &lines, 0, &music.seqs);
        let slurs = self.slurs(&mut outs, &lines, 0, &geoms);
        draw_tuplets(&mut outs, 0, &mut tuplets, &slurs);
        for seq in music.seqs.iter_mut().flatten() {
            seq.geom = seq.geom.scaled(SIZE);
        }
        let geoms = geoms.into_iter();
        music.geoms = geoms.map(|(key, g)| (key, g.scaled(SIZE))).collect();
        let stored = |entry: usize, id: &str| self.stored_on(s, entry, id);
        for mut out in outs.into_iter().flatten() {
            // Only the staff's own notes can be selected.
            out.heads.retain(|h| stored(h.entry, &h.event));
            let mut small = Out::default();
            out.append_scaled(&mut small, SIZE, 0.0, 0.0);
            music.outs.push(small);
        }
        music
    }

    /// Whether an event is stored on staff `s`, rather than shown there as a
    /// cue.
    pub(crate) fn stored_on(&self, s: usize, entry: usize, id: &str) -> bool {
        let content = self.order[entry].section.staves.get(self.staves[s].music());
        let mut events = content.into_iter().flat_map(|c| c.voices.iter().flatten());
        events.any(|e| e.id == id)
    }
}

/// The staff a cue comes from.
pub(crate) fn source<'a>(score: &'a Score, cue: &Cue) -> Option<StaffRef<'a>> {
    score.instruments.iter().find_map(|inst| {
        let n = inst.staves.iter().position(|s| s.id == cue.from)?;
        Some(StaffRef {
            inst,
            staff: &inst.staves[n],
            first_of_inst: n == 0,
            inst_staves: inst.staves.len(),
        })
    })
}

/// What stands over a cue: its own label, or the name of the instrument it
/// comes from, in full or short.
pub(crate) fn label(score: &Score, section: &Section, cue: &Cue, full: bool) -> String {
    if let Some(label) = &cue.label {
        return label.clone();
    }
    let Some(source) = source(score, cue) else {
        return String::new();
    };
    let inst = section.instrument_at(source.inst, cue.at);
    let short = inst.short_name.filter(|_| !full);
    short.unwrap_or(inst.name).to_owned()
}

/// How a reader sees the cue notes of another staff.
struct Seen {
    /// Only the rhythm, with crosses: drums on a staff without a drum map, or
    /// any notes on a staff without room for their pitches.
    rhythm: bool,
    clef: Option<Clef>,
    stems_up: bool,
}

/// The number of ledger lines a staff position needs.
fn ledger_lines(pos: i32) -> i32 {
    ((pos - 8) / 2).max(-pos / 2).max(0)
}

/// The events of a cue: voice by voice, those that start inside it.
fn events<'a>(
    section: &'a Section,
    source: &StaffRef<'a>,
    cue: &Cue,
) -> impl Iterator<Item = (usize, &'a Vec<Event>)> {
    let only = cue.voice.map(usize::from);
    let content = section.staves.get(source.music());
    let voices = content
        .into_iter()
        .flat_map(|c| c.voices.iter().enumerate());
    voices.filter(move |(v, _)| only.is_none_or(|only| *v == only))
}

fn see(
    section: &Section,
    reader: &StaffRef<'_>,
    source: &StaffRef<'_>,
    cue: &Cue,
    options: &Options,
) -> Seen {
    let drums = |s: &StaffRef<'_>| s.staff.staff_type == StaffType::Percussion;
    let five_lines = !reader.is_tab() && reader.shape().lines() == 5;
    if !five_lines || drums(source) {
        return Seen {
            rhythm: !five_lines || !drums(reader),
            clef: None,
            stems_up: true,
        };
    }
    let inside = |e: &&Event| e.at >= cue.at && e.at < cue.at + cue.dur;
    let notes: Vec<i32> = events(section, source, cue)
        .flat_map(|(_, voice)| voice.iter().filter(inside))
        .flat_map(|e| {
            let interval = display_interval(section, reader.inst, options, e.at);
            let pitches = e.notes.iter().filter_map(|n| n.pitch());
            pitches.map(move |p| transpose_pitch(p, interval).diatonic_index())
        })
        .collect();
    let worst = |clef: Clef| {
        let bottom = clef.bottom_line().diatonic_index();
        let lines = notes.iter().map(|n| ledger_lines(n - bottom));
        lines.max().unwrap_or(0)
    };
    let own = reader.clef_at(section, cue.at);
    let need = worst(own);
    let theirs = source.staff.clef;
    let choices = [theirs, Clef::Treble, Clef::Bass];
    let pitched = |c: &Clef| !matches!(c, Clef::Percussion | Clef::Tab | Clef::Other(_));
    let best = choices
        .into_iter()
        .filter(pitched)
        .min_by_key(|c| worst(*c));
    let clef = best.filter(|c| drums(reader) || need > MOST_LEDGER_LINES && worst(*c) < need);
    let bottom = clef.unwrap_or(own).bottom_line().diatonic_index();
    let sum: i32 = notes.iter().map(|n| n - bottom - 4).sum();
    Seen {
        rhythm: false,
        clef,
        stems_up: sum >= 0,
    }
}

/// The longest plain or dotted value that is not longer than `written`.
fn value_within(written: Fraction) -> Fraction {
    let mut value = Fraction::new(4, 1);
    while value > Fraction::new(1, 128) {
        let half = Fraction::new(value.num(), value.den() * 2);
        for shown in [value + half, value] {
            if shown <= written {
                return shown.reduced();
            }
        }
        value = half;
    }
    written
}

/// Leaves only the rhythm of a cue: crosses in the middle of the staff, apart
/// when there are two voices.
fn rhythm_only(ev: &mut Ev<'_>, pos: i32) {
    if ev.slash {
        return;
    }
    let flatten = |ev: &mut Ev<'_>| {
        let tied = ev.notes.iter().find(|n| n.tie).or(ev.notes.first());
        let note = tied.map(|n| DNote {
            pos,
            pitch: Pitch::from_diatonic_index(pos),
            accidental: None,
            tie: n.tie,
            index: n.index,
            head: Notehead::Cross,
            ghost: false,
            stem: None,
            fret: None,
        });
        ev.notes = note.into_iter().collect();
    };
    flatten(ev);
    ev.graces.iter_mut().for_each(flatten);
}

/// Where cue notes can be: the stretch of a bar that is in the cue, without
/// the player's own notes.
struct Free {
    from: Fraction,
    to: Fraction,
    busy: Vec<(Fraction, Fraction)>,
}

impl Free {
    /// How far a note that starts at `at` can last. `None` where the player
    /// plays.
    fn until(&self, at: Fraction) -> Option<Fraction> {
        if at < self.from || at >= self.to || self.busy.iter().any(|b| b.0 <= at && at < b.1) {
            return None;
        }
        let next = self.busy.iter().map(|b| b.0).filter(|b| *b > at).min();
        Some(next.map_or(self.to, |next| next.min(self.to)))
    }
}

impl Builder<'_> {
    /// The cue notes of a staff in one bar. `cell` has the player's own
    /// events, and `stored` the notes that are cues on the staff itself.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cue_bar<'a>(
        &mut self,
        score: &'a Score,
        s: usize,
        reader: &StaffRef<'a>,
        section: &'a Section,
        pb: &PerformedBar,
        cell: &mut [Ev<'a>],
        stored: Vec<Ev<'a>>,
    ) -> CueBar<'a> {
        let mut bar = CueBar::default();
        let mut voices = add_stored(&mut bar, stored);
        let content = section.staves.get(&reader.staff.id);
        let cues = content.filter(|_| self.cue_notes && !reader.frets_only());
        let (start, end) = (pb.bar.start, pb.bar.end());
        for (index, cue) in cues.into_iter().flat_map(|c| c.cues.iter().enumerate()) {
            let busy = cell.iter().filter(|ev| !ev.is_rest());
            let free = Free {
                from: cue.at.max(start),
                to: (cue.at + cue.dur).min(end),
                busy: busy.map(|ev| (ev.at, ev.at + ev.dur)).collect(),
            };
            let Some(source) = source(score, cue).filter(|_| free.from < free.to) else {
                continue;
            };
            let first = bar.events.len();
            let seen = see(section, reader, &source, cue, self.options);
            let count = events(section, &source, cue).filter(|v| !v.1.is_empty());
            let several = count.count() > 1;
            for (v, voice) in events(section, &source, cue) {
                let mut shown = self.cue_voice(s, v, voice, section, reader, &source, &seen, &free);
                if shown.iter().all(Ev::is_rest) {
                    continue;
                }
                if seen.rhythm {
                    let middle = 8 - (reader.shape().middle() * 2.0).round() as i32;
                    let apart = match (several, v % 2) {
                        (false, _) => 0,
                        (true, 0) => 2,
                        (true, _) => -2,
                    };
                    for ev in &mut shown {
                        rhythm_only(ev, middle + apart);
                    }
                }
                if first == bar.events.len() {
                    fill(&mut shown, pb, &free);
                }
                for ev in &mut shown {
                    ev.voice = voices;
                    ev.cue = Some(InCue {
                        index: Some(index),
                        stems_up: seen.stems_up,
                        clef: seen.clef,
                    });
                }
                voices += 1;
                bar.events.append(&mut shown);
            }
        }
        bar.events.retain(|ev| ev.voice < 4);
        bar.events
            .sort_by(|a, b| a.voice.cmp(&b.voice).then(a.at.cmp(&b.at)));
        for rest in cell.iter_mut().filter(|ev| ev.is_rest()) {
            let end = rest.at + rest.dur;
            let mut over = bar
                .events
                .iter()
                .filter(|ev| ev.at < end && ev.at + ev.dur > rest.at);
            rest.under_cue = over.next().and_then(|ev| Some(ev.cue?.stems_up));
        }
        bar
    }

    /// One voice of a cue in one bar, as its reader sees it.
    #[allow(clippy::too_many_arguments)]
    fn cue_voice<'a>(
        &mut self,
        s: usize,
        v: usize,
        voice: &'a [Event],
        section: &'a Section,
        reader: &StaffRef<'a>,
        source: &StaffRef<'a>,
        seen: &Seen,
        free: &Free,
    ) -> Vec<Ev<'a>> {
        let content = section.staves.get(source.music());
        let scales = content.map(tuplet_scales).unwrap_or_default();
        let tremolos = content.map(tremolo_pairs).unwrap_or_default();
        let mut accidentals = Default::default();
        let mut graces = Vec::new();
        let mut out = Vec::new();
        for event in voice {
            let Some(until) = free.until(event.at) else {
                graces.clear();
                continue;
            };
            let mut reading = Reading {
                clef: seen
                    .clef
                    .unwrap_or_else(|| reader.clef_at(section, event.at)),
                bottom_pos: source.shape().bottom_pos(),
                ..Reading::of(section, reader, self.options, event.at)
            };
            reading.tab = None;
            reading.drums = source.staff;
            // Ties of the cue are its own.
            let place = (s, 4 + v);
            if event.grace.is_some() {
                graces.push(self.event(place, event, reading, &[], &scales, &mut accidentals));
                continue;
            }
            let mut ev = self.event(place, event, reading, &[], &scales, &mut accidentals);
            ev.graces = std::mem::take(&mut graces);
            let end = ev.at + ev.dur;
            if end > until {
                // The rest of a long note is cut off where the player comes in.
                let left = until - ev.at;
                let (num, den) = (left.num() * ev.dur.den(), left.den() * ev.dur.num());
                let written = ev.written;
                ev.dur = left;
                ev.written = value_within(Fraction::new(written.num() * num, written.den() * den));
            } else if let Some(pair) = tremolos.iter().find(|t| t.0 == event.id)
                && end < free.to
            {
                ev.tremolo_to_next = Some(pair.2);
            }
            out.push(ev);
        }
        // Both notes of a tremolo are written as long as the two together.
        let pairs = |id: &str| tremolos.iter().any(|t| t.0 == id || t.1 == id);
        for i in 0..out.len() {
            let whole = i > 0 && out[i - 1].tremolo_to_next.is_some();
            let ev = &mut out[i];
            if (whole || ev.tremolo_to_next.is_some()) && ev.src.is_some_and(|s| pairs(&s.id)) {
                ev.written = ev.written * 2;
            }
        }
        out
    }
}

/// Puts the notes that are stored as cues on the staff itself in a bar.
/// Returns the number of voices they take.
fn add_stored<'a>(bar: &mut CueBar<'a>, stored: Vec<Ev<'a>>) -> usize {
    let mut voices: Vec<usize> = stored.iter().map(|ev| ev.voice).collect();
    voices.sort_unstable();
    voices.dedup();
    let notes = stored.iter().flat_map(|ev| &ev.notes);
    let stems_up = notes.map(|n| n.pos - 4).sum::<i32>() >= 0;
    for mut ev in stored {
        ev.voice = voices.iter().position(|v| *v == ev.voice).unwrap_or(0);
        ev.cue = Some(InCue {
            index: None,
            stems_up,
            clef: None,
        });
        bar.events.push(ev);
    }
    voices.len()
}

/// Fills the gaps between cue notes with small rests.
fn fill(shown: &mut Vec<Ev<'_>>, pb: &PerformedBar, free: &Free) {
    let events = shown.iter().map(|ev| (ev.at, ev.at + ev.dur));
    let outside = [(pb.bar.start, free.from), (free.to, pb.bar.end())];
    let mut taken: Vec<_> = events
        .chain(outside)
        .chain(free.busy.iter().copied())
        .filter(|(from, to)| from < to)
        .collect();
    taken.sort();
    let rests = gap_rests(&pb.bar, taken);
    shown.extend(rests.iter().map(|r| Ev::rest(r.at, r.dur, false)));
    shown.sort_by_key(|ev| ev.at);
}

/// Something in a staff's music, in the order it is played.
#[derive(Clone, Copy)]
struct Item {
    bar: usize,
    at: Fraction,
    cue: Option<InCue>,
}

/// Works out where the clefs and the names of cues go, once every bar has its
/// notes.
pub(crate) fn finish(score: &Score, bars: &mut [BarPlan<'_>], staves: &[StaffRef<'_>]) {
    for (s, reader) in staves.iter().enumerate() {
        let mut items: Vec<Item> = Vec::new();
        for (b, bar) in bars.iter().enumerate() {
            let own = bar.cells[s].iter().filter(|ev| !ev.is_rest());
            let mut here: Vec<Item> = own
                .chain(&bar.cues[s].events)
                .map(|ev| Item {
                    bar: b,
                    at: ev.at,
                    cue: ev.cue,
                })
                .collect();
            here.sort_by_key(|item| item.at);
            items.extend(here);
        }
        let mut named: Vec<(usize, usize)> = Vec::new();
        let mut clef: Option<Clef> = None;
        for (i, item) in items.iter().enumerate() {
            let entry = bars[item.bar].entry_index;
            if let Some(index) = item.cue.and_then(|c| c.index)
                && !named.contains(&(entry, index))
            {
                named.push((entry, index));
                let section = bars[item.bar].section;
                let cue = &section.staves[&reader.staff.id].cues[index];
                let name = label(score, section, cue, false);
                bars[item.bar].cues[s].names.push((item.at, name));
            }
            let wanted = item.cue.and_then(|c| c.clef);
            let before = std::mem::replace(&mut clef, wanted);
            let Some(theirs) = wanted else { continue };
            if before != wanted {
                put_clef(bars, s, item.bar, item.at, theirs);
            }
            // The reader's clef returns before their next note, or at the end
            // of the bar when nothing follows in it.
            let next = items.get(i + 1);
            let next_clef = next.and_then(|n| n.cue).and_then(|c| c.clef);
            let same_cue = |n: &Item| {
                let index = |item: &Item| item.cue.and_then(|c| c.index);
                index(n) == index(item) && bars[n.bar].entry_index == entry
            };
            if next_clef == wanted && next.is_some_and(same_cue) {
                let to = next.map_or(item.bar, |n| n.bar);
                for bar in &mut bars[item.bar + 1..=to.max(item.bar)] {
                    bar.cues[s].clef_before = Some(theirs);
                }
                continue;
            }
            let here = next.filter(|n| n.bar == item.bar);
            if here.is_some() && next_clef.is_some() {
                continue;
            }
            clef = None;
            if next.is_none() && item.bar + 1 == bars.len() {
                continue;
            }
            let at = here.map_or(bars[item.bar].end(), |n| n.at);
            let own = reader.clef_at(bars[item.bar].section, item.at);
            put_clef(bars, s, item.bar, at, own);
        }
    }
}

fn put_clef(bars: &mut [BarPlan<'_>], s: usize, bar: usize, at: Fraction, clef: Clef) {
    let room = 0.0;
    bars[bar].cues[s].clefs.push(CueClef { at, clef, room });
}
