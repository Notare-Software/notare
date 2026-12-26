//! Turns a score into bars of positioned events: what to draw on every staff,
//! with written pitches, accidentals and horizontal spacing, before the music
//! is broken into lines.

use std::collections::{BTreeMap, HashMap};

use notare_engine::PerformedEntry;
use notare_engine::bars::{PerformedBar, gap_rests, performed_bars};
use notare_engine::diagrams::Shape;
use notare_engine::transpose::{
    UNISON, add_intervals, interval_from_semitones, respell_for_key, transpose_pitch,
    transposed_key, written_interval,
};
use notare_model::{
    AccidentalDisplay, Articulation, BarlineType, Clef, Event, Fraction, Instrument,
    InstrumentInUse, Key, LineKind, Notehead, Pitch, Score, Section, Staff, StaffType,
    StemDirection, TimeSignature, Transposition, TremoloKind, key_alter,
};

use crate::Options;
use crate::bar_rests::{self, BarRest};
use crate::cues::{self, CueBar, InCue};
use crate::engrave::grace_width;
use crate::instruments::{self, InstrumentName};
use crate::seats::{self, Seat};
use crate::tab::{self, Fret};
use crate::text::text_width;

fn is_frets_only(staff: &Staff) -> bool {
    staff.staff_type == StaffType::Tab && staff.follows.is_some()
}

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

impl<'a> StaffRef<'a> {
    /// The staff of the instrument whose music this one shows, if it has none
    /// of its own.
    pub fn followed(&self) -> Option<&'a Staff> {
        let id = self.staff.follows.as_ref()?;
        self.inst.staves.iter().find(|s| s.id == *id)
    }

    /// The id of the staff that holds the music shown here.
    pub fn music(&self) -> &'a str {
        self.staff.follows.as_ref().unwrap_or(&self.staff.id)
    }

    /// It shows frets on strings.
    pub fn is_tab(&self) -> bool {
        self.staff.staff_type == StaffType::Tab
    }

    /// It only adds the frets to the notation staff it follows, which has the
    /// rhythm and every mark.
    pub fn frets_only(&self) -> bool {
        is_frets_only(self.staff)
    }

    /// It has the Chord Symbols of its instrument, with their Chord Diagrams:
    /// they go once above the instrument, over its first staff that shows
    /// more than frets, and not between the staves of a piano.
    pub fn shows_chords(&self) -> bool {
        let first = self.inst.staves.iter().find(|s| !is_frets_only(s));
        self.inst.show_chord_symbols && first.is_some_and(|s| s.id == self.staff.id)
    }

    /// Its notes have pitches on its lines, so it has key signatures and
    /// accidentals.
    pub fn is_pitched(&self) -> bool {
        !self.is_tab() && self.staff.staff_type != StaffType::Percussion
    }

    /// The clef in force at a position in a section.
    pub fn clef_at(&self, section: &Section, at: Fraction) -> Clef {
        // A clef change from when the staff showed notation has no use on tab.
        if self.is_tab() {
            return self.staff.clef;
        }
        section.clef_at(&self.staff.id, self.staff.clef, at)
    }

    /// The key signature shown at a position in a section, in fifths.
    fn key_at(&self, section: &Section, at: Fraction, options: &Options) -> i8 {
        if !self.is_pitched() {
            return 0;
        }
        let interval = display_interval(section, self.inst, options, at);
        shown_key(section.whole_key_at(at), interval)
    }

    /// The key signatures inside a bar, after its start: where the key
    /// changes, and where the player takes an instrument that reads another.
    pub fn keys_inside(&self, bar: &BarPlan<'_>, options: &Options) -> Vec<(Fraction, i8)> {
        if !self.is_pitched() {
            return Vec::new();
        }
        let section = bar.section;
        let inside = |at: Fraction| at > bar.start() && at < bar.end();
        let key = |at| self.key_at(section, at, options);
        let mut keys: Vec<(Fraction, i8)> = section
            .key_changes
            .iter()
            .filter(|c| inside(c.at))
            .map(|c| (c.at, key(c.at)))
            .collect();
        for change in &section.instrument_changes {
            let at = change.at;
            if change.instrument == self.inst.id
                && inside(at)
                && key(at) != key(just_before(at))
                && keys.iter().all(|k| k.0 != at)
            {
                keys.push((at, key(at)));
            }
        }
        keys
    }

    /// The clef changes drawn inside a bar. One at its start that comes with
    /// a new key signature is drawn before that one instead.
    pub fn clefs_inside(&self, bar: &BarPlan<'_>, staff_index: usize) -> Vec<(Fraction, Clef)> {
        if self.is_tab() {
            return Vec::new();
        }
        let content = bar.section.staves.get(&self.staff.id);
        let changes = content.map_or(&[][..], |c| c.clef_changes.as_slice());
        let from = bar.start();
        changes
            .iter()
            .filter(|c| c.at >= from && c.at < bar.end() && !c.at.is_zero())
            .filter(|c| !matches!(c.clef, Clef::Other(_)))
            .filter(|c| c.at > from || bar.new_clefs[staff_index].is_none())
            .map(|c| (c.at, c.clef))
            .collect()
    }
}

