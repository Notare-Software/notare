//! Turns a score into bars of positioned events: what to draw on every staff,
//! with written pitches, accidentals and horizontal spacing, before the music
//! is broken into lines.

use std::collections::{BTreeMap, HashMap};

use notare_engine::PerformedEntry;
use notare_engine::bars::{PerformedBar, performed_bars};
use notare_engine::transpose::{
    UNISON, add_intervals, interval_from_semitones, respell_for_key, transpose_pitch,
    transposed_key, written_interval,
};
use notare_model::{
    AccidentalDisplay, BarlineType, Clef, Event, Fraction, Instrument, Pitch, Score, Section,
    Staff, Step, TimeSignature, Transposition,
};

use crate::Options;
use crate::metrics as m;
use crate::text::text_width;

/// A staff being shown.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StaffRef<'a> {
    pub inst: &'a Instrument,
    pub staff: &'a Staff,
    /// True for the first staff of its instrument.
    pub first_of_inst: bool,
    /// Number of staves the instrument has.
    pub inst_staves: usize,
}

/// One note as written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DNote {
    /// Half spaces above the bottom line.
    pub pos: i32,
    /// The written pitch.
    pub pitch: Pitch,
    /// Accidental to draw, and whether in parentheses.
    pub accidental: Option<(i8, bool)>,
    /// Tied to the next note of the same pitch.
    pub tie: bool,
}

/// One event as drawn: a note, chord, rest or slash.
#[derive(Debug, Clone)]
pub(crate) struct Ev<'a> {
    pub at: Fraction,
    pub dur: Fraction,
    /// The written value, after tuplet ratios.
    pub written: Fraction,
    pub voice: usize,
    pub src: Option<&'a Event>,
    /// A rest that fills the whole bar.
    pub whole_bar: bool,
    pub slash: bool,
    /// Notes sorted from low to high; empty for a rest or slash.
    pub notes: Vec<DNote>,
    /// Grace notes before the event.
    pub graces: Vec<Ev<'a>>,
}

impl Ev<'_> {
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty() && !self.slash
    }
}

/// One bar ready to draw.
#[derive(Debug, Clone)]
pub(crate) struct BarPlan<'a> {
    pub perf: PerformedBar,
    pub entry_index: usize,
    pub section: &'a Section,
    /// First bar of its arrangement entry.
    pub section_start: bool,
    pub time: TimeSignature,
    /// Draw the key signature at the start of the bar.
    pub show_key: bool,
    /// Draw the time signature at the start of the bar.
    pub show_time: bool,
    /// A section joined after a key or time change: double barline before.
    pub double_before: bool,
    pub end_barline: BarlineType,
    /// The next bar completes this one (a merged pick-up): no barline, no line break.
    pub join_next: bool,
    /// Events per shown staff.
    pub cells: Vec<Vec<Ev<'a>>>,
    /// Column positions: (section time, x from the content start). The last
    /// column is the bar end.
    pub cols: Vec<(Fraction, f32)>,
    /// Width of the header drawn at the start of the bar (key, time).
    pub lead: f32,
    /// Natural width of the content.
    pub content: f32,
    /// Displayed key per staff at the bar start (for the header).
    pub staff_keys: Vec<i8>,
}

impl BarPlan<'_> {
    pub fn start(&self) -> Fraction {
        self.perf.bar.start
    }
    pub fn end(&self) -> Fraction {
        self.perf.bar.end()
    }

    /// x of a section-time position inside the bar, from the content start.
    pub fn x_at(&self, at: Fraction) -> f32 {
        let cols = &self.cols;
        match cols.binary_search_by(|c| c.0.cmp(&at)) {
            Ok(i) => cols[i].1,
            Err(0) => cols[0].1,
            Err(i) if i >= cols.len() => cols[cols.len() - 1].1,
            Err(i) => {
                let (a, b) = (cols[i - 1], cols[i]);
                let t = ((at - a.0).to_f64() / (b.0 - a.0).to_f64()) as f32;
                a.1 + (b.1 - a.1) * t
            }
        }
    }

    /// True when every shown event on the staff is a rest.
    pub fn staff_empty(&self, staff: usize) -> bool {
        self.cells[staff].iter().all(|e| e.is_rest())
    }
}

