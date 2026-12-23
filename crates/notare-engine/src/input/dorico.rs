//! The Dorico key map: durations on the number row, markings from popovers
//! on Shift plus a letter, and a caret that Space and the arrows move.
//!
//! Durations, dots, accidentals and articulations are chosen before the note
//! and stay chosen, except accidentals, which are used up by one note.

use std::time::{Duration, Instant};

use notare_model::{Articulation, Fraction, Grace};

use super::*;
use crate::edit::InsertScope;

/// How soon a duration key pressed again adds a dot.
const TWICE: Duration = Duration::from_millis(400);

/// Dorico's duration numbers: 1 = 128th, 6 = quarter, 9 = double whole.
fn duration(digit: u8) -> Fraction {
    Fraction::new(1 << (digit - 1), 128)
}

/// The rhythmic grid values, finest first.
const GRID: [i64; 7] = [64, 32, 16, 8, 4, 2, 1];

impl NoteInput {
    /// The Dorico key map.
    pub(super) fn dorico(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
    ) -> Result<Effect, EditError> {
        use KeyCode::*;
        let last_digit = self.dorico.last_digit.take();
        let m = key.mods;
        let plain = !m.command && !m.alt && !m.shift;
        let shift = m.shift && !m.command && !m.alt;
        let alt = m.alt && !m.command && !m.shift;
        let command = m.command && !m.alt && !m.shift;
        let shift_alt = m.shift && m.alt && !m.command;
        let command_alt = m.command && m.alt && !m.shift;
        let bare = !m.command && !m.alt;
        if let Some(a) = articulations(key).filter(|_| bare) {
            return self.latch_articulations(doc, a);
        }
        match key.code {
            // ---- Starting and stopping
            Escape => self.escape(doc),
            Letter('n') if shift => self.toggle_input(doc),
            Enter if plain => self.toggle_input(doc),
            // ---- Popovers
            Letter(c) if shift && popover(c).is_some() => {
                Ok(Effect::Popover(popover(c).expect("checked")))
            }
            Letter('x') if shift_alt => Ok(Effect::Popover(Popover::SystemText)),
            Symbol(';') if plain => Ok(Effect::Popover(Popover::Tuplet)),
            Symbol(':' | ';') if shift => {
                self.dorico.tuplet_run = None;
                Ok(Effect::State)
            }
            Symbol(':') if plain => {
                self.dorico.tuplet_run = None;
                Ok(Effect::State)
            }
            // ---- Durations and rests
            Digit(d @ 1..=9) if plain => {
                let twice = last_digit
                    .is_some_and(|(last, when): (u8, Instant)| last == d && when.elapsed() < TWICE);
                if twice {
                    return self.toggle_dot(doc);
                }
                self.dorico.last_digit = Some((d, Instant::now()));
                self.dorico_duration(doc, duration(d))
            }
            Symbol('.') if plain => self.toggle_dot(doc),
            Symbol('.') if alt => self.cycle_dots(doc),
            Symbol(',') if plain => {
                self.dorico.rest_mode = !self.dorico.rest_mode;
                Ok(Effect::State)
            }
            Letter('y') if plain && self.active && self.dorico.rest_mode => self.type_rest(doc),
            Letter('o') if plain => Ok(self.toggle_force_duration(doc)),
            // ---- Accidentals for the next note
            Symbol('-') if plain => self.accidental(doc, -1),
            Symbol('=') if plain => self.accidental(doc, 1),
            Digit(0) if plain => self.accidental(doc, 0),
            // ---- Notes
            Letter(c @ 'a'..='g') if plain && self.active => self.dorico_letter(doc, c, 0),
            Letter(c @ 'a'..='g') if shift_alt => self.dorico_letter(doc, c, 1),
            Letter(c @ 'a'..='g') if command_alt => self.dorico_letter(doc, c, -1),
            // ---- Ways of typing
            Letter('q') if plain => Ok(self.toggle_chord_mode(doc.score())),
            Letter('k') if plain => Ok(self.toggle_pitch_first()),
            Letter('l') if plain => self.toggle_reinput(doc),
            Letter('i') if plain => {
                self.mode = match self.mode {
                    EntryMode::Overwrite => EntryMode::Insert,
                    EntryMode::Insert => EntryMode::Overwrite,
                };
                Ok(Effect::State)
            }
            Letter('i') if alt => Ok(self.cycle_insert_scope()),
            Letter('i') if shift_alt => Ok(self.toggle_insert_stop()),
            Symbol('/') if plain && self.active => {
                let kind = self.dorico.grace_kind;
                self.toggle_grace(doc, kind)
            }
            Symbol('/') if alt => {
                self.dorico.grace_kind = match self.dorico.grace_kind {
                    Grace::Acciaccatura => Grace::Appoggiatura,
                    _ => Grace::Acciaccatura,
                };
                self.next.grace = self.next.grace.map(|_| self.dorico.grace_kind);
                Ok(Effect::State)
            }
            Letter('v') if plain && self.active => Ok(self.next_voice(doc.score())),
            Letter('v') if shift && self.active => Ok(self.new_voice(doc.score(), false)),
            Letter('v') if shift_alt && self.active => Ok(self.new_voice(doc.score(), true)),
            // ---- The note just typed, or the selection
            Letter('t') if plain => self.tie(doc),
            Letter('s') if plain => self.start_line(doc, LineKind::Slur),
            Letter('s') if shift => self.stop_lines(doc, true),
            Backspace | Delete if plain => self.delete(doc),
            Letter('r') if plain => self.repeat(doc),
            Letter('f') if plain => self.flip(doc),
            Letter('n') if alt => self.move_staff(doc, true),
            Letter('m') if alt => self.move_staff(doc, false),
            Letter('u') if alt => self.split_notes(doc),
            Symbol('=') if alt => self.edit_selected_pitches(doc, |p, _| respell_to(p, 1)),
            Symbol('-') if alt => self.edit_selected_pitches(doc, |p, _| respell_to(p, -1)),
            Symbol('[') if alt => Ok(self.change_grid(false)),
            Symbol(']') if alt => Ok(self.change_grid(true)),
            // ---- Alt with the arrows changes the selection
            Up | Down if m.alt => {
                let sign = if key.code == Up { 1 } else { -1 };
                match (m.command, m.shift) {
                    (false, false) => self.move_pitch(doc, sign, false),
                    (false, true) => self.move_pitch(doc, sign, true),
                    (true, false) => self.move_pitch(doc, 7 * sign, false),
                    (true, true) => Ok(Effect::Unhandled),
                }
            }
            Left | Right if m.alt => {
                let later = key.code == Right;
                let grid = if later {
                    self.dorico.grid
                } else {
                    Fraction::ZERO - self.dorico.grid
                };
                match (m.command, m.shift) {
                    (_, false) => self.move_in_time(doc, grid),
                    (false, true) => self.lengthen(doc, Fraction::new(1, 1), grid),
                    (true, true) => {
                        let times = if later {
                            Fraction::new(2, 1)
                        } else {
                            Fraction::new(1, 2)
                        };
                        self.lengthen(doc, times, Fraction::ZERO)
                    }
                }
            }
            // ---- Moving the caret
            Space if plain && self.active => Ok(self.advance(doc.score())),
            Left | Right if self.active && !m.shift => {
                Ok(self.step_caret(doc.score(), key.code == Right, m.command))
            }
            Up | Down if self.active && !m.shift => {
                Ok(self.step_staff(doc.score(), key.code == Up, m.command))
            }
            // A caret across several staves is in the backlog.
            Up | Down if self.active && bare => Ok(Effect::State),
            Left | Right if self.active => Ok(Effect::State),
            // ---- Moving the selection
            Tab if bare => self.cycle(doc, !m.shift),
            Left | Right if m.shift => self.extend(doc, key.code == Right, m.command),
            Left | Right => {
                self.cursor.range = None;
                self.step_selection(doc, key.code == Right, m.command)
            }
            Up | Down if shift => self.extend_staff(doc, key.code == Up),
            Up | Down if plain => self.chord_or_staff(doc, key.code == Up),
            Up | Down if command => self.outer_staff(doc, key.code == Up),
            Letter('a') if m.command && m.shift && !m.alt => self.select_more(doc),
            Letter('d') if command => {
                self.cursor.clear_selection();
                Ok(Effect::State)
            }
            _ => Ok(Effect::Unhandled),
        }
    }

