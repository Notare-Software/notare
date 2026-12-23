//! Accidentals while typing and on a selected note: how a letter reads
//! without a mark, and the mark a note shows.

use notare_model::{AccidentalDisplay, Event, Fraction, Pitch, Score, key_alter};

use super::{Effect, NoteInput, event_ref, locate};
use crate::edit::{self, Command, Document, EditError, EntryMode, Loc};

/// A selected note and its accidental.
struct Mark {
    /// Index in the chord.
    note: usize,
    /// As written.
    pitch: Pitch,
    /// The accidental it shows.
    shows: Option<i8>,
    /// How it reads without one.
    plain: i8,
}

impl NoteInput {
    /// The alteration a note has at a place when it shows no accidental: that
    /// of the last note on its line or space in the bar, on any voice of the
    /// staff, else the key signature's. As written, not as it sounds.
    pub fn unmarked_alter(&self, score: &Score, loc: &Loc, at: Fraction, pitch: Pitch) -> i8 {
        self.alter_before(score, loc, at, pitch, None)
    }

    /// [`NoteInput::unmarked_alter`] for a new note, or for an event that is
    /// there: a grace note only counts the grace notes before it.
    fn alter_before(
        &self,
        score: &Score,
        loc: &Loc,
        at: Fraction,
        pitch: Pitch,
        event: Option<&str>,
    ) -> i8 {
        let Some(section) = score.sections.get(&loc.section) else {
            return 0;
        };
        let start = edit::bar_at(section, at).0;
        section
            .staves
            .get(&loc.staff)
            .into_iter()
            .flat_map(|c| &c.voices)
            // An event and its grace notes are stored in the order they play.
            .flat_map(|v| v.iter().take_while(|e| Some(e.id.as_str()) != event))
            .filter(|e| !e.slash && e.at >= start)
            .filter(|e| e.at < at || (e.at == at && e.grace.is_some()))
            // The player of another instrument has not seen those before it.
            .filter(|e| self.shown(score, loc, e.at) == self.shown(score, loc, at))
            .flat_map(|e| e.pitches().map(move |p| (e, p)))
            .map(|(e, p)| (e, self.to_shown(score, loc, e.at, p)))
            .filter(|(_, p)| p.step == pitch.step && p.octave == pitch.octave)
            // Grace notes come before the note at their place.
            .max_by_key(|(e, _)| (e.at, e.grace.is_none()))
            .map_or_else(
                || key_alter(self.shown_key(score, loc, at), pitch.step),
                |(_, p)| p.alter,
            )
    }

    /// Gives a letter the alteration it reads as without an accidental.
    pub(super) fn unmarked(&self, score: &Score, loc: &Loc, at: Fraction, pitch: Pitch) -> Pitch {
        Pitch {
            alter: self.unmarked_alter(score, loc, at, pitch),
            ..pitch
        }
    }

    /// A note about to be written, as written: with the accidental chosen for
    /// it, which is used up. Without one, the note it takes the place of on
    /// the same line or space keeps its accidental, and any other reads as it
    /// does without a mark.
    pub fn spell(&mut self, score: &Score, loc: &Loc, at: Fraction, pitch: Pitch) -> Pitch {
        self.spelled(score, loc, at, pitch, false)
    }

    /// [`NoteInput::spell`] for a typed letter, which also keeps the
    /// accidental of the same letter in another octave.
    pub(super) fn spell_letter(
        &mut self,
        score: &Score,
        loc: &Loc,
        at: Fraction,
        pitch: Pitch,
    ) -> Pitch {
        self.spelled(score, loc, at, pitch, true)
    }

    fn spelled(
        &mut self,
        score: &Score,
        loc: &Loc,
        at: Fraction,
        pitch: Pitch,
        any_octave: bool,
    ) -> Pitch {
        let off = std::mem::take(&mut self.next.accidental_off);
        if let Some(alter) = self.next.accidental.take() {
            return Pitch { alter, ..pitch };
        }
        // A grace note, a chord's next note and an inserted note don't take
        // another's place.
        let adds = self.active
            && !self.reinput
            && (self.next.grace.is_some()
                || self.mode == EntryMode::Insert
                || self.chord_here(score).is_some());
        let replaced = if off || adds {
            None
        } else {
            self.event_at(score, loc, at)
        };
        let same = |any_octave: bool| {
            replaced?
                .pitches()
                .map(|p| self.to_shown(score, loc, at, p))
                .find(|p| p.step == pitch.step && (any_octave || p.octave == pitch.octave))
        };
        match same(false).or_else(|| same(any_octave)) {
            Some(p) => Pitch {
                alter: p.alter,
                ..pitch
            },
            None => self.unmarked(score, loc, at, pitch),
        }
    }

