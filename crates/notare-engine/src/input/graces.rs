//! Grace notes: before an existing note, and typed ahead of the note they
//! lead into.

use super::*;

impl NoteInput {
    pub(super) fn toggle_grace(
        &mut self,
        doc: &mut Document,
        kind: Grace,
    ) -> Result<Effect, EditError> {
        if !self.active {
            return self.grace_before(doc, kind);
        }
        self.next.grace = if self.next.grace == Some(kind) {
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
        self.next.last = Some(shown);
        self.grace_note(doc, caret, Note::new(pitch), kind)
    }

    /// Writes a stored note as a grace note at the caret.
    pub(super) fn grace_note(
        &mut self,
        doc: &mut Document,
        caret: &Caret,
        note: Note,
        kind: Grace,
    ) -> Result<Effect, EditError> {
        let target = doc
            .score()
            .sections
            .get(&caret.loc.section)
            .and_then(|s| s.staves.get(&caret.loc.staff))
            .and_then(|c| c.voices.get(caret.loc.voice))
            .and_then(|v| {
                // A rest is about to be written over: the note that takes its
                // place is the one the grace note leads into.
                v.iter()
                    .find(|e| e.grace.is_none() && e.at == caret.at && !e.notes.is_empty())
            })
            .map(|e| e.id.clone());
        let Some(event) = target else {
            self.next.pending_graces.push((note, kind));
            return Ok(Effect::State);
        };
        let out = doc.apply(Command::AddGrace {
            section: caret.loc.section.clone(),
            event,
            note,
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
        for (note, kind) in std::mem::take(&mut self.next.pending_graces) {
            doc.apply_amend(Command::AddGrace {
                section: section.to_owned(),
                event: event.to_owned(),
                note,
                dur: Fraction::new(1, 8),
                kind,
            })?;
        }
        Ok(())
    }

    pub(super) fn grace_before(
        &mut self,
        doc: &mut Document,
        kind: Grace,
    ) -> Result<Effect, EditError> {
        // A grace note goes before the selected note, a step above it.
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Status(
                "Select the note the grace note leads into".into(),
            ));
        };
        let score = doc.score();
        let (loc, at) = locate(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let Some(top) = e.notes.last() else {
            return Ok(Effect::Status("A grace note leads into a note".into()));
        };
        let note = match (top.pitch(), &top.drum) {
            // A flam: the drum itself.
            (None, Some(drum)) => Note::drum(drum),
            (None, None) => return Ok(Effect::Unhandled),
            (Some(top), _) => {
                let fifths = self.shown_key(score, &score.sections[&section], &loc.staff, at);
                let shown = diatonic_shift(self.to_shown(score, &loc.staff, top), 1, fifths);
                Note::new(self.to_stored(score, &loc.staff, shown))
            }
        };
        let out = doc.apply(Command::AddGrace {
            section,
            event,
            note,
            dur: Fraction::new(1, 8),
            kind,
        })?;
        if out.event.is_some() {
            self.cursor.selected = out.event.clone();
        }
        Ok(Effect::Edited(out))
    }

    /// Forgets grace notes waiting for the note they lead into (after Undo
    /// brings back the note they were made from).
    pub fn forget_graces(&mut self) {
        self.next.pending_graces.clear();
    }
}
