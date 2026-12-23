//! Tuplets: their ratios, starting one while typing, and sticky tuplets.

use super::*;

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

/// A tuplet ratio as typed: `5:4`, or `5` for the usual five in the time of
/// four.
pub fn parse_ratio(text: &str) -> Option<[u32; 2]> {
    let (actual, normal) = match text.split_once(':') {
        Some((a, b)) => (a.trim().parse().ok()?, Some(b.trim().parse().ok()?)),
        None => (text.trim().parse().ok()?, None),
    };
    if !(2..=64).contains(&actual) {
        return None;
    }
    let normal: u32 = normal.unwrap_or_else(|| tuplet_ratio(actual as u8)[1]);
    ((1..=64).contains(&normal) && normal != actual).then_some([actual, normal])
}

impl NoteInput {
    /// Turns sticky tuplets on or off.
    pub(super) fn toggle_sticky_tuplets(&mut self) -> Effect {
        self.next.sticky_tuplets = !self.next.sticky_tuplets;
        Effect::Status(
            if self.next.sticky_tuplets {
                "Sticky tuplets on: each tuplet starts the next"
            } else {
                "Sticky tuplets off"
            }
            .into(),
        )
    }

    /// Starts a tuplet: the note just typed becomes the first of a tuplet of
    /// its value, as with Sibelius's Ctrl+3 and Finale's 9. With no note just
    /// typed, a tuplet of the chosen value starts at the caret.
    pub(super) fn make_tuplet(
        &mut self,
        doc: &mut Document,
        ratio: [u32; 2],
    ) -> Result<Effect, EditError> {
        let Some(caret) = self.cursor.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        // The note just typed, ending at the caret.
        let just_typed = self.cursor.selected.clone().and_then(|(section, event)| {
            let e = event_ref(doc.score(), &section, &event).ok()?;
            // It may be written as tied pieces.
            let end = self
                .pieces_of(doc.score(), &section, &event)
                .last()
                .and_then(|id| event_ref(doc.score(), &section, id).ok())
                .map(|x| x.at + x.dur)?;
            (self.active && section == caret.loc.section && end == caret.at)
                .then(|| (e.at, end - e.at, e.notes.clone()))
        });
        let (at, unit, notes) = match just_typed {
            Some((at, dur, notes)) => (at, dur, notes),
            _ => (caret.at, self.value(), Vec::new()),
        };
        // Lines on the note (a slur being drawn) move to its first member.
        let old = self.cursor.selected.clone().filter(|_| !notes.is_empty());
        let lines: Vec<notare_model::Line> = old
            .as_ref()
            .and_then(|(section, id)| {
                let s = doc.score().sections.get(section)?;
                Some(
                    s.lines
                        .iter()
                        .filter(|l| l.from == *id || l.to == *id)
                        .cloned()
                        .collect(),
                )
            })
            .unwrap_or_default();
        let out = doc.apply(Command::PlaceTuplet {
            loc: caret.loc.clone(),
            at,
            unit,
            ratio,
        })?;
        self.next.last_ratio = Some(ratio);
        let mut next = at;
        if !notes.is_empty() {
            // Put the typed note back as the first member.
            let each = Fraction::new(
                unit.num() * i64::from(ratio[1]),
                unit.den() * i64::from(ratio[0]),
            );
            let (loc, mode) = (caret.loc.clone(), EntryMode::Overwrite);
            let drums: Vec<String> = notes.iter().filter_map(|n| n.drum.clone()).collect();
            let o = doc.apply_amend(if drums.is_empty() {
                Command::PlaceEvent {
                    loc,
                    at,
                    dur: each,
                    pitches: notes.iter().filter_map(Note::pitch).collect(),
                    mode,
                }
            } else {
                Command::PlaceDrums {
                    loc,
                    at,
                    dur: each,
                    drums,
                    mode,
                }
            })?;
            self.cursor.selected = o.event.clone();
            next = at + each;
            if let (Some((section, old)), Some((_, new))) = (&old, &o.event) {
                self.carry_lines(doc, section, old, new, lines)?;
            }
        }
        if let Some(c) = &mut self.cursor.caret {
            c.at = next;
        }
        Ok(Effect::Edited(out))
    }