/// Just before a position: what is in force there is what a change at the
/// position replaces.
fn just_before(at: Fraction) -> Fraction {
    at - Fraction::new(1, 1024)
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
    /// Its place in the stored event's notes.
    pub index: usize,
    /// The shape of the notehead.
    pub head: Notehead,
    /// In brackets.
    pub ghost: bool,
    /// The way the drum map points the stem of a drum.
    pub stem: Option<StemDirection>,
    /// What a tab staff shows for it.
    pub fret: Option<Fret>,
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
    /// The strokes of a tremolo between this event and the next one.
    pub tremolo_to_next: Option<u8>,
    /// The cue it is in, for a small note.
    pub cue: Option<InCue>,
    /// For a rest beside cue notes: whether it stands under them.
    pub under_cue: Option<bool>,
    /// Where its noteheads, accidentals and dots sit.
    pub seat: Seat,
}

impl Ev<'_> {
    /// A rest that only fills a gap.
    pub fn rest(at: Fraction, dur: Fraction, whole_bar: bool) -> Self {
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
            tremolo_to_next: None,
            cue: None,
            under_cue: None,
            seat: Seat::default(),
        }
    }

    pub fn is_rest(&self) -> bool {
        self.notes.is_empty() && !self.slash
    }

    /// The strokes across its own stem, and whether they are a buzz roll.
    pub fn own_tremolo(&self) -> Option<(u8, bool)> {
        let tremolo = self.src?.tremolo.as_ref()?;
        match tremolo.kind {
            TremoloKind::Single => Some((strokes(tremolo), false)),
            TremoloKind::Buzz => Some((1, true)),
            _ => None,
        }
    }

    /// The marks drawn beside the notehead: before it, and after it.
    pub fn side_marks(&self) -> (Vec<Articulation>, Vec<Articulation>) {
        let marks = |wanted: [Articulation; 2]| {
            let all = self.src.map_or(&[][..], |s| s.articulations.as_slice());
            all.iter()
                .copied()
                .filter(|a| wanted.contains(a))
                .collect::<Vec<_>>()
        };
        (
            marks([Articulation::Scoop, Articulation::Plop]),
            marks([Articulation::Fall, Articulation::Doit]),
        )
    }

    /// The width of the widest fret of a chord on a tab staff.
    pub fn fret_width(&self) -> Option<f32> {
        let harmonic = tab::is_harmonic(self);
        self.notes
            .iter()
            .filter_map(|n| tab::label(n, harmonic))
            .map(|label| tab::label_width(&label, tab::FRET_SIZE))
            .reduce(f32::max)
    }

    /// Room for a dot, the brackets of the noteheads and the marks after it.
    fn width(&self) -> f32 {
        let (_, dots) = note_value(self.written);
        let brackets = self.notes.iter().any(|n| n.ghost);
        // A fret is centered where the notehead would be.
        let head = self
            .fret_width()
            .map_or_else(|| head_width(self), |w| (w + NOTEHEAD) / 2.0);
        head + if dots > 0 {
            0.4 + 0.5 * dots as f32
        } else {
            0.0
        } + if brackets { GHOST_ROOM } else { 0.0 }
            + SIDE_MARK_ROOM * self.side_marks().1.len() as f32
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
    /// Its place in a multi-bar rest.
    pub rest: Option<BarRest>,
    /// Events per shown staff.
    pub cells: Vec<Vec<Ev<'a>>>,
    /// The cue notes per shown staff.
    pub cues: Vec<CueBar<'a>>,
    /// Column positions: (section time, x from the content start). The last
    /// column is the bar end.
    pub cols: Vec<(Fraction, f32)>,
    /// The new clef of each staff whose section starts with another clef than
    /// the music before it.
    pub new_clefs: Vec<Option<Clef>>,
    /// Width of those clefs at the start of the bar.
    pub clef_lead: f32,
    /// Width of the header drawn at the start of the bar (clef, key, time).
    pub lead: f32,
    /// Natural width of the content.
    pub content: f32,
    /// Displayed key per staff at the bar start (for the header).
    pub staff_keys: Vec<i8>,
    /// The staves whose key signature is drawn at the start of the bar.
    pub new_keys: Vec<bool>,
    /// The instrument in use on each staff at the bar start.
    pub in_use: Vec<InstrumentInUse<'a>>,
    /// The names written where a player changes instrument.
    pub names: Vec<InstrumentName>,
}

