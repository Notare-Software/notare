//! Accidentals while typing and on a selected note: how a letter reads
//! without a mark, and the mark a note shows.

use notare_model::{AccidentalDisplay, Fraction, Pitch, Score};

use super::{Effect, NoteInput, event_ref, key_alter, locate};
use crate::edit::{self, Command, Document, EditError, Loc};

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
            .flat_map(|e| e.notes.iter().map(move |n| (e, n)))
            .map(|(e, n)| (e, self.to_shown(score, &loc.staff, n.pitch)))
            .filter(|(_, p)| p.step == pitch.step && p.octave == pitch.octave)
            // Grace notes come before the note at their place.
            .max_by_key(|(e, _)| (e.at, e.grace.is_none()))
            .map_or_else(
                || key_alter(self.shown_key(score, section, &loc.staff, at), pitch.step),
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

    /// A letter about to be typed, as written: with the accidental chosen for
    /// it, which is used up, or as it reads without one.
    pub fn spell(&mut self, score: &Score, loc: &Loc, at: Fraction, pitch: Pitch) -> Pitch {
        match self.accidental.take() {
            Some(alter) => Pitch { alter, ..pitch },
            None => self.unmarked(score, loc, at, pitch),
        }
    }

    /// The selected notes. One note of a chord if one is chosen.
    fn selected_marks(&self, score: &Score) -> Result<Vec<Mark>, EditError> {
        let Some((section, event)) = &self.selected else {
            return Ok(Vec::new());
        };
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
            .chord_note
            .as_ref()
            .filter(|(id, i)| id == event && *i < e.notes.len())
            .map(|(_, i)| *i);
        let marks = e.notes.iter().enumerate();
        Ok(marks
            .filter(|(i, _)| only.is_none_or(|o| o == *i))
            .map(|(i, n)| {
                let p = self.to_shown(score, &loc.staff, n.pitch);
                let plain = self.alter_before(score, &loc, at, p, Some(event.as_str()));
                let tied =
                    before.is_some_and(|b| b.notes.iter().any(|m| m.tie && m.pitch == n.pitch));
                let shows = match n.accidental.unwrap_or_default() {
                    AccidentalDisplay::Hide => false,
                    AccidentalDisplay::Show | AccidentalDisplay::Courtesy => true,
                    AccidentalDisplay::Auto => !tied && p.alter != plain,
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
    /// next note.
    pub fn shows_accidental(&self, score: &Score, alter: i8) -> bool {
        if self.active {
            return self.accidental == Some(alter);
        }
        self.range.is_none()
            && self
                .selected_marks(score)
                .is_ok_and(|marks| marks.iter().any(|m| m.shows == Some(alter)))
    }

    /// An accidental on the Keypad. On a selected note outside note input it
    /// puts the accidental there, or takes it off when the note shows it.
    pub(super) fn keypad_accidental(
        &mut self,
        doc: &mut Document,
        alter: i8,
    ) -> Result<Effect, EditError> {
        if self.active || self.range.is_some() {
            return self.accidental(doc, alter);
        }
        let Some((section, event)) = self.selected.clone() else {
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