    /// Puts back lines that ended on an event a command replaced, on the
    /// event that took its place, keeping open lines open.
    pub(super) fn carry_lines(
        &mut self,
        doc: &mut Document,
        section: &str,
        old: &str,
        new: &str,
        lines: Vec<notare_model::Line>,
    ) -> Result<(), EditError> {
        for l in lines {
            let still = doc
                .score()
                .sections
                .get(section)
                .is_some_and(|s| s.lines.iter().any(|x| x.id == l.id));
            if still {
                continue;
            }
            let swap = |id: &str| {
                if id == old {
                    new.to_owned()
                } else {
                    id.to_owned()
                }
            };
            let out = doc.apply_amend(Command::AddLine {
                section: section.to_owned(),
                kind: l.line_type.clone(),
                from: swap(&l.from),
                to: swap(&l.to),
            })?;
            if let Some(id) = out.id {
                for open in &mut self.open_lines {
                    if open.0 == section && open.1 == l.id {
                        open.1 = id.clone();
                    }
                }
            }
        }
        Ok(())
    }

    /// Starts a tuplet with the note just typed, or the selected note.
    pub(super) fn start_tuplet(
        &mut self,
        doc: &mut Document,
        ratio: [u32; 2],
    ) -> Result<Effect, EditError> {
        if !self.active {
            let Some((section, event)) = self.cursor.selected.clone() else {
                return Ok(Effect::Status(
                    "Select the note the tuplet starts on".into(),
                ));
            };
            let (loc, at) = locate(doc.score(), &section, &event)?;
            let dur = event_ref(doc.score(), &section, &event)?.dur;
            self.start(Caret {
                loc,
                at: at + dur,
                pitch: None,
            });
        }
        self.make_tuplet(doc, ratio)
    }

    /// A tuplet from its popover: `unit` is the note value typed after the
    /// ratio. In Dorico's key map every note typed after it goes into
    /// tuplets like it until they are ended; in the others the note just
    /// typed, or the selected one, starts it.
    pub(super) fn typed_tuplet(
        &mut self,
        doc: &mut Document,
        ratio: [u32; 2],
        unit: Option<Fraction>,
    ) -> Result<Effect, EditError> {
        if self.active && self.prefs.profile.latches() {
            self.dorico.tuplet_run = Some((ratio, unit));
            self.next.last_ratio = Some(ratio);
            return Ok(Effect::State);
        }
        if let Some(unit) = unit {
            self.change_unit(doc, unit)?;
        }
        self.start_tuplet(doc, ratio)
    }

    /// Gives the note a tuplet starts with the value it counts.
    fn change_unit(&mut self, doc: &mut Document, unit: Fraction) -> Result<(), EditError> {
        if self.cursor.selected.is_some() {
            self.change_duration(doc, unit)?;
        }
        if let Some((base, dots)) = base_value(unit) {
            self.next.duration = base;
            self.next.dots = dots;
        }
        Ok(())
    }

    /// With sticky tuplets on, starts a tuplet of the last kind at the caret
    /// when it is not already in one. True when it did.
    pub(super) fn sticky_tuplet(
        &mut self,
        doc: &mut Document,
        caret: &Caret,
    ) -> Result<bool, EditError> {
        let run = self.dorico.tuplet_run.filter(|_| self.active);
        let sticky = self
            .next
            .last_ratio
            .filter(|_| self.next.sticky_tuplets && self.active);
        let Some((ratio, unit)) = run.or(sticky.map(|r| (r, None))) else {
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
            unit: unit.unwrap_or_else(|| self.value()),
            ratio,
        })?;
        Ok(true)
    }
}