/// Room for one bracket of a notehead.
pub(crate) const GHOST_ROOM: f32 = 0.45;
/// Room for a scoop, plop, fall or doit.
pub(crate) const SIDE_MARK_ROOM: f32 = 1.4;
/// Room for an arpeggio sign.
pub(crate) const ARPEGGIO_ROOM: f32 = 1.1;

/// The strokes of a tremolo: three unless it says so.
fn strokes(tremolo: &notare_model::Tremolo) -> u8 {
    tremolo.strokes.unwrap_or(3).clamp(1, 5)
}

/// The width of a clef drawn where it changes, with the space after it.
fn clef_change_width(clef: Clef) -> f32 {
    crate::engrave::clef_glyph(clef).0.advance * crate::engrave::CLEF_CHANGE + 0.6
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

    /// The next bar belongs to this one: they share a line, with no barline
    /// between them.
    pub fn joined_to_next(&self) -> bool {
        self.join_next || self.rest.is_some_and(BarRest::goes_on)
    }

    /// True when every shown event on the staff is a rest.
    pub fn staff_empty(&self, staff: usize) -> bool {
        self.cues[staff].events.is_empty() && self.cells[staff].iter().all(|e| e.is_rest())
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
/// transposition of the instrument in use (with Instrument Pitch on) plus the
/// viewer's transpose, spelled for the section's key.
pub(crate) fn display_interval(
    section: &Section,
    inst: &Instrument,
    options: &Options,
    at: Fraction,
) -> Transposition {
    let mut interval = interval_from_semitones(options.transpose);
    if options.instrument_pitch
        && let Some(t) = section.instrument_at(inst, at).transposition
    {
        interval = add_intervals(interval, written_interval(t));
    }
    if interval == UNISON {
        return interval;
    }
    respell_for_key(section.key.fifths, interval)
}

/// A key as shown on a staff, in fifths. An open key stays open.
pub(crate) fn shown_key(key: &Key, interval: Transposition) -> i8 {
    if key.open {
        0
    } else {
        transposed_key(key.fifths, interval)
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

/// The alteration in force for each (transposition, step, octave): the player
/// of another instrument has not seen the accidentals before it.
pub(crate) type Accidentals = HashMap<(i32, i32, i8), i8>;

pub(crate) struct Builder<'o> {
    pub options: &'o Options,
    /// Cues show their notes: only in a player's own part.
    pub cue_notes: bool,
    /// Per (staff, voice): written pitches tied from the previous event. The
    /// voices of cues come after those of the staff.
    tied: HashMap<(usize, usize), Vec<Pitch>>,
}

/// What turns stored notes into places on a staff, for its reader.
#[derive(Clone, Copy)]
pub(crate) struct Reading<'a> {
    pub clef: Clef,
    /// From concert pitch to what the reader sees.
    pub interval: Transposition,
    /// The key signature they read, in fifths.
    pub key: i8,
    /// The staff with the drum map, which says where drums stand from
    /// `bottom_pos` up.
    pub drums: &'a Staff,
    pub bottom_pos: i32,
    /// The staff, when it shows frets.
    pub tab: Option<StaffRef<'a>>,
}

impl<'a> Reading<'a> {
    /// How a staff is read at a position.
    pub fn of(section: &Section, staff: &StaffRef<'a>, options: &Options, at: Fraction) -> Self {
        Reading {
            clef: section.clef_at(&staff.staff.id, staff.staff.clef, at),
            interval: display_interval(section, staff.inst, options, at),
            key: staff.key_at(section, at, options),
            drums: staff.staff,
            bottom_pos: staff.shape().bottom_pos(),
            tab: staff.is_tab().then_some(*staff),
        }
    }
}

/// Plans every bar of the performance.
pub(crate) fn plan<'a>(
    score: &'a Score,
    order: &[PerformedEntry<'a>],
    staves: &[StaffRef<'a>],
    options: &Options,
) -> Vec<BarPlan<'a>> {
    let perf = performed_bars(order);
    let own_part = bar_rests::own_part(score, options);
    let mut builder = Builder {
        options,
        cue_notes: own_part && !options.cue_labels,
        tied: HashMap::new(),
    };
    let mut bars: Vec<BarPlan<'a>> = Vec::with_capacity(perf.len());
    let mut prev_sig: Option<(i8, TimeSignature)> = None;
    for (i, pb) in perf.iter().enumerate() {
        let performed = &order[pb.entry];
        let section = performed.section;
        let section_start = i == 0 || perf[i - 1].entry != pb.entry;
        let key = section.key_at(pb.bar.start);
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
                ns.key_at(n.bar.start) != section.key_at(end) || n.bar.time != time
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

        let mut cells = Vec::with_capacity(staves.len());
        let mut cues = Vec::with_capacity(staves.len());
        for (s, staff) in staves.iter().enumerate() {
            let (mut cell, small) = builder.cell(s, staff, performed, pb);
            cues.push(builder.cue_bar(score, s, staff, section, pb, &mut cell, small));
            cells.push(cell);
        }
        let staff_keys = staves
            .iter()
            .map(|st| st.key_at(section, pb.bar.start, options))
            .collect::<Vec<_>>();
        // What each staff showed just before the barline.
        let new_keys = staves
            .iter()
            .zip(&staff_keys)
            .map(|(st, key)| {
                let last = i.checked_sub(1).map(|i| &perf[i]);
                let before = last.map(|p| {
                    let section = order[p.entry].section;
                    st.key_at(section, just_before(p.bar.end()), options)
                });
                show_key || before.is_some_and(|b| b != *key)
            })
            .collect::<Vec<_>>();

        let before = (section_start && i > 0).then(|| &perf[i - 1]);
        let new_clefs = staves
            .iter()
            .zip(&new_keys)
            .map(|(st, new_key)| {
                let clef = st.clef_at(section, pb.bar.start);
                let content = section.staves.get(&st.staff.id);
                let changes = |c: &notare_model::StaffContent| {
                    c.clef_changes.iter().any(|c| c.at == pb.bar.start)
                };
                if i > 0 && !section_start && *new_key && content.is_some_and(changes) {
                    return (!st.is_tab()).then_some(clef);
                }
                let before = before?;
                // Just before the barline: a change at the very end is never drawn.
                let last = just_before(before.bar.end());
                (st.clef_at(order[before.entry].section, last) != clef).then_some(clef)
            })
            .collect::<Vec<_>>();
        let clef_lead = new_clefs
            .iter()
            .flatten()
            .map(|c| clef_change_width(*c))
            .fold(0.0, f32::max);

        bars.push(BarPlan {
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
            rest: None,
            cells,
            cues,
            cols: Vec::new(),
            new_clefs,
            clef_lead,
            lead: 0.0,
            content: 0.0,
            staff_keys,
            new_keys,
            in_use: staves
                .iter()
                .map(|st| section.instrument_at(st.inst, pb.bar.start))
                .collect(),
            names: Vec::new(),
        });
    }
    cues::finish(score, &mut bars, staves);
    for bar in &mut bars {
        space_bar(score, bar, &order[bar.entry_index], staves, options);
    }
    instruments::name(&mut bars, staves, own_part);
    if own_part && options.multi_bar_rests {
        bar_rests::join(&mut bars, staves);
    }
    bars
}

impl Builder<'_> {
    /// The events of a staff in one bar, and apart from them those that are
    /// stored as cues.
    fn cell<'a>(
        &mut self,
        s: usize,
        staff: &StaffRef<'a>,
        performed: &PerformedEntry<'a>,
        pb: &PerformedBar,
    ) -> (Vec<Ev<'a>>, Vec<Ev<'a>>) {
        let section = performed.section;
        let (start, end) = (pb.bar.start, pb.bar.end());
        let content = section.staves.get(staff.music());
        let mut out: Vec<Ev<'a>> = Vec::new();
        let mut small: Vec<Ev<'a>> = Vec::new();

        // Ottava spans on this staff, as (from, to-end, shift).
        let mut ottavas = Vec::new();
        if let Some(content) = content {
            let find = |id: &str| content.voices.iter().flatten().find(|e| e.id == id);
            for line in &section.lines {
                if let Some(octaves) = line.kind().and_then(LineKind::octaves)
                    && let (Some(a), Some(b)) = (find(&line.from), find(&line.to))
                {
                    // Written the other way from how it sounds.
                    ottavas.push((a.at, b.at + b.dur, -octaves));
                }
            }
        }
        let mut scale = content.map(tuplet_scales).unwrap_or_default();
        let tremolos = content.map(tremolo_pairs).unwrap_or_default();
        // Each note of a tremolo between two is written as if it lasted all
        // of it.
        for &(a, b, _) in &tremolos {
            for id in [a, b] {
                let s = scale.entry(id).or_insert(Fraction::new(1, 1));
                *s = *s * 2;
            }
        }
        let tuplet_scale = scale;

        // Accidentals in force this bar.
        let mut state: Accidentals = HashMap::new();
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
                let mut read = |event: &'a Event| {
                    let reading = Reading::of(section, staff, self.options, event.at);
                    self.event((s, v), event, reading, &ottavas, &tuplet_scale, &mut state)
                };
                let mut ev = read(event);
                ev.graces = graces.drain(..).map(&mut read).collect();
                ev.tremolo_to_next = tremolos
                    .iter()
                    .find(|t| t.0 == event.id)
                    .map(|t| t.2)
                    .filter(|_| event.at + event.dur < end);
                if event.cue && !staff.is_tab() {
                    small.push(ev);
                } else {
                    out.push(ev);
                }
            }
        }

        // Fill gaps in the first voice with rests, so every bar is complete.
        let bar_len = pb.bar.length;
        let taken: Vec<_> = out
            .iter()
            .filter(|e| e.voice == 0)
            .map(|e| (e.at, e.at + e.dur))
            .collect();
        let filled: Vec<Ev<'a>> = gap_rests(&pb.bar, taken)
            .into_iter()
            .map(|r| Ev::rest(r.at, r.dur, r.whole_bar))
            .collect();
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
        (out, small)
    }

    /// An event as it is read, in `place`: its staff and voice.
    pub(crate) fn event<'a>(
        &mut self,
        place: (usize, usize),
        event: &'a Event,
        reading: Reading<'a>,
        ottavas: &[(Fraction, Fraction, i32)],
        tuplet_scale: &HashMap<&str, Fraction>,
        state: &mut Accidentals,
    ) -> Ev<'a> {
        let grace = event.grace.is_some();
        let Reading {
            clef,
            interval,
            key,
            drums,
            bottom_pos,
            tab,
        } = reading;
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
        let tied_in = self.tied.remove(&place).unwrap_or_default();
        let mut slash = event.slash;
        let mut notes = Vec::new();
        let mut tied_out = Vec::new();
        if let Some(staff_ref) = tab {
            // A slash stands for the chord, so its pitch gets no fret.
            slash |= event.notes.iter().any(|n| n.head == Some(Notehead::Slash));
            if !slash {
                notes = tab::notes(&staff_ref, event, self.options.transpose, &tied_in);
            }
            let tied = notes.iter().filter(|n| n.tie);
            tied_out.extend(tied.map(|n| n.pitch));
        } else if !event.slash {
            for (index, note) in event.notes.iter().enumerate() {
                let Some(pitch) = note.pitch() else {
                    // A drum stands where its staff's drum map puts it, with
                    // the notehead it has there.
                    let drum = note.drum.as_ref().and_then(|d| drums.drums.get(d));
                    let pos = drum.map_or(4, |d| bottom_pos + i32::from(d.position));
                    let head = note.head.or(drum.and_then(|d| d.head));
                    let line = clef.bottom_line().diatonic_index();
                    notes.push(DNote {
                        pos,
                        pitch: Pitch::from_diatonic_index(line + pos),
                        accidental: None,
                        tie: note.tie,
                        index,
                        head: head.unwrap_or(Notehead::Normal),
                        ghost: note.ghost,
                        stem: drum.and_then(|d| d.stem),
                        fret: None,
                    });
                    continue;
                };
                let pitch = transpose_pitch(pitch, interval);
                let shown = Pitch {
                    octave: (i32::from(pitch.octave) + octave_shift) as i8,
                    ..pitch
                };
                let pos = shown.diatonic_index() - clef.bottom_line().diatonic_index();
                let slot = (interval.chromatic, pitch.step.index(), pitch.octave);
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
                    _ if continuing => None,
                    AccidentalDisplay::Auto | AccidentalDisplay::Other(_) => {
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
                    index,
                    head: note.head.unwrap_or(Notehead::Normal),
                    ghost: note.ghost,
                    stem: None,
                    fret: None,
                });
            }
        }
        notes.sort_by_key(|n| n.pos);
        if !grace && !tied_out.is_empty() {
            self.tied.insert(place, tied_out);
        }
        Ev {
            at: event.at,
            dur: event.dur,
            written,
            voice: place.1,
            src: Some(event),
            whole_bar: false,
            slash,
            notes,
            graces: Vec::new(),
            tremolo_to_next: None,
            cue: None,
            under_cue: None,
            seat: Seat::default(),
        }
    }
}

