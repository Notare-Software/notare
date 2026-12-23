//! The Finale Simple Entry key map, in Finale's two key sets.
//!
//! Durations are picked on the numeric keypad (Full keyboard) or the number
//! row (Laptop Set). Keys that change a note act on the note just typed, or
//! on the selected note outside input; only durations carry on to the next.

use notare_model::{Articulation, BeamMode, Fraction, Grace, Section};

use super::*;
use crate::bars;

/// How the articulation key was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArticulationKey {
    /// Alt+A: one articulation on the note just typed.
    Once,
    /// Ctrl+Alt+Shift+A: also on every note that follows.
    Sticky,
}

/// Finale's duration numbers: 0 = 128th, 1 = 64th up to 8 = double whole.
fn duration(digit: u8) -> Option<Fraction> {
    match digit {
        0..=7 => Some(Fraction::new(1, 128 >> digit)),
        8 => Some(Fraction::new(2, 1)),
        _ => None,
    }
}

/// Finale's default articulation metatools.
fn metatool(letter: char) -> Option<Articulation> {
    match letter {
        's' => Some(Articulation::Staccato),
        'a' => Some(Articulation::Accent),
        't' => Some(Articulation::Tenuto),
        _ => None,
    }
}

/// Whether an event is beamed to the one before it, and that one's id.
/// `None` when no beam can join them.
fn beam_before(section: &Section, event: &str) -> Option<(String, bool)> {
    let (staff, v, i) = edit::find_event(section, event)?;
    let content = &section.staves[&staff];
    let voice = &content.voices[v];
    let e = &voice[i];
    let prev = voice[..i].iter().rev().find(|p| p.grace.is_none())?;
    // Eighths and shorter; in a tuplet the written value is longer than the
    // sounding one.
    let beamable = |x: &notare_model::Event| {
        let at = |id: &str| voice.iter().position(|y| y.id == id);
        let i = at(&x.id);
        let written = content
            .tuplets
            .iter()
            .filter(|t| at(&t.from) <= i && i <= at(&t.to) && at(&t.from).is_some())
            .fold(x.dur, |d, t| {
                Fraction::new(
                    d.num() * i64::from(t.ratio[0]),
                    d.den() * i64::from(t.ratio[1]),
                )
            });
        !x.is_rest() && written < Fraction::new(1, 4)
    };
    let (start, _) = edit::bar_at(section, e.at);
    if e.grace.is_some() || !beamable(e) || !beamable(prev) || prev.at < start {
        return None;
    }
    let joined = match e.beam {
        Some(BeamMode::Start | BeamMode::None) => false,
        _ if prev.beam == Some(BeamMode::None) => false,
        Some(BeamMode::Middle) => true,
        None | Some(BeamMode::Other(_)) => same_beat(section, start, prev.at, e.at),
    };
    Some((prev.id.clone(), joined))
}

/// Whether two positions of a bar fall in one beat, the unit of automatic
/// beaming (a dotted beat in compound time).
fn same_beat(section: &Section, bar: Fraction, a: Fraction, b: Fraction) -> bool {
    let time = bars::time_at(section, bar);
    bars::beat_index(time, a - bar) == bars::beat_index(time, b - bar)
}