    /// The keys that work differently on a tab staff: numbers type frets, `=`
    /// and `-` change the duration, and Up and Down go through the strings
    /// before they leave the staff.
    pub(super) fn dorico_tab(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
        tab: &TabCaret,
        last: Option<&tab::Digit>,
    ) -> Option<Result<Effect, EditError>> {
        use KeyCode::*;
        if key.mods != Mods::default() {
            return None;
        }
        match key.code {
            Digit(d) | Pad(PadKey::Digit(d)) => Some(self.type_fret(doc, tab, d, last)),
            Symbol(c @ ('=' | '-')) => Some(self.step_duration(doc, c == '=')),
            Letter(c @ 'a'..='g') if self.active => Some(self.tab_letter(doc, tab, c)),
            Up | Down if self.active => self
                .step_string(doc.score(), tab, key.code == Up)
                .then_some(Ok(Effect::State)),
            _ => None,
        }
    }

    /// The keys that work differently on a percussion staff during input: Up
    /// and Down go through the drums before they leave the staff, and Y types
    /// the chosen one.
    pub(super) fn dorico_drums(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
    ) -> Option<Result<Effect, EditError>> {
        use KeyCode::*;
        let drum = self.drum(doc.score())?;
        if key.mods != Mods::default() || !self.active {
            return None;
        }
        match key.code {
            Letter('y') if !self.dorico.rest_mode => Some(self.type_drum(doc, &drum)),
            Up | Down => self
                .step_drum(doc.score(), key.code == Up)
                .then_some(Ok(Effect::State)),
            _ => None,
        }
    }