/// Written value multipliers from tuplets, per event id (nested tuplets multiply).
pub(crate) fn tuplet_scales(content: &notare_model::StaffContent) -> HashMap<&str, Fraction> {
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

/// The tremolos between two events: their ids and the number of strokes.
pub(crate) fn tremolo_pairs(content: &notare_model::StaffContent) -> Vec<(&str, &str, u8)> {
    let mut out: Vec<(&str, &str, u8)> = Vec::new();
    for voice in &content.voices {
        let events: Vec<&Event> = voice.iter().filter(|e| e.grace.is_none()).collect();
        for pair in events.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if let Some(tremolo) = &a.tremolo
                && tremolo.kind == TremoloKind::WithNext
                && !a.is_rest()
                && !b.is_rest()
                && a.at + a.dur == b.at
                && a.dur == b.dur
                && out.last().is_none_or(|last| last.1 != a.id)
            {
                out.push((&a.id, &b.id, strokes(tremolo)));
            }
        }
    }
    out
}

/// Width of a key signature of `fifths` accidentals.
pub(crate) fn key_width(fifths: i8) -> f32 {
    f32::from(fifths.unsigned_abs()) * 1.0
}

/// Width of a time signature.
pub(crate) fn time_width(time: TimeSignature) -> f32 {
    if let Some(symbol) = crate::engrave::time_symbol(time) {
        return symbol.advance;
    }
    let width = crate::engrave::time_number_width;
    let beats = crate::engrave::time_beats(time);
    width(&beats).max(width(&crate::engrave::time_digits(time.beat_type)))
}