impl NoteInput {
    /// The Finale key map.
    pub(super) fn finale(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
    ) -> Result<Effect, EditError> {
        use KeyCode::*;
        // The letter after the articulation key.
        if let Some(sticky) = self.articulation_key.take() {
            return self.pick_articulation(doc, key, sticky);
        }
        let m = key.mods;
        let laptop = self.prefs.profile == Profile::FinaleLaptop;
        let plain = !m.command && !m.alt && !m.shift;
        let shift = m.shift && !m.command && !m.alt;
        let alt = m.alt && !m.command && !m.shift;
        let command = m.command && !m.alt && !m.shift;
        let all = m.command && m.alt && m.shift;
        match key.code {
            Escape => self.escape(doc),
            // ---- Durations and rests
            Digit(d @ 0..=8) if all => self.pick_duration(doc, d),
            Digit(d @ 0..=8) if alt => {
                let dur = duration(d).expect("0 to 8");
                self.change_duration(doc, dur)
            }
            Digit(d @ 0..=8) if plain && laptop => self.pick_duration(doc, d),
            Pad(PadKey::Digit(d @ 1..=8)) if plain && !laptop => self.pick_duration(doc, d),
            Digit(0) | Pad(PadKey::Digit(0)) if plain && !laptop => self.type_rest(doc),
            Tab if plain => self.type_rest(doc),
            Enter if shift || alt => self.type_rest(doc),
            // ---- Tuplets
            Digit(9) if plain => self.start_tuplet(doc, [3, 2]),
            Pad(PadKey::Digit(9)) if plain && !laptop => self.start_tuplet(doc, [3, 2]),
            Digit(9) if alt => Ok(Effect::Popover(Popover::Tuplet)),
            Pad(PadKey::Digit(9)) if alt && !laptop => Ok(Effect::Popover(Popover::Tuplet)),
            // ---- Chords
            Digit(d @ 1..=8) if plain => self.stack(doc, d, true),
            Digit(d @ 2..=9) if shift && !laptop => self.stack(doc, d, false),
            Digit(9) if m.command && m.shift && !m.alt && !laptop => self.stack(doc, 9, true),
            F(n @ 2..=8) if plain && laptop => self.stack(doc, n, true),
            F(n @ 2..=9) if shift && laptop => self.stack(doc, n, false),
            F(9) if m.command && m.shift && !m.alt && laptop => self.stack(doc, 9, true),
            // ---- Notes
            Letter(c @ 'a'..='g') if plain => self.type_letter(doc, c),
            Letter(c @ 'a'..='g') if shift => self.add_letter(doc, c),
            Letter('r') if plain => self.toggle_rest(doc),
            Enter if plain => self.type_caret_note(doc),
            Pad(PadKey::Enter) if plain && !laptop => self.type_caret_note(doc),
            Enter if command => self.add_caret_pitch(doc),
            Letter('g') if alt => self.make_grace(doc),
            Letter('g') if m.command && m.alt => self.grace_before(doc, Grace::Appoggiatura),
            Letter('g') if command => self.grace_before(doc, Grace::Acciaccatura),
            // Layers are Notare's voices.
            Digit(v @ 1..=4) if m.shift && m.alt && !m.command => Ok(self.choose_voice(v)),
            Delete | Backspace if !m.command => self.delete(doc),
            // ---- The note just typed
            Symbol('.') if plain => self.dot(doc),
            Pad(PadKey::Dot) if plain && !laptop => self.dot(doc),
            Letter('t') if plain => self.tie(doc),
            Letter('t') if shift => self.tie_before(doc),
            Pad(PadKey::Slash) if plain && !laptop => self.tie(doc),
            Pad(PadKey::Slash) if command && !laptop => self.tie_before(doc),
            Letter('n') if plain => self.accidental(doc, 0),
            // Shift with = types + on most keyboards, and with - types _.
            Symbol('=' | '+') if shift => self.accidental(doc, 2),
            Symbol('-' | '_') if shift => self.accidental(doc, -2),
            Symbol('=' | '+') if plain && laptop => self.chromatic(doc, 1),
            Symbol('-') if plain && laptop => self.chromatic(doc, -1),
            Symbol('=' | '+') if plain || (alt && laptop) => self.accidental(doc, 1),
            Symbol('-') if plain || (alt && laptop) => self.accidental(doc, -1),
            Pad(PadKey::Plus) if plain && !laptop => self.chromatic(doc, 1),
            Pad(PadKey::Minus) if plain && !laptop => self.chromatic(doc, -1),
            Symbol('\\') if plain => self.edit_selected_pitches(doc, |p, _| respell(p)),
            Letter('e') if alt => self.edit_selected_pitches(doc, |p, _| respell(p)),
            Letter('l') if plain => self.flip(doc),
            Letter('l') if shift => self.default_stem(doc),
            Letter('f') if command => self.turn_ties(doc, false),
            Letter('f') if m.command && m.shift && !m.alt => self.turn_ties(doc, true),
            // Shift with / types ? on most keyboards.
            Symbol('/' | '?') if shift => self.default_beam(doc),
            Symbol('/') if plain => self.break_beam(doc),
            // ---- Markings
            Letter('a') if alt => Ok(self.ask_articulation(ArticulationKey::Once)),
            Letter('a') if all => Ok(self.ask_articulation(ArticulationKey::Sticky)),
            Pad(PadKey::Star) if plain && !laptop => {
                Ok(self.ask_articulation(ArticulationKey::Once))
            }
            Pad(PadKey::Star) if command && !laptop => {
                Ok(self.ask_articulation(ArticulationKey::Sticky))
            }
            Symbol('`') if plain && laptop => Ok(self.ask_articulation(ArticulationKey::Once)),
            Symbol('`' | '~') if m.shift && m.alt && !m.command && laptop => {
                Ok(self.ask_articulation(ArticulationKey::Sticky))
            }
            Letter('l') if command => Ok(Effect::Popover(Popover::Lyrics)),
            Letter('k') if command => Ok(Effect::Popover(Popover::Chords)),
            Letter('e') if command => Ok(Effect::Popover(Popover::Dynamics)),
            // Finale's Expression tool.
            Letter('x') if plain || alt => Ok(Effect::Popover(Popover::Dynamics)),
            // Finale has no Force Duration, and O hides a note there.
            Letter('o') if shift => Ok(self.toggle_force_duration(doc)),
            Letter('t') if command => Ok(Effect::Popover(Popover::Techniques)),
            Letter('r') if command => Ok(Effect::Popover(Popover::RehearsalMark)),
            Letter('c') if alt => Ok(Effect::Popover(Popover::Clef)),
            Letter('k') if alt => Ok(Effect::Popover(Popover::Key)),
            Letter('t') if alt => Ok(Effect::Popover(Popover::Time)),
            // ---- Moving
            Up | Down if m.alt && !m.command => {
                let step = if m.shift { 7 } else { 1 };
                self.move_pitch(doc, if key.code == Up { step } else { -step }, false)
            }
            Up | Down if command => self.chord_or_staff(doc, key.code == Up),
            Up | Down if shift && !self.active => self.extend_staff(doc, key.code == Up),
            Up | Down if !m.command => self.move_height(doc, key.code == Up, m.shift),
            Left | Right if m.alt => Ok(Effect::Unhandled),
            Left | Right if m.shift && !self.active => {
                self.extend(doc, key.code == Right, m.command)
            }
            Left | Right => self.step_selection(doc, key.code == Right, m.command),
            _ => Ok(Effect::Unhandled),
        }
    }