    /// The note, chord or stored rest that starts at a place.
    pub(super) fn event_at<'a>(
        &self,
        score: &'a Score,
        loc: &Loc,
        at: Fraction,
    ) -> Option<&'a Event> {
        let content = score.sections.get(&loc.section)?.staves.get(&loc.staff)?;
        let voice = content.voices.get(loc.voice)?;
        voice
            .iter()
            .find(|e| e.grace.is_none() && !e.slash && e.at == at)
    }

    /// The selected notes. One note of a chord if one is chosen.
    fn selected_marks(&self, score: &Score) -> Result<Vec<Mark>, EditError> {
        match &self.cursor.selected {
            Some((section, event)) => self.marks(score, section, event),
            None => Ok(Vec::new()),
        }
    }

    fn marks(&self, score: &Score, section: &str, event: &str) -> Result<Vec<Mark>, EditError> {
        let (loc, at) = locate(score, section, event)?;
        let Ok(e) = event_ref(score, section, event) else {
            // A rest that only fills a gap.
            return Ok(Vec::new());
        };
        if e.slash {
            return Ok(Vec::new());
        }
        let voice = &score.sections[section].staves[&loc.staff].voices[loc.voice];
        let before = voice
            .iter()
            .find(|x| e.grace.is_none() && x.grace.is_none() && x.at + x.dur == at);
        let only = self
            .cursor
            .chord_note
            .as_ref()
            .filter(|(id, i)| id == event && *i < e.notes.len())
            .map(|(_, i)| *i);
        let marks = e.notes.iter().enumerate();
        Ok(marks
            .filter(|(i, _)| only.is_none_or(|o| o == *i))
            .filter_map(|(i, n)| Some((i, n, n.pitch()?)))
            .map(|(i, n, p)| {
                let p = self.to_shown(score, &loc, at, p);
                let plain = self.alter_before(score, &loc, at, p, Some(event));
                let tied =
                    before.is_some_and(|b| b.notes.iter().any(|m| m.tie && m.sounds_like(n)));
                let shows = match n.accidental.unwrap_or_default() {
                    AccidentalDisplay::Hide => false,
                    AccidentalDisplay::Show | AccidentalDisplay::Courtesy => true,
                    AccidentalDisplay::Auto | AccidentalDisplay::Other(_) => {
                        !tied && p.alter != plain
                    }
                };
                Mark {
                    note: i,
                    pitch: p,
                    shows: shows.then_some(p.alter),
                    plain,
                }
            })
            .collect())
    }

    /// True when the selected note shows this accidental, or a note of the
    /// selected chord does. During note input, true when it is chosen for the
    /// next note or, with none chosen, when the note at the caret shows it.
    pub fn shows_accidental(&self, score: &Score, alter: i8) -> bool {
        if self.active {
            return match self.next.accidental {
                Some(chosen) => chosen == alter,
                None => self.caret_shows(score, alter),
            };
        }
        self.cursor.range.is_none()
            && self
                .selected_marks(score)
                .is_ok_and(|marks| marks.iter().any(|m| m.shows == Some(alter)))
    }

    /// Whether the note at the caret shows this accidental, which typing its
    /// letter again keeps. Finale's buttons change the note just typed, so
    /// there they don't follow the caret.
    fn caret_shows(&self, score: &Score, alter: i8) -> bool {
        if self.next.accidental_off || !self.prefs.profile.marks_next_note() {
            return false;
        }
        self.cursor.caret.as_ref().is_some_and(|c| {
            self.event_at(score, &c.loc, c.at)
                .and_then(|e| self.marks(score, &c.loc.section, &e.id).ok())
                .is_some_and(|marks| marks.iter().any(|m| m.shows == Some(alter)))
        })
    }

    /// An accidental on the Keypad. On a selected note outside note input it
    /// puts the accidental there, or takes it off when the note shows it.
    pub(super) fn keypad_accidental(
        &mut self,
        doc: &mut Document,
        alter: i8,
    ) -> Result<Effect, EditError> {
        if self.active && self.next.accidental.is_none() && self.caret_shows(doc.score(), alter) {
            self.next.accidental_off = true;
            return Ok(Effect::State);
        }
        if self.active || self.cursor.range.is_some() {
            return self.accidental(doc, alter);
        }
        let Some((section, event)) = self.cursor.selected.clone() else {
            return self.accidental(doc, alter);
        };
        let marks = self.selected_marks(doc.score())?;
        if marks.is_empty() {
            return self.accidental(doc, alter);
        }
        let set = |note, display| Command::SetAccidental {
            section: section.clone(),
            event: event.clone(),
            note,
            display,
        };
        if marks.iter().any(|m| m.shows == Some(alter)) {
            // Taken off, a note is what it reads as without its mark.
            let off: Vec<_> = marks.iter().filter(|m| m.shows == Some(alter)).collect();
            if off.iter().all(|m| m.pitch.alter == m.plain) {
                // The mark was only a reminder.
                let commands = off.iter().map(|m| set(m.note, None)).collect::<Vec<_>>();
                let out = doc.apply_all("Accidental", commands)?;
                return Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()));
            }
            return self.edit_selected_pitches(doc, |p, _| {
                match off.iter().find(|m| m.pitch == p) {
                    Some(m) => Pitch {
                        alter: m.plain,
                        ..p
                    },
                    None => p,
                }
            });
        }
        if marks.iter().all(|m| m.pitch.alter == alter) {
            // It has the pitch already, from the key signature or earlier in
            // the bar: show the accidental as well.
            let show = Some(AccidentalDisplay::Show);
            let commands = marks.iter().map(|m| set(m.note, show)).collect::<Vec<_>>();
            let out = doc.apply_all("Accidental", commands)?;
            return Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()));
        }
        self.accidental(doc, alter)
    }
}