/// Sets the bar's columns, lead and content width.
#[expect(clippy::too_many_lines, reason = "from before the limit")]
fn space_bar(
    score: &Score,
    bar: &mut BarPlan<'_>,
    performed: &PerformedEntry<'_>,
    staves: &[StaffRef<'_>],
    options: &Options,
) {
    let start = bar.start();
    let end = bar.end();

    let time = bar.time;
    for (s, staff) in staves.iter().enumerate() {
        let bottom = staff.shape().bottom_pos();
        if !staff.is_tab() {
            seats::assign(&mut bar.cells[s], time, start, bottom);
        }
        seats::assign(&mut bar.cues[s].events, time, start, bottom);
    }

    // A double or final bar line is drawn left of the bar's end.
    let barline_w = match bar.end_barline {
        BarlineType::Double => 0.55,
        BarlineType::Final => 0.95,
        _ => 0.0,
    } + crate::engrave::THIN / 2.0;

    // Header at the start of the bar.
    let mut lead = bar.clef_lead;
    let new_keys = bar.staff_keys.iter().zip(&bar.new_keys);
    let w = new_keys
        .filter(|k| *k.1)
        .map(|k| key_width(*k.0))
        .fold(0.0, f32::max);
    if w > 0.0 {
        lead += w + 0.8;
    }
    if bar.show_time {
        lead += time_width(bar.time) + 0.8;
    }
    bar.lead = lead;

    // Onsets across all staves.
    let mut onsets: Vec<Fraction> = vec![start, end];
    let mut extra: BTreeMap<Fraction, f32> = BTreeMap::new();
    // Marks between the accidentals and the notes before them.
    let mut before: BTreeMap<Fraction, f32> = BTreeMap::new();
    // Events that need room after them: (from, to, minimum distance).
    let mut after: Vec<(Fraction, Fraction, f32)> = Vec::new();
    let own = bar
        .cells
        .iter()
        .zip(staves)
        .map(|(c, staff)| (c, staff, 1.0));
    let small = bar.cues.iter().zip(staves);
    let small = small.map(|(c, staff)| (&c.events, staff, cues::SIZE));
    for (cell, staff, size) in own.chain(small) {
        for ev in cell {
            if let Some(w) = ev.fret_width() {
                // The number is centered on the note, and clear of the next.
                let e = extra.entry(ev.at).or_default();
                *e = e.max((w - NOTEHEAD) / 2.0 - 0.3);
                after.push((ev.at, ev.at + ev.dur, w + 0.3));
            }
            if staff.frets_only() {
                // The staff it follows makes the room for everything else.
                continue;
            }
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
            pad += ev.graces.iter().map(grace_width).sum::<f32>();
            if ev.notes.iter().any(|n| n.ghost) {
                pad += GHOST_ROOM;
            }
            pad *= size;
            let (marks_before, marks_after) = ev.side_marks();
            let mut room = SIDE_MARK_ROOM * marks_before.len() as f32;
            if ev.src.is_some_and(|s| s.arpeggio.is_some()) {
                room += ARPEGGIO_ROOM;
            }
            if room > 0.0 {
                let e = before.entry(ev.at).or_default();
                *e = e.max(room * size);
            }
            if !marks_after.is_empty() {
                after.push((ev.at, ev.at + ev.dur, ev.width() * size + 0.4));
            }
            if ev.tremolo_to_next.is_some() {
                after.push((ev.at, ev.at + ev.dur, ev.width() * size + 2.0));
            }
            let e = extra.entry(ev.at).or_default();
            *e = e.max(pad);
        }
    }
    for (events, size) in bar
        .cells
        .iter()
        .map(|c| (c, 1.0))
        .chain(bar.cues.iter().map(|c| (&c.events, cues::SIZE)))
    {
        side_by_side(
            events,
            size,
            (start, end, barline_w),
            &mut extra,
            &mut after,
        );
    }
    for (at, room) in before {
        *extra.entry(at).or_default() += room;
    }
    let section = bar.section;
    for chord in &section.chord_symbols {
        if chord.at >= start && chord.at < end {
            onsets.push(chord.at);
        }
    }
    for (s, staff) in staves.iter().enumerate() {
        let keys = staff.keys_inside(bar, options);
        for (at, _) in staff.clefs_inside(bar, s) {
            onsets.push(at);
            // A clef stands before the key signature that comes with it.
            let key = keys.iter().find(|k| k.0 == at);
            let e = extra.entry(at).or_default();
            *e = e.max(3.0 + key.map_or(0.0, |k| key_width(k.1) + 1.0));
        }
        for (at, key) in keys {
            onsets.push(at);
            let e = extra.entry(at).or_default();
            *e = e.max(key_width(key) + 1.0);
        }
    }
    for clef in bar.cues.iter_mut().flat_map(|c| &mut c.clefs) {
        onsets.push(clef.at);
        let e = extra.entry(clef.at).or_default();
        clef.room = *e + if clef.at == end { barline_w } else { 0.0 };
        *e = clef.space();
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
    let mut pins = after;
    for (s, staff) in staves.iter().enumerate().filter(|s| !s.1.frets_only()) {
        let find = |id: &str| {
            let own = bar.cells[s].iter();
            own.chain(&bar.cues[s].events)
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
                let size = if e.cue.is_some() { cues::SIZE } else { 1.0 };
                let w = text_width(&l.text, LYRIC_SIZE * size, false);
                let c = (e.seat.dx + head_width(e) / 2.0) * size;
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

        // The marks below are for the staff's own notes. Those of a cue stay
        // where it comes from.
        let find = |id: &str| find(id).filter(|e| e.cue.is_none_or(InCue::is_stored));

        // H5: dynamics centered on the notehead, other expression text
        // starting at the note.
        let mut row: Vec<Extent> = Vec::new();
        for t in &section.texts {
            if t.system || t.text_type != notare_model::TextType::Expression {
                continue;
            }
            let (at, head, aside) = if let Some(ev) = &t.event {
                match find(ev) {
                    Some(e) => (e.at, head_width(e), e.seat.dx),
                    None => continue,
                }
            } else if t.staff.as_deref() == Some(staff.staff.id.as_str()) {
                match t.at {
                    Some(at) if at >= start && at < end => (at, NOTEHEAD, 0.0),
                    _ => continue,
                }
            } else {
                continue;
            };
            let w = crate::rows::expression_width(&t.text);
            let dx = aside + t.offset.as_ref().map_or(0.0, |o| o.x as f32);
            let left = if crate::rows::is_dynamic(&t.text) {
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
            if !l.is_hairpin() {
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
        if staff.shows_chords() {
            let mut row: Vec<Extent> = section
                .chord_symbols
                .iter()
                .filter(|c| c.at >= start && c.at < end)
                .map(|c| {
                    let mid = NOTEHEAD / 2.0 + c.offset.as_ref().map_or(0.0, |o| o.x as f32);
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
            // Chord Diagrams are often wider than their symbols.
            let here = |c: &&notare_model::ChordSymbol| c.at >= start && c.at < end;
            let mut row: Vec<Extent> = section
                .chord_symbols
                .iter()
                .filter(here)
                .filter_map(|c| {
                    let shape = chord_shape(score, c, options, section, staff.inst)?;
                    let mid = NOTEHEAD / 2.0 + c.offset.as_ref().map_or(0.0, |o| o.x as f32);
                    let (left, right) = crate::diagram::reach(&shape);
                    Some(Extent {
                        at: c.at,
                        left: mid - left,
                        right: mid + right,
                        gap: 0.8,
                    })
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

/// Room for the notes of a staff that stand side by side (rule H8): `after`
/// gets how far the notes before and after them have to be, and `extra` what
/// they need after the opening bar line. `bar` is where the bar starts and
/// ends, and how far its closing bar line reaches into it.
fn side_by_side(
    events: &[Ev<'_>],
    size: f32,
    bar: (Fraction, Fraction, f32),
    extra: &mut BTreeMap<Fraction, f32>,
    after: &mut Vec<(Fraction, Fraction, f32)>,
) {
    let (start, end, barline_w) = bar;
    // At each moment: how far its notes reach to both sides, and whether any
    // stand side by side.
    let mut reach: BTreeMap<Fraction, (f32, f32, bool)> = BTreeMap::new();
    for ev in events.iter().filter(|ev| !ev.whole_bar) {
        let at = reach.entry(ev.at).or_default();
        if ev.is_rest() {
            at.1 = at.1.max(NOTEHEAD);
            continue;
        }
        let graces: f32 = ev.graces.iter().map(grace_width).sum();
        let (left, right) = (ev.seat.left - graces, ev.seat.right);
        at.0 = at.0.min((ev.seat.dx + left) * size);
        at.1 = at.1.max((ev.seat.dx + right) * size);
        at.2 |= ev.seat.displaced;
    }
    if let Some((left, _, true)) = reach.get(&start) {
        let e = extra.entry(start).or_default();
        *e = e.max(SIDE_CLEARANCE - left - 1.0);
    }
    let last = (end, (-barline_w, 0.0, false));
    let mut next = reach.iter().skip(1).map(|r| (*r.0, *r.1));
    for (&at, &(_, right, here)) in &reach {
        let (to, (left, _, there)) = next.next().unwrap_or(last);
        if here || there {
            after.push((at, to, right + SIDE_CLEARANCE - left));
        }
    }
}

/// Between notes side by side and the notes next to them.
const SIDE_CLEARANCE: f32 = 0.4;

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
pub(crate) const NOTEHEAD: f32 = crate::metrics::NOTEHEAD_BLACK.advance;

/// Width of an event's notehead, as engraving draws it.
pub(crate) fn head_width(ev: &Ev<'_>) -> f32 {
    if ev.notes.iter().any(|n| n.head != Notehead::Normal) {
        let (value, _) = note_value(ev.written);
        return crate::engrave::heads_width(&ev.notes, value);
    }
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
    let interval = display_interval(section, inst, options, chord.at);
    if chord.no_chord {
        return "N.C.".into();
    }
    let mut label = transpose_note_name(&chord.root, interval);
    label.push_str(crate::smufl::chord_quality(&chord.quality));
    label.push_str(&chord.extensions.concat());
    if let Some(bass) = &chord.bass {
        label.push('/');
        label.push_str(&transpose_note_name(bass, interval));
    }
    label
}

/// The Chord Diagram shown for a Chord Symbol, when the instrument has them.
pub(crate) fn chord_shape(
    score: &Score,
    chord: &notare_model::ChordSymbol,
    options: &Options,
    section: &Section,
    inst: &Instrument,
) -> Option<Shape> {
    use notare_engine::diagrams::{shape_for, transposed};
    if !inst.show_chord_diagrams || !inst.show_chord_symbols {
        return None;
    }
    // A shape is for the chord that sounds, whatever the instrument reads.
    let interval = match interval_from_semitones(options.transpose) {
        UNISON => UNISON,
        interval => respell_for_key(section.key.fifths, interval),
    };
    shape_for(score, inst, &transposed(chord, interval))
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
}
