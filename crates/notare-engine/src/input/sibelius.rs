//! The Sibelius key map's Phase 2.6 keys: Keypad layouts, R, tuplets by
//! number, lines during entry, respelling, galleries (Q, K, T, I, L), bars,
//! flips, voice swaps, re-input pitches and passage selection.

use notare_model::{Articulation, Clef, Fraction, Grace, Pitch, Score, TimeSignature};

use super::*;
use crate::edit::Passage;
use crate::templates;

/// The Sibelius Keypad layouts this phase has. F9, F11 and F12 are in the
/// backlog until the model holds what they enter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PadLayout {
    /// F7: durations, rest, dot, tie, accidentals, common articulations.
    #[default]
    Notes,
    /// F8: grace notes, double dot, 64th, breve and bar rest.
    More,
    /// F10: the other articulations.
    Articulations,
}

impl PadLayout {
    /// Every layout, in keypad `+` order.
    pub const ALL: [PadLayout; 3] = [PadLayout::Notes, PadLayout::More, PadLayout::Articulations];

    /// The function key that picks the layout.
    pub fn key(self) -> u8 {
        match self {
            PadLayout::Notes => 7,
            PadLayout::More => 8,
            PadLayout::Articulations => 10,
        }
    }

    /// The layout's name, as the Keypad's tabs show it.
    pub fn name(self) -> &'static str {
        match self {
            PadLayout::Notes => "Common notes",
            PadLayout::More => "More notes",
            PadLayout::Articulations => "Articulations",
        }
    }

    /// The layout keypad `+` goes to next.
    pub fn next(self) -> PadLayout {
        let i = PadLayout::ALL.iter().position(|l| *l == self).unwrap_or(0);
        PadLayout::ALL[(i + 1) % PadLayout::ALL.len()]
    }
}

/// A list the editor offers for an add-object key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gallery {
    /// L: slurs, hairpins and ottavas.
    Lines,
    /// Q: clefs.
    Clefs,
    /// K: key signatures.
    Keys,
    /// T: time signatures.
    Times,
    /// I: instruments.
    Instruments,
}

impl Gallery {
    /// The gallery's title.
    pub fn title(self) -> &'static str {
        match self {
            Gallery::Lines => "Lines",
            Gallery::Clefs => "Clefs",
            Gallery::Keys => "Key signatures",
            Gallery::Times => "Time signatures",
            Gallery::Instruments => "Add instrument",
        }
    }
}

/// A passage selected with Shift and the arrows: staves of one section
/// between two positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    /// Section id.
    pub section: String,
    /// Staff ids, in score order.
    pub staves: Vec<String>,
    /// Start.
    pub from: Fraction,
    /// End.
    pub to: Fraction,
}

/// Music on the clipboard: a passage and the section it was copied from,
/// as it was then.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The section, as it was when copied.
    pub source: Box<Section>,
    /// What was copied.
    pub passage: Passage,
}

/// The lines in the L gallery: (name, line type).
const LINES: [(&str, &str); 7] = [
    ("Slur", "slur"),
    ("Crescendo hairpin", "hairpin.cresc"),
    ("Diminuendo hairpin", "hairpin.dim"),
    ("8va", "ottava.8va"),
    ("8vb", "ottava.8vb"),
    ("15ma", "ottava.15ma"),
    ("15mb", "ottava.15mb"),
];

const CLEFS: [(Clef, &str); 6] = [
    (Clef::Treble, "Treble clef"),
    (Clef::Treble8vb, "Treble clef, octave down"),
    (Clef::Bass, "Bass clef"),
    (Clef::Alto, "Alto clef"),
    (Clef::Tenor, "Tenor clef"),
    (Clef::Percussion, "Percussion clef"),
];

const MAJOR: [&str; 15] = [
    "C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯",
];
const MINOR: [&str; 15] = [
    "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯",
];

const TIMES: [(u32, u32); 10] = [
    (4, 4),
    (3, 4),
    (2, 4),
    (2, 2),
    (6, 8),
    (3, 8),
    (9, 8),
    (12, 8),
    (5, 4),
    (7, 8),
];

/// The choices a gallery offers, in order; [`NoteInput::pick`] takes the index.
pub fn gallery_items(gallery: Gallery) -> Vec<String> {
    match gallery {
        Gallery::Lines => LINES.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Clefs => CLEFS.iter().map(|(_, n)| (*n).to_owned()).collect(),
        Gallery::Keys => (0..15)
            .map(|i| format!("{} major, {} minor", MAJOR[i], MINOR[i]))
            .collect(),
        Gallery::Times => TIMES.iter().map(|(b, t)| format!("{b}/{t}")).collect(),
        Gallery::Instruments => templates::INSTRUMENTS
            .iter()
            .map(|n| (*n).to_owned())
            .collect(),
    }
}

/// The ratio Ctrl plus a number makes, as in Sibelius: 2 is a duplet in the
/// time of 3, 4 a quadruplet in the time of 3, and the rest fit the largest
/// power of two below them (5 in the time of 4, 9 in the time of 8).
pub fn tuplet_ratio(n: u8) -> [u32; 2] {
    let n = u32::from(n.max(2));
    match n {
        2 => [2, 3],
        4 => [4, 3],
        8 => [8, 6],
        _ => {
            let mut normal = 1;
            while normal * 2 < n {
                normal *= 2;
            }
            [n, normal]
        }
    }
}