/// The shown staves for the options' target.
pub(crate) fn target_staves<'a>(score: &'a Score, options: &Options) -> Vec<StaffRef<'a>> {
    let wanted: Option<Vec<&str>> = options.target.as_deref().map(|target| {
        score
            .views
            .iter()
            .find(|v| v.id == target)
            .map(|v| v.instruments.iter().map(String::as_str).collect())
            .unwrap_or_else(|| vec![target])
    });
    score
        .instruments
        .iter()
        .filter(|i| wanted.as_ref().is_none_or(|w| w.contains(&i.id.as_str())))
        .flat_map(|inst| {
            inst.staves
                .iter()
                .enumerate()
                .map(move |(n, staff)| StaffRef {
                    inst,
                    staff,
                    first_of_inst: n == 0,
                    inst_staves: inst.staves.len(),
                })
        })
        .collect()
}

/// The interval from concert pitch to what a staff shows in a section: the
/// instrument's transposition (with Instrument Pitch on) plus the viewer's
/// transpose, spelled for the section's key.
pub(crate) fn display_interval(
    section: &Section,
    inst: &Instrument,
    options: &Options,
) -> Transposition {
    let mut interval = interval_from_semitones(options.transpose);
    if options.instrument_pitch
        && let Some(t) = inst.transposition
    {
        interval = add_intervals(interval, written_interval(t));
    }
    if interval == UNISON {
        return interval;
    }
    respell_for_key(section.key.fifths, interval)
}

/// The viewer-transposed (concert) interval for Chord Symbols on a staff.
pub(crate) fn chord_interval(
    section: &Section,
    inst: &Instrument,
    options: &Options,
) -> Transposition {
    display_interval(section, inst, options)
}

/// Diatonic index of the bottom staff line for a clef.
pub(crate) fn bottom_line(clef: Clef) -> i32 {
    match clef {
        Clef::Treble | Clef::Percussion | Clef::Tab => 4 * 7 + 2, // E4
        Clef::Treble8vb => 3 * 7 + 2,                             // E3
        Clef::Bass => 2 * 7 + 4,                                  // G2
        Clef::Alto => 3 * 7 + 3,                                  // F3
        Clef::Tenor => 3 * 7 + 1,                                 // D3
    }
}

/// The alteration the key signature gives a letter name.
pub(crate) fn key_alter(fifths: i8, step: Step) -> i8 {
    const SHARP_ORDER: [Step; 7] = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ];
    let n = fifths.unsigned_abs() as usize;
    if fifths > 0 && SHARP_ORDER[..n].contains(&step) {
        1
    } else if fifths < 0 && SHARP_ORDER.iter().rev().take(n).any(|s| *s == step) {
        -1
    } else {
        0
    }
}

/// Concert key at a position in a section.
pub(crate) fn key_at(section: &Section, at: Fraction) -> i8 {
    section
        .key_changes
        .iter()
        .filter(|c| c.at <= at)
        .max_by_key(|c| c.at)
        .map_or(section.key.fifths, |c| c.key.fifths)
}

/// Clef in force on a staff at a position.
pub(crate) fn clef_at(section: &Section, staff: &Staff, at: Fraction) -> Clef {
    section
        .staves
        .get(&staff.id)
        .and_then(|c| {
            c.clef_changes
                .iter()
                .filter(|ch| ch.at <= at)
                .max_by_key(|ch| ch.at)
                .map(|ch| ch.clef)
        })
        .unwrap_or(staff.clef)
}

/// Octaves an ottava line moves written notes (8va: -1, 8vb: +1).
fn ottava_shift(kind: &str) -> Option<i32> {
    match kind {
        "ottava.8va" => Some(-1),
        "ottava.15ma" => Some(-2),
        "ottava.8vb" => Some(1),
        "ottava.15mb" => Some(2),
        _ => None,
    }
}

/// Spacing for a stretch of time, in staff spaces.
pub(crate) fn space_for(d: Fraction) -> f32 {
    let q = (d.to_f64() * 4.0).max(1.0 / 32.0);
    (1.3 + 2.3 * q.sqrt()) as f32
}