    /// The keys that work differently on a tab staff: the number row chooses
    /// the string and the keypad types the fret.
    pub(super) fn finale_tab(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
        tab: &TabCaret,
        last: Option<&tab::Digit>,
    ) -> Option<Result<Effect, EditError>> {
        use KeyCode::*;
        let m = key.mods;
        let plain = !m.command && !m.alt && !m.shift;
        let alt = m.alt && !m.command && !m.shift;
        let command = m.command && !m.alt && !m.shift;
        let fret = match key.code {
            Pad(PadKey::Digit(d)) if plain => d,
            Pad(PadKey::Digit(d)) if command => 10 + d,
            Digit(d) if m.command && m.shift && !m.alt => d,
            Enter | Pad(PadKey::Enter) if plain => 0,
            Digit(d @ 1..=8) if plain => return Some(Ok(self.choose_string(doc.score(), tab, d))),
            Digit(d @ 1..=8) if alt => {
                let effect = self.choose_string(doc.score(), tab, d);
                self.tab.joins = effect == Effect::State && self.cursor.selected.is_some();
                return Some(Ok(effect));
            }
            Digit(d @ 0..=8) if m.command && m.alt && !m.shift => {
                let dur = duration(d).expect("0 to 8");
                return Some(self.change_duration(doc, dur));
            }
            Pad(PadKey::Digit(d @ 0..=8)) if m.command && m.alt && !m.shift => {
                self.next.duration = duration(d).expect("0 to 8");
                self.next.dots = 0;
                return Some(Ok(Effect::State));
            }
            Digit(d @ 0..=8) if m.command && m.alt => {
                self.next.duration = duration(d).expect("0 to 8");
                self.next.dots = 0;
                return Some(Ok(Effect::State));
            }
            Up | Down if plain && self.active => {
                self.step_string(doc.score(), tab, key.code == Up);
                return Some(Ok(Effect::State));
            }
            Up | Down if alt => return Some(self.move_string(doc, key.code == Up)),
            _ => return None,
        };
        // Without a keypad there is no Ctrl+keypad for the frets from 10: two
        // digits typed quickly are one fret.
        let two = self.prefs.profile == Profile::FinaleLaptop && fret < 10;
        if two && let Some(done) = self.second_digit(doc, tab, fret, last) {
            return Some(done);
        }
        self.start_at_caret();
        let effect = self.put_fret(doc, tab, fret, false);
        if two && let Ok(effect) = &effect {
            self.remember_digit(effect, tab, fret);
        }
        Some(effect)
    }