/// The plain value a duration is written from, and its dots (0 to 2).
fn base_value(dur: Fraction) -> Option<(Fraction, u8)> {
    let mut v = Fraction::new(4, 1);
    while v >= Fraction::new(1, 128) {
        let half = Fraction::new(v.num(), v.den() * 2);
        let quarter = Fraction::new(v.num(), v.den() * 4);
        if dur == v {
            return Some((v, 0));
        }
        if dur == v + half {
            return Some((v, 1));
        }
        if dur == v + half + quarter {
            return Some((v, 2));
        }
        v = half;
    }
    None
}

/// The next spelling of the same sound, stepping up through the letters
/// and preferring single sharps and flats (C♯, D♭, B♯…).
pub fn respell(p: Pitch) -> Pitch {
    let midi = p.midi();
    for limit in [1, 2] {
        for k in 1..7 {
            let step = STEPS[(p.step.index() + k).rem_euclid(7) as usize];
            for octave in [p.octave - 1, p.octave, p.octave + 1] {
                let natural = (i32::from(octave) + 1) * 12 + step.semitones();
                let alter = midi - natural;
                if alter.abs() <= limit {
                    return Pitch {
                        step,
                        alter: alter as i8,
                        octave,
                    };
                }
            }
        }
    }
    p
}

/// Every staff of the score, top to bottom.
pub(super) fn all_staves(score: &Score) -> Vec<String> {
    score
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .collect()
}

impl NoteInput {
    /// The Sibelius key map.
    pub(super) fn sibelius(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
    ) -> Result<Effect, EditError> {
        use KeyCode::*;
        let m = key.mods;
        let plain = !m.command && !m.alt && !m.shift;
        if self.laptop && !m.command {
            let pad = match key.code {
                Digit(d) if !m.shift && !m.alt => Some(PadKey::Digit(d)),
                Symbol('.') => Some(PadKey::Dot),
                Symbol('-') => Some(PadKey::Minus),
                Symbol('=' | '+') => Some(PadKey::Plus),
                Symbol('/') => Some(PadKey::Slash),
                _ => None,
            };
            if let Some(pad) = pad {
                return self.sibelius_pad(doc, pad);
            }
            if let Digit(d @ 1..=9) = key.code
                && m.shift
            {
                // Laptop intervals: Shift above, Shift+Alt below.
                return self.interval(doc, d, !m.alt);
            }
        }
        match key.code {
            F(n @ (7 | 8 | 10)) if plain => {
                self.layout = PadLayout::ALL
                    .into_iter()
                    .find(|l| l.key() == n)
                    .unwrap_or_default();
                Ok(Effect::State)
            }
            Letter('r') if plain => self.repeat(doc),
            Letter('s') if !m.command && !m.alt => {
                if m.shift {
                    self.stop_lines(doc, true)
                } else {
                    self.start_line(doc, "slur")
                }
            }
            Letter('h') if !m.command && !m.alt => self.start_line(
                doc,
                if m.shift {
                    "hairpin.dim"
                } else {
                    "hairpin.cresc"
                },
            ),
            Letter('l') if !m.command && !m.alt => {
                if m.shift {
                    self.stop_lines(doc, false)
                } else {
                    Ok(Effect::Gallery(Gallery::Lines))
                }
            }
            Letter('q') if plain => Ok(Effect::Gallery(Gallery::Clefs)),
            Letter('k') if plain => Ok(Effect::Gallery(Gallery::Keys)),
            Letter('t') if plain => Ok(Effect::Gallery(Gallery::Times)),
            Letter('i') if plain => Ok(Effect::Gallery(Gallery::Instruments)),
            Letter('k') if m.shift && m.alt && !m.command => {
                self.sticky_tuplets = !self.sticky_tuplets;
                Ok(Effect::Status(
                    if self.sticky_tuplets {
                        "Sticky tuplets on: each tuplet starts the next"
                    } else {
                        "Sticky tuplets off"
                    }
                    .into(),
                ))
            }
            Letter('x') if plain => self.flip(doc),
            Letter('v') if m.shift && !m.command && !m.alt => self.swap_voices(doc),
            Letter('b') if m.command && !m.alt => {
                if m.shift {
                    self.insert_bar(doc)
                } else {
                    self.add_bar(doc)
                }
            }
            Backspace | Delete if m.command => self.delete_bars(doc),
            Enter if !m.command && !m.alt => self.edit_selected_pitches(doc, |p, _| respell(p)),
            Digit(d @ 2..=9) if m.command && !m.alt && !m.shift => {
                self.make_tuplet(doc, tuplet_ratio(d))
            }
            Symbol(';') if !m.command => self.toggle_grace(doc, Grace::Acciaccatura),
            Tab if !m.command && !m.alt => self.cycle(doc, !m.shift),
            Left | Right if m.shift && !m.alt => self.extend(doc, key.code == Right, m.command),
            Up | Down if m.shift && m.command && !m.alt => self.move_staff(doc, key.code == Up),
            Up | Down if m.alt && !m.command && !m.shift => self.chord_step(doc, key.code == Up),
            Up | Down if m.shift && !m.command && !m.alt => self.extend_staff(doc, key.code == Up),
            _ => self.sibelius_core(doc, key),
        }
    }