/// The written value of a duration: plain note value and number of dots.
pub(crate) fn note_value(written: Fraction) -> (Fraction, u32) {
    let w = written.reduced();
    let mut v = Fraction::new(4, 1);
    while v > w && v > Fraction::new(1, 128) {
        v = Fraction::new(v.num(), v.den() * 2);
    }
    if v == w {
        return (v, 0);
    }
    let half = Fraction::new(v.num(), v.den() * 2);
    if v + half == w {
        return (v, 1);
    }
    let quarter = Fraction::new(v.num(), v.den() * 4);
    if v + half + quarter == w {
        return (v, 2);
    }
    // An unmarked tuplet note looks like the next longer plain value.
    (Fraction::new(v.num() * 2, v.den()).reduced(), 0)
}

struct Builder<'o> {
    options: &'o Options,
    /// Per (staff, voice): written pitches tied from the previous event.
    tied: HashMap<(usize, usize), Vec<Pitch>>,
}

/// Plans every bar of the performance.
pub(crate) fn plan<'a>(
    order: &[PerformedEntry<'a>],
    staves: &[StaffRef<'a>],
    options: &Options,
) -> Vec<BarPlan<'a>> {
    let perf = performed_bars(order);
    let mut builder = Builder {
        options,
        tied: HashMap::new(),
    };
    let mut bars: Vec<BarPlan<'a>> = Vec::with_capacity(perf.len());
    let mut prev_sig: Option<(i8, TimeSignature)> = None;
    for (i, pb) in perf.iter().enumerate() {
        let performed = &order[pb.entry];
        let section = performed.section;
        let section_start = i == 0 || perf[i - 1].entry != pb.entry;
        let key = key_at(section, pb.bar.start);
        let time = pb.bar.time;
        let key_change_here = section
            .key_changes
            .iter()
            .any(|c| c.at == pb.bar.start && !c.at.is_zero());
        let time_change_here = section.time_changes.iter().any(|c| c.at == pb.bar.start);
        let changed = prev_sig.is_some_and(|(k, t)| k != key || t != time);
        let show_key =
            prev_sig.is_some_and(|(k, _)| k != key) || (key_change_here && prev_sig.is_some());
        let show_time =
            prev_sig.is_some_and(|(_, t)| t != time) || (time_change_here && prev_sig.is_some());
        let double_before = section_start && changed && i > 0 && !pb.merged;
        prev_sig = Some((key, time));

        let join_next = perf.get(i + 1).is_some_and(|n| n.merged);
        let is_last = i + 1 == perf.len();
        let end = pb.bar.end();
        let next_changes = perf.get(i + 1).is_some_and(|n| {
            n.entry != pb.entry && {
                let ns = order[n.entry].section;
                key_at(ns, n.bar.start) != key_at(section, end) || n.bar.time != time
            }
        });
        let end_barline = if is_last {
            BarlineType::Final
        } else if let Some(b) = section.barlines.iter().find(|b| b.at == end) {
            b.barline_type
        } else if next_changes && !join_next {
            BarlineType::Double
        } else {
            BarlineType::Single
        };

        let cells = staves
            .iter()
            .enumerate()
            .map(|(s, staff)| builder.cell(s, staff, performed, pb))
            .collect::<Vec<_>>();
        let staff_keys = staves
            .iter()
            .map(|st| transposed_key(key, display_interval(section, st.inst, options)))
            .collect::<Vec<_>>();

        let mut bar = BarPlan {
            perf: *pb,
            entry_index: pb.entry,
            section,
            section_start,
            time,
            show_key,
            show_time,
            double_before,
            end_barline,
            join_next,
            cells,
            cols: Vec::new(),
            lead: 0.0,
            content: 0.0,
            staff_keys,
        };
        space_bar(&mut bar, performed, staves, options);
        bars.push(bar);
    }
    bars
}