    /// The selected note, when it is the one just typed: the caret stands at
    /// its end.
    fn just_typed(&self, score: &Score) -> Option<(String, String)> {
        let caret = self.cursor.caret.as_ref().filter(|_| self.active)?;
        let (section, event) = self.cursor.selected.clone()?;
        let (loc, _) = locate(score, &section, &event).ok()?;
        let e = event_ref(score, &section, &event).ok()?;
        // A note split at a barline ends where its last tied piece does.
        let voice = &score.sections[&section].staves[&loc.staff].voices[loc.voice];
        let mut end = e.at + e.dur;
        let mut tied = !e.notes.is_empty() && e.notes.iter().all(|n| n.tie);
        while tied && end < caret.at {
            let next = voice.iter().find(|x| x.grace.is_none() && x.at == end)?;
            end = end + next.dur;
            tied = !next.notes.is_empty() && next.notes.iter().all(|n| n.tie);
        }
        (loc == caret.loc && end == caret.at).then_some((section, event))
    }

    /// A duration key: the value of the next note.
    fn pick_duration(&mut self, doc: &mut Document, digit: u8) -> Result<Effect, EditError> {
        self.next.duration = duration(digit).expect("0 to 8");
        self.next.dots = 0;
        if self.prefs.duration_commits && self.active {
            return self.type_caret_note(doc);
        }
        Ok(Effect::State)
    }

