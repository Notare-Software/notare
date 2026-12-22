//! Slurs, hairpins and ottavas, including lines that grow with each note
//! typed.

use super::*;

impl NoteInput {
    /// S, H and the line gallery. During input the line starts on the note
    /// just typed and grows with every note until a rest or the stop key.
    /// Otherwise it runs from the selected note to the next one, or over
    /// the selected passage.
    pub(super) fn start_line(
        &mut self,
        doc: &mut Document,
        kind: LineKind,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let (section, from, to, open) = if let Some(r) = self.cursor.range.clone() {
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
        } else if let Some((section, event)) = self.cursor.selected.clone() {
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
            kind: kind.as_str().to_owned(),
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

    pub(super) fn close_lines_where(
        &mut self,
        doc: &mut Document,
        which: impl Fn(&Line) -> bool,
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
            if !which(&line) {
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
    pub(super) fn stop_lines(
        &mut self,
        doc: &mut Document,
        slurs: bool,
    ) -> Result<Effect, EditError> {
        let before = doc.revision();
        self.close_lines_where(doc, |l| (l.kind() == Some(LineKind::Slur)) == slurs)?;
        if doc.revision() != before {
            return Ok(Effect::Edited(Outcome::default()));
        }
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