impl Builder<'_> {
    fn cell<'a>(
        &mut self,
        s: usize,
        staff: &StaffRef<'a>,
        performed: &PerformedEntry<'a>,
        pb: &PerformedBar,
    ) -> Vec<Ev<'a>> {
        let section = performed.section;
        let (start, end) = (pb.bar.start, pb.bar.end());
        let interval = display_interval(section, staff.inst, self.options);
        let content = section.staves.get(&staff.staff.id);
        let mut out: Vec<Ev<'a>> = Vec::new();

        // Ottava spans on this staff, as (from, to-end, shift).
        let mut ottavas = Vec::new();
        if let Some(content) = content {
            let find = |id: &str| content.voices.iter().flatten().find(|e| e.id == id);
            for line in &section.lines {
                if let Some(shift) = ottava_shift(&line.line_type)
                    && let (Some(a), Some(b)) = (find(&line.from), find(&line.to))
                {
                    ottavas.push((a.at, b.at + b.dur, shift));
                }
            }
        }
        let tuplet_scale = content.map(tuplet_scales).unwrap_or_default();

        // Accidentals in force this bar: (step, octave) -> alter.
        let mut state: HashMap<(i32, i8), i8> = HashMap::new();
        let voices: &[Vec<Event>] = content.map_or(&[], |c| c.voices.as_slice());
        for (v, voice) in voices.iter().enumerate() {
            let mut graces: Vec<&'a Event> = Vec::new();
            for event in voice {
                if event.at < start || event.at >= end {
                    continue;
                }
                if event.grace.is_some() {
                    graces.push(event);
                    continue;
                }
                let mut ev = self.event(
                    s,
                    v,
                    event,
                    section,
                    staff.staff,
                    interval,
                    &ottavas,
                    &tuplet_scale,
                    &mut state,
                    false,
                );
                ev.graces = graces
                    .drain(..)
                    .map(|g| {
                        self.event(
                            s,
                            v,
                            g,
                            section,
                            staff.staff,
                            interval,
                            &ottavas,
                            &tuplet_scale,
                            &mut state,
                            true,
                        )
                    })
                    .collect();
                out.push(ev);
            }
        }

        // Fill gaps in the first voice with rests, so every bar is complete.
        let bar_len = pb.bar.length;
        let mut filled = Vec::new();
        let mut cursor = start;
        let first_voice: Vec<&Ev<'a>> = out.iter().filter(|e| e.voice == 0).collect();
        for e in first_voice
            .iter()
            .map(|e| (e.at, e.at + e.dur))
            .chain(std::iter::once((end, end)))
        {
            if e.0 > cursor {
                if cursor == start && e.0 == end && !pb.bar.pickup {
                    filled.push(self.rest(cursor, bar_len, true));
                } else {
                    for (at, dur) in rest_values(cursor - start, e.0 - cursor, pb.bar.time) {
                        filled.push(self.rest(start + at, dur, false));
                    }
                }
            }
            cursor = cursor.max(e.1);
        }
        for ev in &mut out {
            if ev.is_rest()
                && ev.voice == 0
                && ev.at == start
                && ev.dur == bar_len
                && !pb.bar.pickup
            {
                ev.whole_bar = true;
            }
        }
        out.extend(filled);
        out.sort_by(|a, b| a.voice.cmp(&b.voice).then(a.at.cmp(&b.at)));
        out
    }

    fn rest<'a>(&self, at: Fraction, dur: Fraction, whole_bar: bool) -> Ev<'a> {
        Ev {
            at,
            dur,
            written: dur,
            voice: 0,
            src: None,
            whole_bar,
            slash: false,
            notes: Vec::new(),
            graces: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn event<'a>(
        &mut self,
        s: usize,
        v: usize,
        event: &'a Event,
        section: &Section,
        staff: &Staff,
        interval: Transposition,
        ottavas: &[(Fraction, Fraction, i32)],
        tuplet_scale: &HashMap<&str, Fraction>,
        state: &mut HashMap<(i32, i8), i8>,
        grace: bool,
    ) -> Ev<'a> {
        let clef = clef_at(section, staff, event.at);
        let key = transposed_key(key_at(section, event.at), interval);
        let octave_shift: i32 = ottavas
            .iter()
            .filter(|o| event.at >= o.0 && event.at < o.1)
            .map(|o| o.2)
            .sum();
        let written = match tuplet_scale.get(event.id.as_str()) {
            Some(scale) if !grace => {
                Fraction::new(event.dur.num() * scale.num(), event.dur.den() * scale.den())
            }
            _ => event.dur,
        };
        let tied_in = self.tied.remove(&(s, v)).unwrap_or_default();
        let mut notes = Vec::new();
        let mut tied_out = Vec::new();
        if !event.slash {
            for note in &event.notes {
                let pitch = transpose_pitch(note.pitch, interval);
                let shown = Pitch {
                    octave: (i32::from(pitch.octave) + octave_shift) as i8,
                    ..pitch
                };
                let pos = shown.diatonic_index() - bottom_line(clef);
                let slot = (pitch.step.index(), pitch.octave);
                let in_force = state
                    .get(&slot)
                    .copied()
                    .unwrap_or_else(|| key_alter(key, pitch.step));
                let continuing = tied_in.contains(&pitch);
                let display = note.accidental.unwrap_or_default();
                let accidental = match display {
                    AccidentalDisplay::Hide => None,
                    AccidentalDisplay::Show => Some((pitch.alter, false)),
                    AccidentalDisplay::Courtesy => Some((pitch.alter, true)),
                    AccidentalDisplay::Auto if continuing => None,
                    AccidentalDisplay::Auto => {
                        (pitch.alter != in_force).then_some((pitch.alter, false))
                    }
                };
                state.insert(slot, pitch.alter);
                if note.tie {
                    tied_out.push(pitch);
                }
                notes.push(DNote {
                    pos,
                    pitch,
                    accidental,
                    tie: note.tie,
                });
            }
        }
        notes.sort_by_key(|n| n.pos);
        if !grace && !tied_out.is_empty() {
            self.tied.insert((s, v), tied_out);
        }
        Ev {
            at: event.at,
            dur: event.dur,
            written,
            voice: v,
            src: Some(event),
            whole_bar: false,
            slash: event.slash,
            notes,
            graces: Vec::new(),
        }
    }
}