    /// A numeric keypad key, read through the current Keypad layout.
    pub(super) fn sibelius_pad(
        &mut self,
        doc: &mut Document,
        pad: PadKey,
    ) -> Result<Effect, EditError> {
        use PadKey::*;
        if pad == Plus {
            self.layout = self.layout.next();
            return Ok(Effect::State);
        }
        if pad == Enter {
            return self.tie(doc);
        }
        match self.layout {
            PadLayout::Notes => match pad {
                Digit(0) => self.type_rest(doc),
                Digit(d @ 1..=6) => {
                    let dur = sibelius_duration(d).expect("1 to 6");
                    self.set_duration(doc, dur)
                }
                Digit(7) => self.accidental(doc, 0),
                Digit(8) => self.accidental(doc, 1),
                Digit(9) => self.accidental(doc, -1),
                Dot => self.toggle_dot(doc),
                // The top row: / * - on Windows and Linux, = / * on a Mac.
                Equal if self.mac_keypad => self.articulation(doc, Articulation::Accent),
                Slash if self.mac_keypad => self.articulation(doc, Articulation::Staccato),
                Star if self.mac_keypad => self.articulation(doc, Articulation::Tenuto),
                Slash => self.articulation(doc, Articulation::Accent),
                Star => self.articulation(doc, Articulation::Staccato),
                Minus if !self.mac_keypad => self.articulation(doc, Articulation::Tenuto),
                _ => Ok(Effect::Unhandled),
            },
            PadLayout::More => match pad {
                Digit(0) => self.bar_rest(doc),
                Digit(1) => self.set_duration(doc, Fraction::new(1, 64)),
                Digit(6) => self.set_duration(doc, Fraction::new(2, 1)),
                Digit(7) => self.toggle_grace(doc, Grace::Acciaccatura),
                Digit(8) => self.toggle_grace(doc, Grace::Appoggiatura),
                Dot => self.double_dot(doc),
                _ => Ok(Effect::Unhandled),
            },
            PadLayout::Articulations => {
                let a = match pad {
                    Digit(7) => Articulation::Staccato,
                    Digit(8) => Articulation::Staccatissimo,
                    Digit(9) => Articulation::Tenuto,
                    Digit(4) => Articulation::Accent,
                    Digit(5) => Articulation::Marcato,
                    Digit(6) => Articulation::Fermata,
                    Digit(1) => Articulation::BreathMark,
                    Digit(2) => Articulation::Caesura,
                    _ => return Ok(Effect::Unhandled),
                };
                self.articulation(doc, a)
            }
        }
    }

    /// Where an added object goes: the caret during input, else the start
    /// of the selection.
    pub(super) fn position(&self, score: &Score) -> Option<(Loc, Fraction)> {
        if self.active
            && let Some(c) = &self.caret
        {
            return Some((c.loc.clone(), c.at));
        }
        if let Some(r) = &self.range {
            return Some((
                Loc {
                    section: r.section.clone(),
                    staff: r.staves.first()?.clone(),
                    voice: 0,
                },
                r.from,
            ));
        }
        if let Some((section, event)) = &self.selected {
            return locate(score, section, event).ok();
        }
        self.caret.as_ref().map(|c| (c.loc.clone(), c.at))
    }

    /// Applies a gallery choice (by index into [`gallery_items`]).
    pub fn pick(&mut self, doc: &mut Document, gallery: Gallery, index: usize) -> Effect {
        match self.try_pick(doc, gallery, index) {
            Ok(effect) => effect,
            Err(e) => Effect::Status(e.to_string()),
        }
    }