    /// Shift+N and Return: note input on or off, starting at the selection.
    fn toggle_input(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        if self.active {
            return self.escape(doc);
        }
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Status("Select a note or a bar first".into()));
        };
        self.start(Caret {
            loc,
            at,
            pitch: None,
        });
        Ok(Effect::State)
    }

    /// Chord mode on or off.
    pub(super) fn toggle_chord_mode(&mut self, score: &Score) -> Effect {
        self.dorico.chord_mode = !self.dorico.chord_mode;
        self.leave_chord(score);
        Effect::State
    }

    /// Pitch before duration on or off.
    pub(super) fn toggle_pitch_first(&mut self) -> Effect {
        self.dorico.pitch_first = !self.dorico.pitch_first;
        self.dorico.waiting.clear();
        Effect::State
    }

    // ---- Typing ----

    /// A duration key: with pitch before duration on it writes the pitches
    /// waiting, otherwise it chooses the next note's value.
    fn dorico_duration(&mut self, doc: &mut Document, dur: Fraction) -> Result<Effect, EditError> {
        if !self.active || !self.dorico.pitch_first {
            return self.set_duration(doc, dur);
        }
        self.next.duration = dur;
        self.next.dots = 0;
        if self.dorico.rest_mode {
            return self.type_rest(doc);
        }
        let waiting = std::mem::take(&mut self.dorico.waiting);
        if waiting.is_empty() {
            return Ok(Effect::State);
        }
        self.place_chord(doc, waiting)
    }

    /// A to G. `octave` is 1 for the note above the last one, -1 for the one
    /// below, and 0 for the nearest.
    fn dorico_letter(
        &mut self,
        doc: &mut Document,
        letter: char,
        octave: i8,
    ) -> Result<Effect, EditError> {
        let Some(caret) = self.cursor.caret.clone().filter(|_| self.active) else {
            return Ok(Effect::Unhandled);
        };
        if self.dorico.rest_mode {
            return self.type_rest(doc);
        }
        self.next.octave = octave;
        if self.kit(doc.score()).is_some() {
            return self.drum_letter(doc, letter);
        }
        if self.reinput {
            return self.reinput_letter(doc, letter);
        }
        if self.next.grace.is_some() || !(self.dorico.chord_mode || self.dorico.pitch_first) {
            return self.type_letter(doc, letter);
        }
        // The notes this one joins: those waiting for a duration, or the
        // chord being typed at the caret.
        let score = doc.score();
        let joins: Vec<Pitch> = if self.dorico.pitch_first {
            if self.dorico.chord_mode {
                self.dorico.waiting.clone()
            } else {
                Vec::new()
            }
        } else {
            self.chord_here(score)
                .and_then(|(s, e)| event_ref(score, &s, &e).ok())
                .map(|e| {
                    e.pitches()
                        .map(|p| self.to_shown(score, &caret.loc, caret.at, p))
                        .collect()
                })
                .unwrap_or_default()
        };
        let edge = if octave < 0 {
            joins.first()
        } else {
            joins.last()
        };
        if let Some(edge) = edge {
            // Chords are built upwards, or downwards from the lowest note.
            self.next.last = Some(*edge);
            if octave == 0 {
                self.next.octave = 1;
            }
        }
        let pitch = self.letter_pitch(score, &caret, letter)?;
        if self.dorico.pitch_first {
            self.next.last = Some(pitch);
            if !self.dorico.chord_mode {
                self.dorico.waiting.clear();
            }
            self.dorico.waiting.push(pitch);
            self.dorico.waiting.sort_by_key(|p| p.midi());
            return Ok(Effect::State);
        }
        if let Some((section, event)) = self.chord_here(score) {
            let stored = self.to_stored(score, &caret.loc, caret.at, pitch);
            let events = self.pieces_of(score, &section, &event);
            let out = doc.apply(Command::AddPitches {
                section,
                events,
                pitches: vec![stored],
            })?;
            self.next.last = Some(pitch);
            return Ok(Effect::Edited(out));
        }
        // The caret waits at the chord until Space moves it on.
        let effect = self.place_pitch(doc, pitch)?;
        if let Some(event) = self.cursor.selected.clone() {
            self.dorico.chord_at = Some((event, caret.at));
        }
        if let Some(c) = &mut self.cursor.caret {
            c.at = caret.at;
        }
        Ok(effect)
    }

    /// The chord being typed in chord mode, when the caret is still at it.
    pub(super) fn chord_here(&self, score: &Score) -> Option<(String, String)> {
        let (event, at) = self.dorico.chord_at.as_ref()?;
        let caret = self.cursor.caret.as_ref()?;
        let (loc, _) = locate(score, &event.0, &event.1).ok()?;
        (self.dorico.chord_mode && caret.at == *at && caret.loc == loc).then(|| event.clone())
    }

    /// Chord mode ended: the caret moves past the chord it was at.
    fn leave_chord(&mut self, score: &Score) {
        let Some((event, at)) = self.dorico.chord_at.take() else {
            return;
        };
        if let Some(c) = &mut self.cursor.caret
            && c.at == at
            && let Ok(e) = event_ref(score, &event.0, &event.1)
        {
            c.at = e.at + e.dur;
        }
    }

    /// Articulation keys: latched for the next notes during input, else on
    /// the selection.
    pub(super) fn latch_articulations(
        &mut self,
        doc: &mut Document,
        marks: &[Articulation],
    ) -> Result<Effect, EditError> {
        if !self.active {
            return self.articulations(doc, marks);
        }
        let all = marks
            .iter()
            .all(|a| self.next.sticky_articulations.contains(a));
        self.next
            .sticky_articulations
            .retain(|a| !marks.contains(a));
        if !all {
            self.next.sticky_articulations.extend(marks);
        }
        Ok(Effect::State)
    }

    /// Alt+.: one dot, two, three, four, none.
    fn cycle_dots(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let dots = (self.next.dots + 1) % 5;
        let selected = self.cursor.selected.clone().filter(|_| !self.active);
        let Some((section, event)) = selected else {
            self.next.dots = dots;
            return Ok(Effect::State);
        };
        let dur = event_ref(doc.score(), &section, &event)?.dur;
        let Some((base, now)) = base_value(dur) else {
            return Ok(Effect::Status("This note's value can't take dots".into()));
        };
        self.next.duration = base;
        self.next.dots = (now + 1) % 5;
        let dur = self.value();
        self.apply_length(doc, dur)
    }

    fn cycle_insert_scope(&mut self) -> Effect {
        let (scope, what) = match self.dorico.insert_scope {
            InsertScope::Voice => (InsertScope::Staff, "the staff"),
            InsertScope::Staff => (InsertScope::All, "all staves"),
            InsertScope::All => (InsertScope::Voice, "the voice"),
        };
        self.dorico.insert_scope = scope;
        Effect::Status(format!("Insert mode moves {what}"))
    }

    fn toggle_insert_stop(&mut self) -> Effect {
        let Some(c) = self.cursor.caret.as_ref().filter(|_| self.active) else {
            return Effect::Status("Put the caret where Insert mode should stop".into());
        };
        let here = (c.loc.section.clone(), c.at);
        if self.dorico.insert_stop.as_ref() == Some(&here) {
            self.dorico.insert_stop = None;
            return Effect::Status("Insert mode moves everything after the caret".into());
        }
        self.dorico.insert_stop = Some(here);
        Effect::Status("Insert mode stops here".into())
    }

    fn change_grid(&mut self, coarser: bool) -> Effect {
        let i = GRID
            .iter()
            .position(|d| Fraction::new(1, *d) == self.dorico.grid)
            .unwrap_or(3);
        let i = if coarser {
            (i + 1).min(GRID.len() - 1)
        } else {
            i.saturating_sub(1)
        };
        self.dorico.grid = Fraction::new(1, GRID[i]);
        Effect::State
    }

    // ---- Voices ----

    /// Voices with music on the caret's staff, and the caret's own.
    fn voices_here(&self, score: &Score) -> Vec<usize> {
        let Some(c) = &self.cursor.caret else {
            return Vec::new();
        };
        let content = score
            .sections
            .get(&c.loc.section)
            .and_then(|s| s.staves.get(&c.loc.staff));
        (0..4)
            .filter(|v| {
                *v == 0
                    || *v == c.loc.voice
                    || content
                        .and_then(|x| x.voices.get(*v))
                        .is_some_and(|x| !x.is_empty())
            })
            .collect()
    }

    fn next_voice(&mut self, score: &Score) -> Effect {
        let voices = self.voices_here(score);
        if let Some(c) = &mut self.cursor.caret {
            let i = voices.iter().position(|v| *v == c.loc.voice).unwrap_or(0);
            c.loc.voice = voices[(i + 1) % voices.len()];
        }
        self.dorico.chord_at = None;
        Effect::State
    }

    fn new_voice(&mut self, score: &Score, slash: bool) -> Effect {
        let used = self.voices_here(score);
        let Some(voice) = (0..4).find(|v| !used.contains(v)) else {
            return Effect::Status("A staff has four voices".into());
        };
        if let Some(c) = &mut self.cursor.caret {
            c.loc.voice = voice;
            self.dorico.slash_voice = slash.then(|| c.loc.clone());
        }
        self.dorico.chord_at = None;
        Effect::State
    }

    // ---- The caret ----

    /// The note before the caret is the one Backspace, T and Alt with the
    /// arrows act on.
    fn select_before_caret(&mut self, score: &Score) {
        self.dorico.chord_at = None;
        self.dorico.waiting.clear();
        self.next.last = None;
        self.cursor.selected = self.cursor.caret.as_ref().and_then(|c| {
            let voice = score
                .sections
                .get(&c.loc.section)?
                .staves
                .get(&c.loc.staff)?
                .voices
                .get(c.loc.voice)?;
            let e = voice
                .iter()
                .find(|e| e.grace.is_none() && !e.notes.is_empty() && e.at + e.dur == c.at)?;
            Some((c.loc.section.clone(), e.id.clone()))
        });
    }

    /// Space: moves on by the chosen duration and writes nothing.
    fn advance(&mut self, score: &Score) -> Effect {
        if let Some(caret) = self.cursor.caret.clone() {
            let by = self.entry_value(score, &caret);
            self.dorico.chord_at = None;
            self.dorico.waiting.clear();
            if let Some(c) = &mut self.cursor.caret {
                c.at = c.at + by;
            }
        }
        Effect::State
    }

    /// Left and Right: the next line of the grid or note, whichever is
    /// nearer; with Ctrl or Cmd, the next bar.
    fn step_caret(&mut self, score: &Score, forward: bool, by_bar: bool) -> Effect {
        let Some(c) = self.cursor.caret.clone() else {
            return Effect::Unhandled;
        };
        let Some(s) = score.sections.get(&c.loc.section) else {
            return Effect::Unhandled;
        };
        let back = c.at - Fraction::new(1, 1024);
        let (start, end) = if forward || c.at.is_zero() {
            edit::bar_at(s, c.at)
        } else {
            edit::bar_at(s, back)
        };
        let mut stops = vec![start, end];
        if !by_bar {
            let mut x = start;
            while x < end {
                stops.push(x);
                x = x + self.dorico.grid;
            }
            let voice = s
                .staves
                .get(&c.loc.staff)
                .and_then(|x| x.voices.get(c.loc.voice));
            stops.extend(
                voice
                    .into_iter()
                    .flatten()
                    .filter(|e| e.grace.is_none())
                    .map(|e| e.at),
            );
        }
        let to = if forward {
            stops.into_iter().filter(|x| *x > c.at).min()
        } else {
            stops.into_iter().filter(|x| *x < c.at).max()
        };
        if let (Some(to), Some(c)) = (to, &mut self.cursor.caret) {
            c.at = to;
        }
        self.select_before_caret(score);
        Effect::State
    }

    /// Up and Down: the staff above or below; with Ctrl or Cmd, the top or
    /// bottom one.
    fn step_staff(&mut self, score: &Score, up: bool, outer: bool) -> Effect {
        let staves = tab::shown_staves(score);
        if self.cursor.caret.is_none() {
            return Effect::Unhandled;
        }
        let i = self.staff_index(score, &staves);
        let last = staves.len().saturating_sub(1);
        let to = match (up, outer) {
            (true, true) => 0,
            (true, false) => i.saturating_sub(1),
            (false, true) => last,
            (false, false) => (i + 1).min(last),
        };
        if to != i {
            let staff = self.enter_staff(score, &staves[to], None);
            if let Some(c) = &mut self.cursor.caret {
                c.loc.staff = staff;
                c.loc.voice = 0;
                c.pitch = None;
            }
            self.select_before_caret(score);
        }
        Effect::State
    }

    // ---- Selecting ----

    /// Ctrl+Up and Down: the note at this place on the top or bottom staff.
    fn outer_staff(&mut self, doc: &mut Document, up: bool) -> Result<Effect, EditError> {
        for _ in 0..music_staves(doc.score()).len() * 8 {
            let before = (self.cursor.selected.clone(), self.cursor.chord_note.clone());
            self.chord_or_staff(doc, up)?;
            if before == (self.cursor.selected.clone(), self.cursor.chord_note.clone()) {
                break;
            }
        }
        Ok(Effect::State)
    }

    /// Ctrl+Shift+A: the bar, then the staff, then every staff.
    fn select_more(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((r, _)) = self.range_or_selection(score) else {
            return Ok(Effect::Unhandled);
        };
        let Some(s) = score.sections.get(&r.section) else {
            return Ok(Effect::Unhandled);
        };
        let end = crate::bars::section_length(s);
        let (from, bar_end) = edit::bar_at(s, r.from);
        let bar = Range {
            from,
            to: bar_end.max(r.to).min(end),
            ..r.clone()
        };
        let whole = Range {
            from: Fraction::ZERO,
            to: end,
            ..r.clone()
        };
        self.cursor.range = Some(
            if self.cursor.range.is_none() || (r != bar && r.to < bar.to) {
                bar
            } else if r != whole {
                whole
            } else {
                Range {
                    staves: music_staves(score),
                    ..whole
                }
            },
        );
        Ok(Effect::State)
    }

    // ---- Changing the selection in time ----

    fn move_in_time(&mut self, doc: &mut Document, by: Fraction) -> Result<Effect, EditError> {
        let Some((section, events)) = self.chosen(doc.score()) else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let out = doc.apply(Command::MoveInTime {
            section,
            events,
            by,
        })?;
        if let Some(r) = &mut self.cursor.range {
            r.from = r.from + by;
            r.to = r.to + by;
        }
        self.caret_to_selection(doc.score());
        Ok(Effect::Edited(out))
    }

    fn lengthen(
        &mut self,
        doc: &mut Document,
        times: Fraction,
        plus: Fraction,
    ) -> Result<Effect, EditError> {
        let Some((section, events)) = self.chosen(doc.score()) else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let out = doc.apply(Command::Lengthen {
            section,
            events,
            times,
            plus,
        })?;
        self.caret_to_selection(doc.score());
        Ok(Effect::Edited(out))
    }

    /// After a change in time: the caret goes to the end of the note typed
    /// last during input, or stays with the selection outside it.
    fn caret_to_selection(&mut self, score: &Score) {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return;
        };
        let end = self
            .pieces_of(score, &section, &event)
            .last()
            .and_then(|id| event_ref(score, &section, id).ok())
            .map(|e| e.at + e.dur);
        if let (Ok((loc, at)), Some(end), Some(c)) =
            (locate(score, &section, &event), end, &mut self.cursor.caret)
        {
            c.at = if self.active { end } else { at };
            c.loc = loc;
        }
    }

    /// Alt+U: cuts the note the caret is in, or the selection by the grid.
    fn split_notes(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let score = doc.score();
        let caret = self.cursor.caret.as_ref().filter(|_| self.active);
        let (section, events, at) = if let Some(c) = caret {
            let inside = score
                .sections
                .get(&c.loc.section)
                .and_then(|s| s.staves.get(&c.loc.staff))
                .and_then(|x| x.voices.get(c.loc.voice))
                .into_iter()
                .flatten()
                .filter(|e| e.grace.is_none() && !e.notes.is_empty())
                .filter(|e| e.at < c.at && e.at + e.dur >= c.at)
                .map(|e| e.id.clone())
                .collect();
            (c.loc.section.clone(), inside, Some(c.at))
        } else if let Some((section, events)) = self.chosen(score) {
            (section, events, None)
        } else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        if at.is_some() && events.is_empty() {
            return Ok(Effect::Status("Put the caret inside a note".into()));
        }
        let grid = self.dorico.grid;
        let out = doc.apply(Command::Split {
            section,
            events,
            at,
            grid,
        })?;
        Ok(Effect::Edited(out))
    }
}