/// Written value multipliers from tuplets, per event id (nested tuplets multiply).
fn tuplet_scales(content: &notare_model::StaffContent) -> HashMap<&str, Fraction> {
    let mut out: HashMap<&str, Fraction> = HashMap::new();
    for tuplet in &content.tuplets {
        let [actual, normal] = tuplet.ratio;
        if actual == 0 || normal == 0 {
            continue;
        }
        for voice in &content.voices {
            let (Some(a), Some(b)) = (
                voice.iter().position(|e| e.id == tuplet.from),
                voice.iter().position(|e| e.id == tuplet.to),
            ) else {
                continue;
            };
            for e in &voice[a..=b.max(a)] {
                let entry = out.entry(e.id.as_str()).or_insert(Fraction::new(1, 1));
                *entry = Fraction::new(
                    entry.num() * i64::from(actual),
                    entry.den() * i64::from(normal),
                );
            }
        }
    }
    out
}

/// Splits a gap into rests of plain values that start on their own beat.
pub(crate) fn rest_values(
    from: Fraction,
    len: Fraction,
    _time: TimeSignature,
) -> Vec<(Fraction, Fraction)> {
    let mut out = Vec::new();
    let mut at = from;
    let end = from + len;
    let mut guard = 0;
    while at < end && guard < 64 {
        guard += 1;
        let mut value = Fraction::new(1, 1);
        loop {
            let fits = at + value <= end;
            let aligned = {
                let q = Fraction::new(at.num() * value.den(), at.den() * value.num());
                q.reduced().den() == 1
            };
            if (fits && aligned) || value <= Fraction::new(1, 128) {
                break;
            }
            value = Fraction::new(value.num(), value.den() * 2);
        }
        let value = value.min(end - at);
        out.push((at, value));
        at = at + value;
    }
    out
}

/// Width of a key signature of `fifths` accidentals.
pub(crate) fn key_width(fifths: i8) -> f32 {
    f32::from(fifths.unsigned_abs()) * 1.0
}

/// Width of a time signature.
pub(crate) fn time_width(time: TimeSignature) -> f32 {
    let digits = time
        .beats
        .to_string()
        .len()
        .max(time.beat_type.to_string().len());
    digits as f32 * m::TIME_SIG_0.advance
}