    fn try_pick(
        &mut self,
        doc: &mut Document,
        gallery: Gallery,
        index: usize,
    ) -> Result<Effect, EditError> {
        if gallery == Gallery::Lines {
            let Some((_, kind)) = LINES.get(index) else {
                return Ok(Effect::State);
            };
            return self.start_line(doc, kind);
        }
        if gallery == Gallery::Instruments {
            let Some(instrument) = templates::INSTRUMENTS
                .get(index)
                .and_then(|n| templates::instrument(n))
            else {
                return Ok(Effect::State);
            };
            let out = doc.apply(Command::AddInstrument { instrument })?;
            return Ok(Effect::Edited(out));
        }
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Status("Select a note or a bar first".into()));
        };
        let score = doc.score();
        let section = score
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let bar = edit::bar_at(section, at).0;
        let command = match gallery {
            Gallery::Clefs => {
                let Some((clef, _)) = CLEFS.get(index) else {
                    return Ok(Effect::State);
                };
                Command::SetClefChange {
                    section: loc.section.clone(),
                    staff: loc.staff.clone(),
                    at,
                    clef: Some(*clef),
                }
            }
            Gallery::Keys => {
                if index >= 15 {
                    return Ok(Effect::State);
                }
                // Chosen as it is shown on this staff; stored at concert.
                let shown = index as i8 - 7;
                let fifths = match self.shown(score, &loc.staff) {
                    Some(t) => transpose::transposed_key(shown, t),
                    None => shown,
                };
                Command::SetKeyChange {
                    section: loc.section.clone(),
                    at: bar,
                    fifths: Some(fifths),
                }
            }
            Gallery::Times => {
                let Some((beats, beat_type)) = TIMES.get(index) else {
                    return Ok(Effect::State);
                };
                Command::SetTimeChange {
                    section: loc.section.clone(),
                    at: bar,
                    time: Some(TimeSignature {
                        beats: *beats,
                        beat_type: *beat_type,
                    }),
                }
            }
            Gallery::Lines | Gallery::Instruments => unreachable!("handled above"),
        };
        let out = doc.apply(command)?;
        Ok(Effect::Edited(out))
    }

    // ---- Grace notes ----

    fn toggle_grace(&mut self, doc: &mut Document, kind: Grace) -> Result<Effect, EditError> {
        if !self.active {
            return self.grace_before(doc, kind);
        }
        self.grace = if self.grace == Some(kind) {
            None
        } else {
            Some(kind)
        };
        Ok(Effect::State)
    }

    /// Types a grace note at the caret, before the note there (or before the
    /// next note typed, when there is none yet).
    pub(super) fn type_grace(
        &mut self,
        doc: &mut Document,
        caret: &Caret,
        shown: Pitch,
        kind: Grace,
    ) -> Result<Effect, EditError> {
        let pitch = self.to_stored(doc.score(), &caret.loc.staff, shown);
        self.last = Some(shown);
        let target = doc
            .score()
            .sections
            .get(&caret.loc.section)
            .and_then(|s| s.staves.get(&caret.loc.staff))
            .and_then(|c| c.voices.get(caret.loc.voice))
            .and_then(|v| v.iter().find(|e| e.grace.is_none() && e.at == caret.at))
            .map(|e| e.id.clone());
        let Some(event) = target else {
            self.pending_graces.push((pitch, kind));
            return Ok(Effect::State);
        };
        let out = doc.apply(Command::AddGrace {
            section: caret.loc.section.clone(),
            event,
            pitch,
            dur: Fraction::new(1, 8),
            kind,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Writes grace notes typed before there was a note to lead into.
    pub(super) fn flush_graces(
        &mut self,
        doc: &mut Document,
        section: &str,
        event: &str,
    ) -> Result<(), EditError> {
        for (pitch, kind) in std::mem::take(&mut self.pending_graces) {
            doc.apply_amend(Command::AddGrace {
                section: section.to_owned(),
                event: event.to_owned(),
                pitch,
                dur: Fraction::new(1, 8),
                kind,
            })?;
        }
        Ok(())
    }

    // ---- Durations on the F8 layout ----

    fn double_dot(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        self.dots = if self.dots == 2 { 0 } else { 2 };
        if self.active {
            return Ok(Effect::State);
        }
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::State);
        };
        let dur = event_ref(doc.score(), &section, &event)?.dur;
        let Some((base, dots)) = base_value(dur) else {
            return Ok(Effect::Status("This note's value can't take dots".into()));
        };
        let new = if dots == 2 {
            base
        } else {
            base + Fraction::new(base.num() * 3, base.den() * 4)
        };
        let out = doc.apply(Command::SetDuration {
            section,
            event,
            dur: new,
        })?;
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
        Ok(Effect::Edited(out))
    }

    /// A rest filling the whole bar at the caret (or the selection's bar).
    fn bar_rest(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let section = doc
            .score()
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let (mut start, mut end) = edit::bar_at(section, at);
        // Typing mid-bar, the bar rest goes in the next bar.
        if self.active && start != at {
            (start, end) = edit::bar_at(section, end);
        }
        let out = doc.apply(Command::PlaceEvent {
            loc: loc.clone(),
            at: start,
            dur: end - start,
            pitches: Vec::new(),
            mode: EntryMode::Overwrite,
        })?;
        if self.active
            && let Some(c) = &mut self.caret
        {
            c.at = end;
        }
        self.selected = out.event.clone();
        self.close_lines(doc)?;
        Ok(Effect::Edited(out))
    }

    // ---- Tuplets ----

    /// With sticky tuplets on, starts a tuplet of the last kind at the caret
    /// when it is not already in one. True when it did.
    pub(super) fn sticky_tuplet(
        &mut self,
        doc: &mut Document,
        caret: &Caret,
    ) -> Result<bool, EditError> {
        let Some(ratio) = self
            .last_ratio
            .filter(|_| self.sticky_tuplets && self.active)
        else {
            return Ok(false);
        };
        let inside = doc
            .score()
            .sections
            .get(&caret.loc.section)
            .and_then(|s| s.staves.get(&caret.loc.staff))
            .is_some_and(|content| {
                let Some(voice) = content.voices.get(caret.loc.voice) else {
                    return false;
                };
                content.tuplets.iter().any(|t| {
                    let from = voice.iter().find(|e| e.id == t.from);
                    let to = voice.iter().find(|e| e.id == t.to);
                    matches!((from, to), (Some(a), Some(b)) if a.at <= caret.at && caret.at < b.at + b.dur)
                })
            });
        if inside {
            return Ok(false);
        }
        doc.apply(Command::PlaceTuplet {
            loc: caret.loc.clone(),
            at: caret.at,
            unit: self.value(),
            ratio,
        })?;
        Ok(true)
    }

    // ---- Lines ----

    /// S, H and the line gallery. During input the line starts on the note
    /// just typed and grows with every note until a rest or the stop key.
    /// Otherwise it runs from the selected note to the next one, or over
    /// the selected passage.
    fn start_line(&mut self, doc: &mut Document, kind: &str) -> Result<Effect, EditError> {
        let score = doc.score();
        let (section, from, to, open) = if let Some(r) = self.range.clone() {
            let staff = r.staves.first().cloned().unwrap_or_default();
            let notes: Vec<String> = score
                .sections
                .get(&r.section)
                .and_then(|s| s.staves.get(&staff))
                .and_then(|c| c.voices.first())
                .map(|v| {
                    v.iter()
                        .filter(|e| {
                            e.grace.is_none()
                                && !e.notes.is_empty()
                                && e.at >= r.from
                                && e.at < r.to
                        })
                        .map(|e| e.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let (Some(a), Some(b)) = (notes.first(), notes.last()) else {
                return Ok(Effect::Status("The selection has no notes".into()));
            };
            (r.section.clone(), a.clone(), b.clone(), false)
        } else if let Some((section, event)) = self.selected.clone() {
            if self.active {
                (section, event.clone(), event, true)
            } else {
                let next = next_note(score, &section, &event).unwrap_or_else(|| event.clone());
                (section, event, next, false)
            }
        } else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let out = doc.apply(Command::AddLine {
            section: section.clone(),
            kind: kind.to_owned(),
            from,
            to,
        })?;
        if open && let Some(id) = &out.id {
            self.open_lines.push((section, id.clone()));
        }
        Ok(Effect::Edited(out))
    }

    /// Extends the open lines to a note just typed.
    pub(super) fn extend_lines(
        &mut self,
        doc: &mut Document,
        section: &str,
        event: &str,
    ) -> Result<(), EditError> {
        let open = std::mem::take(&mut self.open_lines);
        for (s, id) in open {
            let exists = doc
                .score()
                .sections
                .get(&s)
                .is_some_and(|x| x.lines.iter().any(|l| l.id == id));
            if !exists {
                continue;
            }
            if s == section {
                doc.apply_amend(Command::SetLineEnd {
                    section: s.clone(),
                    id: id.clone(),
                    to: event.to_owned(),
                })?;
            }
            self.open_lines.push((s, id));
        }
        Ok(())
    }

    /// Stops every line being drawn. A line still on one note is removed.
    pub fn close_lines(&mut self, doc: &mut Document) -> Result<(), EditError> {
        self.close_lines_where(doc, |_| true)
    }

    fn close_lines_where(
        &mut self,
        doc: &mut Document,
        which: impl Fn(&str) -> bool,
    ) -> Result<(), EditError> {
        let open = std::mem::take(&mut self.open_lines);
        for (section, id) in open {
            let line = doc
                .score()
                .sections
                .get(&section)
                .and_then(|s| s.lines.iter().find(|l| l.id == id))
                .cloned();
            let Some(line) = line else {
                continue;
            };
            if !which(&line.line_type) {
                self.open_lines.push((section, id));
                continue;
            }
            if line.from == line.to {
                doc.apply_amend(Command::RemoveLine { section, id })?;
            }
        }
        Ok(())
    }

    /// Shift+S stops slurs; Shift+L stops the other lines.
    fn stop_lines(&mut self, doc: &mut Document, slurs: bool) -> Result<Effect, EditError> {
        let before = doc.revision();
        self.close_lines_where(doc, |t| (t == "slur") == slurs)?;
        if doc.revision() != before {
            return Ok(Effect::Edited(Outcome::default()));
        }
        Ok(Effect::State)
    }

    // ---- Re-input pitches ----

    /// Retypes the pitch of the next note at or after the caret, keeping its
    /// rhythm. Rests are skipped.
    pub(super) fn reinput_letter(
        &mut self,
        doc: &mut Document,
        letter: char,
    ) -> Result<Effect, EditError> {
        let Some(caret) = self.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        let step = step_of(letter).expect("a to g");
        let score = doc.score();
        let section = score
            .sections
            .get(&caret.loc.section)
            .ok_or_else(|| EditError::NoSection(caret.loc.section.clone()))?;
        let Some(e) = section
            .staves
            .get(&caret.loc.staff)
            .and_then(|c| c.voices.get(caret.loc.voice))
            .and_then(|v| {
                v.iter()
                    .find(|e| e.grace.is_none() && !e.notes.is_empty() && e.at >= caret.at)
            })
            .cloned()
        else {
            return Ok(Effect::Status("No more notes to re-input".into()));
        };
        let reference = self.last.unwrap_or_else(|| {
            e.notes.last().map_or_else(
                || self.middle(score, &caret.loc.staff),
                |n| self.to_shown(score, &caret.loc.staff, n.pitch),
            )
        });
        let mut pitch = nearest(step, reference);
        let fifths = self.shown_key(score, section, &caret.loc.staff, e.at);
        pitch.alter = self.accidental.take().unwrap_or(key_alter(fifths, step));
        let stored = self.to_stored(score, &caret.loc.staff, pitch);
        let out = if e.notes.len() == 1 {
            // One note keeps its tie.
            doc.apply(Command::SetPitches {
                section: caret.loc.section.clone(),
                event: e.id.clone(),
                pitches: vec![stored],
            })?
        } else {
            doc.apply(Command::PlaceEvent {
                loc: caret.loc.clone(),
                at: e.at,
                dur: e.dur,
                pitches: vec![stored],
                mode: EntryMode::Overwrite,
            })?
        };
        self.last = Some(pitch);
        self.selected = Some((caret.loc.section.clone(), e.id.clone()));
        if let Some(c) = &mut self.caret {
            c.at = e.at + e.dur;
        }
        Ok(Effect::Edited(out))
    }

    // ---- Passages ----

    /// The selection as a passage: the range, or the selected event (a whole
    /// tuplet when the event is in one).
    fn passage(&self, score: &Score) -> Option<Passage> {
        if let Some(r) = &self.range {
            return Some(Passage {
                section: r.section.clone(),
                staves: r.staves.clone(),
                voice: None,
                from: r.from,
                to: r.to,
            });
        }
        let (section, event) = self.selected.as_ref()?;
        let (loc, _) = locate(score, section, event).ok()?;
        let s = score.sections.get(section)?;
        let content = s.staves.get(&loc.staff)?;
        let voice = content.voices.get(loc.voice)?;
        let e = voice.iter().find(|e| e.id == *event)?;
        let i = voice.iter().position(|x| x.id == *event)?;
        let mut from = e.at;
        let mut to = e.at + e.dur;
        for t in &content.tuplets {
            let a = voice.iter().position(|x| x.id == t.from);
            let b = voice.iter().position(|x| x.id == t.to);
            if let (Some(a), Some(b)) = (a, b)
                && a <= i
                && i <= b
            {
                from = from.min(voice[a].at);
                to = to.max(voice[b].at + voice[b].dur);
            }
        }
        Some(Passage {
            section: section.clone(),
            staves: vec![loc.staff],
            voice: Some(loc.voice),
            from,
            to,
        })
    }

    /// R: repeats the selection right after itself.
    fn repeat(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(p) = self.passage(doc.score()) else {
            return Ok(Effect::Status(
                "Select a note or a passage to repeat".into(),
            ));
        };
        let len = p.to - p.from;
        let out = doc.apply(Command::CopyPassage {
            passage: p.clone(),
            to_section: p.section.clone(),
            to_staves: p.staves.clone(),
            at: p.to,
        })?;
        if let Some(r) = &mut self.range {
            r.from = p.to;
            r.to = p.to + len;
        } else if out.event.is_some() {
            // The last event of the copy, so R again repeats once more.
            self.selected = last_event_before(doc.score(), &p, p.to + len).or(out.event.clone());
        }
        if self.active
            && let Some(c) = &mut self.caret
        {
            c.at = p.to + len;
        }
        Ok(Effect::Edited(out))
    }

    /// Alt+click: copies the selection to a place.
    pub fn copy_to(&mut self, doc: &mut Document, target: &Caret) -> Effect {
        let Some(clip) = self.copy(doc) else {
            return Effect::Status("Select a note or a passage to copy".into());
        };
        self.paste(doc, &clip, target)
    }

    /// Copy: the selected passage (or note) and its music as it is now.
    pub fn copy(&self, doc: &Document) -> Option<Clip> {
        let passage = self.passage(doc.score())?;
        let source = doc.score().sections.get(&passage.section)?.clone();
        Some(Clip {
            source: Box::new(source),
            passage,
        })
    }

    /// Paste: writes a copied passage at a place, over what is there, and
    /// selects what was pasted.
    pub fn paste(&mut self, doc: &mut Document, clip: &Clip, target: &Caret) -> Effect {
        let p = &clip.passage;
        let staves = all_staves(doc.score());
        let Some(first) = staves.iter().position(|s| *s == target.loc.staff) else {
            return Effect::Unhandled;
        };
        let Some(to_staves) = staves.get(first..first + p.staves.len()) else {
            return Effect::Status("Not enough staves below to paste into".into());
        };
        let len = p.to - p.from;
        match doc.apply(Command::PastePassage {
            source: clip.source.clone(),
            passage: p.clone(),
            to_section: target.loc.section.clone(),
            to_staves: to_staves.to_vec(),
            at: target.at,
        }) {
            Ok(out) => {
                if self.range.is_some() || p.voice.is_none() {
                    self.selected = None;
                    self.range = Some(Range {
                        section: target.loc.section.clone(),
                        staves: to_staves.to_vec(),
                        from: target.at,
                        to: target.at + len,
                    });
                } else if out.event.is_some() {
                    self.selected = out.event.clone();
                }
                Effect::Edited(out)
            }
            Err(e) => Effect::Status(e.to_string()),
        }
    }

    /// Where a paste goes: the start of the selected passage or note, or the
    /// caret.
    pub fn paste_target(&self, score: &Score) -> Option<Caret> {
        if let Some(r) = &self.range {
            return Some(Caret {
                loc: Loc {
                    section: r.section.clone(),
                    staff: r.staves.first()?.clone(),
                    voice: 0,
                },
                at: r.from,
                pitch: None,
            });
        }
        if let Some((section, event)) = &self.selected {
            let (loc, at) = locate(score, section, event).ok()?;
            return Some(Caret {
                loc,
                at,
                pitch: None,
            });
        }
        self.caret.clone()
    }

    /// Delete on a passage: clears it to rests and keeps it selected.
    pub fn clear_passage(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(passage) = self.range.as_ref().map(|r| Passage {
            section: r.section.clone(),
            staves: r.staves.clone(),
            voice: None,
            from: r.from,
            to: r.to,
        }) else {
            return Ok(Effect::Unhandled);
        };
        let out = doc.apply(Command::ClearPassage { passage })?;
        Ok(Effect::Edited(out))
    }

    /// The events a passage covers (notes and rests, not grace notes).
    fn passage_events(score: &Score, p: &Passage) -> Vec<String> {
        let Some(s) = score.sections.get(&p.section) else {
            return Vec::new();
        };
        p.staves
            .iter()
            .filter_map(|staff| s.staves.get(staff))
            .flat_map(|c| {
                c.voices.iter().enumerate().flat_map(|(v, events)| {
                    events.iter().filter(move |e| {
                        p.voice.is_none_or(|pv| pv == v) && e.at >= p.from && e.at < p.to
                    })
                })
            })
            .filter(|e| e.grace.is_none())
            .map(|e| e.id.clone())
            .collect()
    }

    /// X: flips stems, and hairpins and ottavas in a passage. Slurs, ties and
    /// tuplets follow the stems.
    pub(super) fn flip(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(p) = self.passage(score) else {
            return Ok(Effect::Unhandled);
        };
        let events = if self.range.is_some() {
            Self::passage_events(score, &p)
        } else {
            vec![self.selected.clone().expect("a passage").1]
        };
        let lines = if self.range.is_some() {
            score.sections[&p.section]
                .lines
                .iter()
                .filter(|l| l.line_type != "slur" && events.contains(&l.from))
                .map(|l| l.id.clone())
                .collect()
        } else {
            Vec::new()
        };
        let out = doc.apply(Command::Flip {
            section: p.section,
            events,
            lines,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Shift+V: swaps voices 1 and 2 over the selection.
    fn swap_voices(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(p) = self.passage(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let commands = p.staves.iter().map(|staff| Command::SwapVoices {
            section: p.section.clone(),
            staff: staff.clone(),
            from: p.from,
            to: p.to,
        });
        let out = doc.apply_all("Swap voices", commands.collect::<Vec<_>>())?;
        if let Some((section, event)) = &self.selected
            && let Ok((loc, _)) = locate(doc.score(), section, event)
            && let Some(c) = &mut self.caret
        {
            c.loc.voice = loc.voice;
        }
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    /// Ctrl+Shift+Up and Down: moves the selection to the staff above or below.
    fn move_staff(&mut self, doc: &mut Document, up: bool) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(p) = self.passage(score) else {
            return Ok(Effect::Unhandled);
        };
        let staves = all_staves(score);
        let mut order: Vec<String> = p.staves.clone();
        if !up {
            order.reverse();
        }
        let mut commands = Vec::new();
        let mut moved = Vec::new();
        for staff in &order {
            let i = staves.iter().position(|s| s == staff).unwrap_or(0);
            let target = if up {
                i.checked_sub(1).and_then(|j| staves.get(j))
            } else {
                staves.get(i + 1)
            };
            let Some(target) = target else {
                return Ok(Effect::Status(
                    if up {
                        "There is no staff above"
                    } else {
                        "There is no staff below"
                    }
                    .into(),
                ));
            };
            let one = Passage {
                staves: vec![staff.clone()],
                ..p.clone()
            };
            let events = if self.range.is_some() {
                Self::passage_events(score, &one)
            } else {
                vec![self.selected.clone().expect("a passage").1]
            };
            commands.push(Command::MoveToStaff {
                section: p.section.clone(),
                events,
                staff: target.clone(),
            });
            moved.push((staff.clone(), target.clone()));
        }
        let out = doc.apply_all("Move to staff", commands)?;
        if let Some(r) = &mut self.range {
            for s in &mut r.staves {
                if let Some((_, t)) = moved.iter().find(|(f, _)| f == s) {
                    *s = t.clone();
                }
            }
        }
        if let Some(c) = &mut self.caret
            && let Some((_, t)) = moved.iter().find(|(f, _)| *f == c.loc.staff)
        {
            c.loc.staff = t.clone();
        }
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    // ---- Bars ----

    fn section_of_selection(&self) -> Option<String> {
        self.range
            .as_ref()
            .map(|r| r.section.clone())
            .or_else(|| self.caret.as_ref().map(|c| c.loc.section.clone()))
            .or_else(|| self.selected.as_ref().map(|s| s.0.clone()))
    }

    /// Ctrl+B: a bar at the end of the section.
    fn add_bar(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(section) = self.section_of_selection() else {
            return Ok(Effect::Status("Select a section first".into()));
        };
        let Some(staff) = all_staves(doc.score()).into_iter().next() else {
            return Ok(Effect::Status("Add an instrument first".into()));
        };
        let out = doc.apply(Command::AddBar { section, staff })?;
        Ok(Effect::Edited(Outcome { event: None, ..out }))
    }

    /// Ctrl+Shift+B: a bar before the selected one.
    fn insert_bar(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Status("Select a bar first".into()));
        };
        let s = doc
            .score()
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let at = edit::bar_at(s, at).0;
        let out = doc.apply(Command::InsertBar {
            section: loc.section,
            at,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Ctrl+Backspace: deletes the bars the selection covers.
    fn delete_bars(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(p) = self.passage(doc.score()) else {
            return Ok(Effect::Status("Select the bars to delete".into()));
        };
        let s = doc
            .score()
            .sections
            .get(&p.section)
            .ok_or_else(|| EditError::NoSection(p.section.clone()))?;
        let from = edit::bar_at(s, p.from).0;
        let (last_start, last_end) = edit::bar_at(s, p.to);
        let to = if last_start == p.to { p.to } else { last_end };
        let out = doc.apply(Command::DeleteBars {
            section: p.section.clone(),
            from,
            to,
        })?;
        self.range = None;
        self.selected = None;
        self.chord_note = None;
        if let Some(c) = &mut self.caret
            && c.loc.section == p.section
        {
            c.at = from;
        }
        Ok(Effect::Edited(out))
    }

    // ---- Selection ----

    /// Tab and Shift+Tab: the next or previous object in the section, across
    /// staves and voices.
    fn cycle(&mut self, doc: &mut Document, forward: bool) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(section) = self.section_of_selection() else {
            return Ok(Effect::Unhandled);
        };
        let Some(s) = score.sections.get(&section) else {
            return Ok(Effect::Unhandled);
        };
        let staves = all_staves(score);
        let mut all: Vec<(Fraction, usize, usize, bool, String)> = Vec::new();
        for (staff, content) in &s.staves {
            let order = staves.iter().position(|x| x == staff).unwrap_or(usize::MAX);
            for (v, events) in content.voices.iter().enumerate() {
                for e in events {
                    all.push((e.at, order, v, e.grace.is_none(), e.id.clone()));
                }
            }
        }
        if all.is_empty() {
            return Ok(Effect::State);
        }
        all.sort();
        let current = self
            .selected
            .as_ref()
            .filter(|(sec, _)| *sec == section)
            .and_then(|(_, id)| all.iter().position(|x| x.4 == *id));
        let n = all.len();
        let next = match (current, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.selected = Some((section, all[next].4.clone()));
        self.range = None;
        self.chord_note = None;
        Ok(Effect::State)
    }

    /// Alt+Up and Down: one note of the selected chord.
    pub(super) fn chord_step(&mut self, doc: &mut Document, up: bool) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let n = event_ref(doc.score(), &section, &event)?.notes.len();
        if n < 2 {
            return Ok(Effect::Status("Select a chord to choose its notes".into()));
        }
        let current = self
            .chord_note
            .as_ref()
            .filter(|(id, _)| *id == event)
            .map(|(_, i)| *i);
        let i = match (current, up) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1).min(n - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        self.chord_note = Some((event, i));
        Ok(Effect::State)
    }

    /// The range, or a new one around the selected event.
    fn range_or_selection(&self, score: &Score) -> Option<(Range, usize)> {
        if let Some(r) = &self.range {
            return Some((r.clone(), 0));
        }
        let (section, event) = self.selected.as_ref()?;
        let (loc, at) = locate(score, section, event).ok()?;
        let e = event_ref(score, section, event).ok()?;
        Some((
            Range {
                section: section.clone(),
                staves: vec![loc.staff],
                from: at,
                to: at + e.dur,
            },
            loc.voice,
        ))
    }

    /// Shift+Left and Right extend the selection by a note; with Ctrl or
    /// Cmd, by a bar.
    pub(super) fn extend(
        &mut self,
        doc: &mut Document,
        forward: bool,
        by_bar: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((mut r, voice)) = self.range_or_selection(score) else {
            return Ok(Effect::Unhandled);
        };
        let Some(s) = score.sections.get(&r.section) else {
            return Ok(Effect::Unhandled);
        };
        if by_bar {
            if forward {
                r.to = edit::bar_at(s, r.to).1;
            } else {
                let (start, _) = edit::bar_at(s, r.to);
                let back = if start == r.to {
                    edit::bar_at(s, r.to - Fraction::new(1, 1024)).0
                } else {
                    start
                };
                if back > r.from {
                    r.to = back;
                } else {
                    let (bar_start, _) = edit::bar_at(s, r.from);
                    r.from = if bar_start < r.from {
                        bar_start
                    } else if r.from > Fraction::ZERO {
                        edit::bar_at(s, r.from - Fraction::new(1, 1024)).0
                    } else {
                        r.from
                    };
                }
            }
        } else {
            let staff = r.staves.first().cloned().unwrap_or_default();
            let events: Vec<(Fraction, Fraction)> = s
                .staves
                .get(&staff)
                .and_then(|c| c.voices.get(voice))
                .map(|v| {
                    v.iter()
                        .filter(|e| e.grace.is_none())
                        .map(|e| (e.at, e.at + e.dur))
                        .collect()
                })
                .unwrap_or_default();
            if forward {
                if let Some((_, end)) = events.iter().find(|(at, _)| *at >= r.to) {
                    r.to = *end;
                }
            } else {
                let inside: Vec<&(Fraction, Fraction)> = events
                    .iter()
                    .filter(|(at, end)| *at >= r.from && *end <= r.to)
                    .collect();
                if inside.len() > 1 {
                    r.to = inside.last().expect("two").0;
                } else if let Some((at, _)) = events.iter().rev().find(|(_, end)| *end <= r.from) {
                    r.from = *at;
                }
            }
        }
        self.range = Some(r);
        Ok(Effect::State)
    }

    /// Shift+Up and Down extend the selection by a staff.
    pub(super) fn extend_staff(
        &mut self,
        doc: &mut Document,
        up: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((mut r, _)) = self.range_or_selection(score) else {
            return Ok(Effect::Unhandled);
        };
        let staves = all_staves(score);
        let index = |id: &String| staves.iter().position(|s| s == id).unwrap_or(0);
        let edge = if up {
            r.staves.iter().map(index).min()
        } else {
            r.staves.iter().map(index).max()
        }
        .unwrap_or(0);
        let next = if up {
            edge.checked_sub(1)
        } else {
            Some(edge + 1).filter(|i| *i < staves.len())
        };
        if let Some(i) = next {
            r.staves.push(staves[i].clone());
            r.staves.sort_by_key(index);
        }
        self.range = Some(r);
        Ok(Effect::State)
    }
}

/// The next note (not a rest or grace note) after an event in its voice.
fn next_note(score: &Score, section: &str, event: &str) -> Option<String> {
    let s = score.sections.get(section)?;
    let (staff, v, i) = edit::find_event(s, event)?;
    s.staves[&staff].voices[v][i + 1..]
        .iter()
        .find(|e| e.grace.is_none() && !e.notes.is_empty())
        .map(|e| e.id.clone())
}

/// The last event of a passage's first staff that starts before `end`
/// (after a repeat, the end of the copy).
fn last_event_before(score: &Score, p: &Passage, end: Fraction) -> Option<(String, String)> {
    let s = score.sections.get(&p.section)?;
    let content = s.staves.get(p.staves.first()?)?;
    let voice = content.voices.get(p.voice.unwrap_or(0))?;
    voice
        .iter()
        .rfind(|e| e.grace.is_none() && e.at < end)
        .map(|e| (p.section.clone(), e.id.clone()))
}