/// The popover Shift with a letter opens.
fn popover(letter: char) -> Option<Popover> {
    Some(match letter {
        'd' => Popover::Dynamics,
        'k' => Popover::Key,
        'm' => Popover::Time,
        't' => Popover::Tempo,
        'c' => Popover::Clef,
        'b' => Popover::Bars,
        'o' => Popover::Ornaments,
        'p' => Popover::Techniques,
        'h' => Popover::Holds,
        'x' => Popover::StaffText,
        'l' => Popover::Lyrics,
        'q' => Popover::Chords,
        'a' => Popover::RehearsalMark,
        'i' => Popover::NoteTools,
        'f' => Popover::Fingerings,
        'r' => Popover::Tremolos,
        'u' => Popover::Cue,
        _ => return None,
    })
}

/// The articulations a key adds. Shift with a key arrives as the character
/// it types on some keyboards and as the plain key on others.
fn articulations(key: KeyPress) -> Option<&'static [Articulation]> {
    use KeyCode::{Digit, Symbol};
    let shift = key.mods.shift;
    Some(match key.code {
        Symbol('}') => &[Articulation::Staccatissimo],
        Symbol(']') if shift => &[Articulation::Staccatissimo],
        Symbol('~' | '|') => &[Articulation::Tenuto, Articulation::Staccato],
        Symbol('`' | '\\') if shift => &[Articulation::Tenuto, Articulation::Staccato],
        Symbol('#') => &[Articulation::Tenuto],
        Digit(3) if shift => &[Articulation::Tenuto],
        Symbol('\\') => &[Articulation::Tenuto],
        Symbol('{') => &[Articulation::Stress],
        Symbol('[') if shift => &[Articulation::Stress],
        Symbol('@' | '"') => &[Articulation::Unstress],
        Digit(2) if shift => &[Articulation::Unstress],
        Symbol('\'') if shift => &[Articulation::Unstress],
        Symbol('[') if !shift => &[Articulation::Accent],
        Symbol(']') => &[Articulation::Staccato],
        Symbol('\'') if !shift => &[Articulation::Marcato],
        _ => return None,
    })
}

/// The same sound spelled with the letter above or below, when a double
/// sharp or flat can reach it.
fn respell_to(p: Pitch, by: i32) -> Pitch {
    let natural = Pitch::from_diatonic_index(p.diatonic_index() + by);
    let alter = p.midi() - natural.midi();
    if alter.abs() > 2 {
        return p;
    }
    Pitch {
        alter: alter as i8,
        ..natural
    }
}