/// Sets the bar's columns, lead and content width.
fn space_bar(
    bar: &mut BarPlan<'_>,
    performed: &PerformedEntry<'_>,
    staves: &[StaffRef<'_>],
    options: &Options,
) {
    let start = bar.start();
    let end = bar.end();

    // Header at the start of the bar.
    let mut lead = 0.0;
    if bar.show_key {
        let w = bar
            .staff_keys
            .iter()
            .map(|k| key_width(*k))
            .fold(0.0, f32::max);
        if w > 0.0 {
            lead += w + 0.8;
        }
    }
    if bar.show_time {
        lead += time_width(bar.time) + 0.8;
    }
    bar.lead = lead;

    // Onsets across all staves.
    let mut onsets: Vec<Fraction> = vec![start, end];
    let mut extra: BTreeMap<Fraction, f32> = BTreeMap::new();
    for cell in &bar.cells {
        for ev in cell {
            if !ev.whole_bar {
                onsets.push(ev.at);
            }
            let mut pad = 0.0f32;
            let accidentals = ev.notes.iter().filter(|n| n.accidental.is_some()).count();
            if accidentals > 0 {
                pad += 1.1 + 0.3 * (accidentals.min(3) as f32 - 1.0);
                if ev
                    .notes
                    .iter()
                    .any(|n| matches!(n.accidental, Some((_, true))))
                {
                    pad += 0.8;
                }
            }
            pad += ev.graces.len() as f32 * 1.3;
            let e = extra.entry(ev.at).or_default();
            *e = e.max(pad);
        }
    }
    let section = bar.section;
    for chord in &section.chord_symbols {
        if chord.at >= start && chord.at < end {
            onsets.push(chord.at);
        }
    }
    for staff in staves {
        if let Some(content) = section.staves.get(&staff.staff.id) {
            for change in &content.clef_changes {
                if change.at >= start && change.at < end && !change.at.is_zero() {
                    onsets.push(change.at);
                    let e = extra.entry(change.at).or_default();
                    *e = e.max(3.0);
                }
            }
        }
    }
    for change in &section.key_changes {
        if change.at > start && change.at < end {
            onsets.push(change.at);
            let w = bar
                .staff_keys
                .iter()
                .map(|_| key_width(change.key.fifths))
                .fold(0.0, f32::max);
            let e = extra.entry(change.at).or_default();
            *e = e.max(w + 1.0);
        }
    }
    onsets.sort();
    onsets.dedup();

    let mut cols: Vec<(Fraction, f32)> = Vec::with_capacity(onsets.len());
    let mut x = 1.0 + extra.get(&start).copied().unwrap_or(0.0);
    for (i, &at) in onsets.iter().enumerate() {
        if i > 0 {
            let d = at - onsets[i - 1];
            x += space_for(d) + extra.get(&at).copied().unwrap_or(0.0);
        }
        cols.push((at, x));
    }

    // Room for lyrics, dynamics and Chord Symbols (rules H3 to H6). Each
    // mark is an extent around its column: (time, left, right), measured
    // from the column's x.
    struct Extent {
        at: Fraction,
        left: f32,
        right: f32,
        /// Space after it to the next one in its row.
        gap: f32,
    }
    let lyrics = performed.entry.lyrics.as_ref().unwrap_or(&section.lyrics);
    let mut rows: Vec<Vec<Extent>> = Vec::new();
    // Hairpins inside the bar: (from, to, minimum distance between them).
    let mut pins: Vec<(Fraction, Fraction, f32)> = Vec::new();
    for (s, staff) in staves.iter().enumerate() {
        let find = |id: &str| {
            bar.cells[s]
                .iter()
                .find(|e| e.src.is_some_and(|src| src.id == id))
        };
        // H3: lyrics, centered on the notehead.
        let mut row: Vec<Extent> = lyrics
            .iter()
            .filter_map(|l| {
                let e = find(&l.event)?;
                let hyphen = matches!(
                    l.syllabic,
                    Some(notare_model::Syllabic::Begin | notare_model::Syllabic::Middle)
                );
                let w = text_width(&l.text, LYRIC_SIZE, false);
                let c = head_width(e) / 2.0;
                Some(Extent {
                    at: e.at,
                    left: c - w / 2.0,
                    right: c + w / 2.0,
                    gap: if hyphen { 1.6 } else { 0.8 },
                })
            })
            .collect();
        row.sort_by_key(|x| x.at);
        rows.push(row);

        // H5: dynamics centered on the notehead, other expression text
        // starting at the note.
        let mut row: Vec<Extent> = Vec::new();
        for t in &section.texts {
            if t.system || t.text_type != notare_model::TextType::Expression {
                continue;
            }
            let (at, head) = if let Some(ev) = &t.event {
                match find(ev) {
                    Some(e) => (e.at, head_width(e)),
                    None => continue,
                }
            } else if t.staff.as_deref() == Some(staff.staff.id.as_str()) {
                match t.at {
                    Some(at) if at >= start && at < end => (at, NOTEHEAD),
                    _ => continue,
                }
            } else {
                continue;
            };
            let w = crate::expression_width(&t.text);
            let dx = t.offset.map_or(0.0, |o| o.x as f32);
            let left = if crate::is_dynamic(&t.text) {
                head / 2.0 - w / 2.0
            } else {
                0.0
            } + dx;
            row.push(Extent {
                at,
                left,
                right: left + w,
                gap: 0.8,
            });
        }
        row.sort_by(|a, b| a.at.cmp(&b.at).then(a.left.total_cmp(&b.left)));
        for l in &section.lines {
            if !l.line_type.starts_with("hairpin") {
                continue;
            }
            let (Some(a), Some(b)) = (find(&l.from), find(&l.to)) else {
                continue;
            };
            let dyn_at = |at: Fraction| row.iter().find(|x| x.at == at);
            let from = dyn_at(a.at).map_or(0.0, |d| d.right + 0.4);
            let to = dyn_at(b.at).map_or(head_width(b), |d| d.left - 0.4);
            pins.push((a.at, b.at, from - to + 2.0));
        }
        rows.push(row);

        // H6: Chord Symbols, centered on the beat's notehead.
        if staff.inst.show_chord_symbols {
            let mut row: Vec<Extent> = section
                .chord_symbols
                .iter()
                .filter(|c| c.at >= start && c.at < end)
                .map(|c| {
                    let mid = NOTEHEAD / 2.0 + c.offset.map_or(0.0, |o| o.x as f32);
                    let w = chord_width(c, options, section, staff.inst);
                    Extent {
                        at: c.at,
                        left: mid - w / 2.0,
                        right: mid + w / 2.0,
                        gap: 1.0,
                    }
                })
                .collect();
            row.sort_by_key(|x| x.at);
            rows.push(row);
        }
    }

    // H4: clear of the opening bar line, by moving every column right.
    let shift = rows
        .iter()
        .flatten()
        .map(|x| BARLINE_CLEARANCE + crate::engrave::THIN / 2.0 - (bar_x(&cols, x.at) + x.left))
        .fold(0.0f32, f32::max);
    if shift > 0.0 {
        for col in cols.iter_mut() {
            col.1 += shift;
        }
    }
    // H3, H5, H6: neighbours in a row, and hairpins long enough.
    let mut needs: Vec<(Fraction, Fraction, f32)> = pins;
    for row in &rows {
        for w in row.windows(2) {
            needs.push((w[0].at, w[1].at, w[0].right + w[0].gap - w[1].left));
        }
    }
    needs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    for (a, b, min) in needs {
        let (xa, xb) = (bar_x(&cols, a), bar_x(&cols, b));
        if b > a && xb - xa < min {
            let add = min - (xb - xa);
            for col in cols.iter_mut().filter(|c| c.0 >= b) {
                col.1 += add;
            }
        }
    }
    // H4: clear of the closing bar line, by widening the bar's end.
    // A double or final bar line is drawn left of the bar's end.
    let barline_w = match bar.end_barline {
        BarlineType::Double => 0.55,
        BarlineType::Final => 0.95,
        _ => 0.0,
    } + crate::engrave::THIN / 2.0;
    let end_x = cols.last().map_or(0.0, |c| c.1) - barline_w;
    let tail = rows
        .iter()
        .flatten()
        .map(|x| bar_x(&cols, x.at) + x.right + BARLINE_CLEARANCE - end_x)
        .fold(0.0f32, f32::max);
    if tail > 0.0
        && let Some(last) = cols.last_mut()
    {
        last.1 += tail;
    }
    let has_whole_bar = bar.cells.iter().flatten().any(|e| e.whole_bar);
    if has_whole_bar && cols.len() == 2 {
        cols[1].1 = cols[1].1.max(7.0);
    }
    bar.content = cols.last().map_or(4.0, |c| c.1);
    bar.cols = cols;
}

fn bar_x(cols: &[(Fraction, f32)], at: Fraction) -> f32 {
    cols.iter()
        .find(|c| c.0 >= at)
        .or(cols.last())
        .map_or(0.0, |c| c.1)
}

/// Room kept between bar lines and lyrics, dynamics, expression text and
/// Chord Symbols, in staff spaces (rule H4).
pub(crate) const BARLINE_CLEARANCE: f32 = 0.5;

/// Width of a black notehead.
const NOTEHEAD: f32 = crate::metrics::NOTEHEAD_BLACK.advance;

/// Width of an event's notehead, as engraving draws it.
fn head_width(ev: &Ev<'_>) -> f32 {
    if ev.written >= Fraction::new(2, 1) {
        crate::metrics::NOTEHEAD_BREVE.advance
    } else if ev.written >= Fraction::new(1, 1) {
        crate::metrics::NOTEHEAD_WHOLE.advance
    } else {
        NOTEHEAD
    }
}

/// Lyric font size in staff spaces.
pub(crate) const LYRIC_SIZE: f32 = 1.5;
/// Chord Symbol font size in staff spaces.
pub(crate) const CHORD_SIZE: f32 = 1.6;

/// The Chord Symbol text as shown on a staff.
pub(crate) fn chord_label(
    chord: &notare_model::ChordSymbol,
    options: &Options,
    section: &Section,
    inst: &Instrument,
) -> String {
    use notare_engine::transpose::transpose_note_name;
    let interval = chord_interval(section, inst, options);
    let mut label = transpose_note_name(&chord.root, interval);
    label.push_str(crate::smufl::chord_quality(&chord.quality));
    label.push_str(&chord.extensions.concat());
    if let Some(bass) = &chord.bass {
        label.push('/');
        label.push_str(&transpose_note_name(bass, interval));
    }
    label
}

fn chord_width(
    chord: &notare_model::ChordSymbol,
    options: &Options,
    section: &Section,
    inst: &Instrument,
) -> f32 {
    text_width(
        &chord_label(chord, options, section, inst),
        CHORD_SIZE,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    #[test]
    fn note_values_and_dots() {
        assert_eq!(note_value(f(1, 4)), (f(1, 4), 0));
        assert_eq!(note_value(f(3, 8)), (f(1, 4), 1));
        assert_eq!(note_value(f(7, 16)), (f(1, 4), 2));
        assert_eq!(note_value(f(1, 1)), (f(1, 1), 0));
        assert_eq!(note_value(f(1, 6)), (f(1, 4), 0));
        assert_eq!(note_value(f(1, 12)), (f(1, 8), 0));
    }

    #[test]
    fn rests_start_on_their_own_beat() {
        let t = TimeSignature {
            beats: 4,
            beat_type: 4,
        };
        assert_eq!(rest_values(f(0, 1), f(1, 1), t), vec![(f(0, 1), f(1, 1))]);
        assert_eq!(
            rest_values(f(1, 4), f(3, 4), t),
            vec![(f(1, 4), f(1, 4)), (f(1, 2), f(1, 2))]
        );
        assert_eq!(
            rest_values(f(1, 8), f(3, 8), t),
            vec![(f(1, 8), f(1, 8)), (f(1, 4), f(1, 4))]
        );
    }

    #[test]
    fn key_signature_alterations() {
        assert_eq!(key_alter(-1, Step::B), -1);
        assert_eq!(key_alter(-1, Step::E), 0);
        assert_eq!(key_alter(2, Step::C), 1);
        assert_eq!(key_alter(2, Step::G), 0);
    }
}