    /// Alt with a duration number: the value of the note just typed, or of
    /// the selected note. The next note keeps the chosen value.
    pub fn change_duration(
        &mut self,
        doc: &mut Document,
        dur: Fraction,
    ) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let follow = self.just_typed(doc.score()).is_some();
        if follow && self.pieces_of(doc.score(), &section, &event).len() > 1 {
            // The note was split: all of its pieces are one note here.
            let (_, at) = locate(doc.score(), &section, &event)?;
            let out = doc.apply(Command::Lengthen {
                section,
                events: vec![event],
                times: Fraction::ZERO,
                plus: dur,
            })?;
            if let Some(c) = &mut self.cursor.caret {
                c.at = at + dur;
            }
            return Ok(Effect::Edited(out));
        }
        let out = doc.apply(Command::SetDuration {
            section,
            event,
            dur,
        })?;
        if out.event.is_some() {
            self.cursor.selected = out.event.clone();
        }
        if follow
            && let Some(end) = out.next_at
            && let Some(c) = &mut self.cursor.caret
        {
            c.at = end;
        }
        Ok(Effect::Edited(out))
    }

    /// `.` dots the note just typed (or undots it). Before a note is typed it
    /// dots the next one.
    pub(super) fn dot(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        if !self.active {
            return self.toggle_dot(doc);
        }
        let Some((section, event)) = self.just_typed(doc.score()) else {
            return self.toggle_dot(doc);
        };
        // A note split at a barline or for the meter is as long as all of it.
        let mut dur = Fraction::ZERO;
        for piece in self.pieces_of(doc.score(), &section, &event) {
            dur = dur + event_ref(doc.score(), &section, &piece)?.dur;
        }
        let undotted = Fraction::new(dur.num() * 2, dur.den() * 3);
        let new = if dur.num() % 3 == 0 && edit::is_plain(undotted) {
            undotted
        } else {
            dur + Fraction::new(dur.num(), dur.den() * 2)
        };
        self.change_duration(doc, new)
    }

    /// An interval above or below the note just typed.
    fn stack(&mut self, doc: &mut Document, n: u8, above: bool) -> Result<Effect, EditError> {
        if self.cursor.selected.is_none() {
            let hint = if self.prefs.profile == Profile::FinaleLaptop {
                "Function keys add intervals to a note: type a note first"
            } else {
                "Numbers add intervals to a note. Durations are on the numeric keypad; \
                 without one, choose Finale Laptop in Preferences"
            };
            return Ok(Effect::Status(hint.into()));
        }
        self.interval(doc, n, above)
    }

    /// R: the selected note becomes a rest, or a rest a note.
    fn toggle_rest(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let e = event_ref(doc.score(), &section, &event)?;
        if !e.is_rest() {
            let n = e.notes.len();
            let commands = (0..n).map(|_| Command::RemovePitch {
                section: section.clone(),
                event: event.clone(),
                note: 0,
            });
            let out = doc.apply_all("Rest", commands.collect::<Vec<_>>())?;
            return Ok(Effect::Edited(out.into_iter().last().unwrap_or_default()));
        }
        if self.kit(doc.score()).is_some() {
            return self.add_chosen_drum(doc);
        }
        let (loc, _) = locate(doc.score(), &section, &event)?;
        let shown = self
            .next
            .last
            .unwrap_or_else(|| self.middle(doc.score(), &loc.staff));
        let pitch = self.to_stored(doc.score(), &loc.staff, shown);
        let out = doc.apply(Command::AddPitch {
            section,
            event,
            pitch,
        })?;
        Ok(Effect::Edited(out))
    }

    /// The caret's height, as a shown pitch.
    fn caret_pitch(&self, score: &Score) -> Option<Pitch> {
        let caret = self.cursor.caret.as_ref()?;
        Some(
            caret
                .pitch
                .unwrap_or_else(|| self.middle(score, &caret.loc.staff)),
        )
    }

    /// Enter: a note at the caret's height.
    fn type_caret_note(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        if self.cursor.caret.is_some()
            && let Some(drum) = self.drum(doc.score())
        {
            return self.type_drum(doc, &drum);
        }
        let Some(pitch) = self.caret_pitch(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let caret = self.cursor.caret.clone().expect("it has a pitch");
        let pitch = self.spell(doc.score(), &caret.loc, caret.at, pitch);
        self.place_pitch(doc, pitch)
    }

    /// Ctrl+Enter: adds the caret's height to the note just typed.
    fn add_caret_pitch(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        if self.kit(doc.score()).is_some() {
            return self.add_chosen_drum(doc);
        }
        let (Some(shown), Some((section, event))) =
            (self.caret_pitch(doc.score()), self.cursor.selected.clone())
        else {
            return Ok(Effect::Unhandled);
        };
        let (loc, at) = locate(doc.score(), &section, &event)?;
        let shown = self.unmarked(doc.score(), &loc, at, shown);
        let pitch = self.to_stored(doc.score(), &loc.staff, shown);
        let out = doc.apply(Command::AddPitch {
            section,
            event,
            pitch,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Up and Down: the caret's height during input, else the selected note.
    fn move_height(
        &mut self,
        doc: &mut Document,
        up: bool,
        octave: bool,
    ) -> Result<Effect, EditError> {
        let steps = if octave { 7 } else { 1 } * if up { 1 } else { -1 };
        if !self.active && self.cursor.selected.is_some() {
            return self.move_pitch(doc, steps, false);
        }
        if self.kit(doc.score()).is_some() {
            self.step_drum(doc.score(), up);
            return Ok(Effect::State);
        }
        let Some(from) = self.caret_pitch(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        if let Some(caret) = &mut self.cursor.caret {
            caret.pitch = Some(diatonic_shift(from, steps, 0));
        }
        Ok(Effect::State)
    }

    /// Ctrl+Up and Down: the next note of the chord, then the staff above or
    /// below.
    pub(super) fn chord_or_staff(
        &mut self,
        doc: &mut Document,
        up: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        if let Some((section, event)) = &self.cursor.selected {
            let n = event_ref(score, section, event)?.notes.len();
            let current = self
                .cursor
                .chord_note
                .as_ref()
                .filter(|(id, _)| id == event)
                .map(|(_, i)| *i);
            let edge = if up { n.saturating_sub(1) } else { 0 };
            if n > 1 && current != Some(edge) {
                return self.chord_step(doc, up);
            }
        }
        let Some((loc, at)) = self.position(score) else {
            return Ok(Effect::Unhandled);
        };
        let Some(staff) = self.next_staff(score, up) else {
            return Ok(Effect::State);
        };
        let staff = self.enter_staff(score, &staff, None);
        self.cursor.chord_note = None;
        self.next.last = None;
        if self.active {
            if let Some(c) = &mut self.cursor.caret {
                c.loc.staff = staff;
                c.pitch = None;
            }
            self.cursor.selected = None;
            return Ok(Effect::State);
        }
        let event = score
            .sections
            .get(&loc.section)
            .and_then(|s| s.staves.get(&staff))
            .and_then(|c| c.voices.first())
            .and_then(|v| {
                v.iter()
                    .find(|e| e.grace.is_none() && e.at + e.dur > at)
                    .map(|e| e.id.clone())
            });
        if let Some(event) = event {
            self.cursor.selected = Some((loc.section, event));
        }
        Ok(Effect::State)
    }

    /// Shift+T: ties the note before the selected one to it.
    fn tie_before(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let score = doc.score();
        let here = event_ref(score, &section, &event)?;
        let Some((before, at, dur)) = neighbour(score, &section, &event, false) else {
            return Ok(Effect::Status("There is no note before this one".into()));
        };
        let prev = event_ref(score, &section, &before)?;
        let same = prev
            .notes
            .iter()
            .any(|p| here.notes.iter().any(|n| n.sounds_like(p)));
        if !same || at + dur != here.at {
            return Ok(Effect::Status(
                "A tie joins two notes of the same pitch".into(),
            ));
        }
        let out = doc.apply(Command::ToggleTie {
            section,
            event: before,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Alt+G: the note just typed (or selected) becomes a grace note on the
    /// note after it, or on the next note typed.
    fn make_grace(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let typed = self.just_typed(doc.score()).is_some();
        let score = doc.score();
        let (_, at) = locate(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let Some(note) = e.notes.last().cloned() else {
            return Ok(Effect::Status("A rest can't be a grace note".into()));
        };
        let note = Note {
            pitch: note.pitch,
            drum: note.drum,
            ..Note::default()
        };
        if e.grace.is_some() {
            return Ok(Effect::Status("This is a grace note already".into()));
        }
        if typed {
            let out = doc.apply(Command::DeleteEvent { section, event })?;
            if let Some(c) = &mut self.cursor.caret {
                c.at = at;
            }
            self.cursor.selected = None;
            self.next.pending_graces.push((note, Grace::Acciaccatura));
            return Ok(Effect::Edited(out));
        }
        let next = neighbour(score, &section, &event, true)
            .map(|n| n.0)
            .filter(|id| event_ref(score, &section, id).is_ok_and(|e| !e.is_rest()));
        let Some(next) = next else {
            return Ok(Effect::Status(
                "A grace note leads into the note after it".into(),
            ));
        };
        let out = doc.apply_all(
            "Grace note",
            [
                Command::DeleteEvent {
                    section: section.clone(),
                    event,
                },
                Command::AddGrace {
                    section,
                    event: next,
                    note,
                    dur: Fraction::new(1, 8),
                    kind: Grace::Acciaccatura,
                },
            ],
        )?;
        let out = out.into_iter().last().unwrap_or_default();
        self.cursor.selected = out.event.clone();
        Ok(Effect::Edited(out))
    }

    // ---- Stems and beams ----

    /// The selected events: a passage's, or the one selected.
    pub(super) fn chosen(&self, score: &Score) -> Option<(String, Vec<String>)> {
        let Some(r) = &self.cursor.range else {
            return self.cursor.selected.clone().map(|(s, e)| (s, vec![e]));
        };
        let section = score.sections.get(&r.section)?;
        let events = r
            .staves
            .iter()
            .filter_map(|s| section.staves.get(s))
            .flat_map(|c| c.voices.iter().flatten())
            .filter(|e| e.grace.is_none() && e.at >= r.from && e.at < r.to)
            .map(|e| e.id.clone())
            .collect();
        Some((r.section.clone(), events))
    }

    /// Shift+L: automatic stems.
    fn default_stem(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, events)) = self.chosen(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let out = doc.apply(Command::SetStem {
            section,
            events,
            stem: None,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Shift+/: automatic beams.
    fn default_beam(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, events)) = self.chosen(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let out = doc.apply(Command::SetBeam {
            section,
            events,
            beam: None,
        })?;
        Ok(Effect::Edited(out))
    }

    /// `/`: breaks the beam from the note before, or joins it.
    fn break_beam(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let s = &doc.score().sections[&section];
        let Some((prev, joined)) = beam_before(s, &event) else {
            return Ok(Effect::Status(
                "Only eighth notes and shorter in one bar can share a beam".into(),
            ));
        };
        let before = event_ref(doc.score(), &section, &prev)?;
        let mut commands = Vec::new();
        if !joined && before.beam == Some(BeamMode::None) {
            commands.push(Command::SetBeam {
                section: section.clone(),
                events: vec![prev],
                beam: None,
            });
        }
        commands.push(Command::SetBeam {
            section,
            events: vec![event],
            beam: Some(if joined {
                BeamMode::Start
            } else {
                BeamMode::Middle
            }),
        });
        let out = doc.apply_all("Beam", commands)?;
        Ok(Effect::Edited(out.into_iter().last().unwrap_or_default()))
    }

    // ---- Articulations ----

    fn ask_articulation(&mut self, key: ArticulationKey) -> Effect {
        self.articulation_key = Some(key);
        Effect::Status("Articulation: S staccato, A accent, T tenuto".into())
    }

    /// The letter after the articulation key. Esc or any other key leaves
    /// the note as it is.
    pub(super) fn pick_articulation(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
        how: ArticulationKey,
    ) -> Result<Effect, EditError> {
        let KeyCode::Letter(letter) = key.code else {
            return Ok(Effect::State);
        };
        let Some(a) = metatool(letter) else {
            return Ok(Effect::State);
        };
        if how == ArticulationKey::Sticky {
            if let Some(i) = self.next.sticky_articulations.iter().position(|x| *x == a) {
                self.next.sticky_articulations.remove(i);
                return Ok(Effect::State);
            }
            self.next.sticky_articulations.push(a);
            let has = match &self.cursor.selected {
                Some((s, e)) => event_ref(doc.score(), s, e)?.articulations.contains(&a),
                None => true,
            };
            if has {
                return Ok(Effect::State);
            }
        }
        self.articulation(doc, a)
    }
}
