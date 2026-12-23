//! The marks that go on a note or a chord: tremolos, arpeggio signs,
//! noteheads, ties that ring or curve the other way, stems and fingerings.
//! Keys and buttons turn them on and off; popovers write them.
//!
//! Noteheads, ties and fingerings belong to single notes, so with one note of
//! a chord chosen they go on that note only.

use notare_model::{
    ArpeggioKind, BeamMode, Event, Note, Notehead, Placement, StemDirection, TremoloKind,
};

use super::*;
use crate::edit::NoteChange;

/// A mark a key or button turns on, or off when every note it goes on has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteMark {
    /// This many tremolo strokes. On a tremolo between two notes it changes
    /// the strokes.
    Strokes(u8),
    /// A tremolo between the selected note and the next.
    TremoloWithNext,
    /// A buzz roll.
    Buzz,
    /// An arpeggio sign.
    Arpeggio(ArpeggioKind),
    /// A notehead shape. The usual one is never turned off.
    Head(Notehead),
    /// The notehead in brackets.
    Ghost,
    /// No stem.
    NoStem,
    /// A tie that leads to no note.
    LetRing,
    /// A beam override.
    Beam(BeamMode),
}

/// What a popover writes on notes.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum NoteEntry {
    /// A tremolo; `None` clears it.
    Tremolo(Option<(TremoloKind, Option<u8>)>),
    /// An arpeggio sign; `None` clears it.
    Arpeggio(Option<ArpeggioKind>),
    /// An articulation.
    Articulation(Articulation),
    /// Fingerings, one for each note of the chord from the lowest up. None
    /// clears them.
    Fingering(Vec<String>),
}

/// The notes a mark goes on.
struct Targets {
    section: String,
    /// The events that have notes, in order.
    events: Vec<String>,
    /// The one note of a chord that is chosen: its event and index.
    only: Option<(String, usize)>,
}

impl NoteInput {
    /// The notes a mark goes on: the selection, or the note just typed. In
    /// key maps whose markings go at the caret, the note there comes first.
    fn targets(&self, score: &Score) -> Option<Targets> {
        let at_caret = (self.active && self.prefs.profile.marks_at_caret())
            .then(|| self.note_at_caret(score))
            .flatten();
        let passage = self.cursor.range.is_some() && !self.active;
        let (section, events) = if passage {
            self.chosen(score)?
        } else {
            let (section, event) = at_caret.or_else(|| self.cursor.selected.clone())?;
            let events = self.pieces_of(score, &section, &event);
            (section, events)
        };
        let notes = |id: &String| event_ref(score, &section, id).map_or(0, |e| e.notes.len());
        let events: Vec<String> = events.into_iter().filter(|e| notes(e) > 0).collect();
        let only = self
            .cursor
            .chord_note
            .clone()
            .filter(|(id, i)| !passage && events.contains(id) && *i < notes(id));
        (!events.is_empty()).then_some(Targets {
            section,
            events,
            only,
        })
    }

    /// Turns a mark on, or off when every note already has it.
    pub(super) fn note_mark(
        &mut self,
        doc: &mut Document,
        mark: NoteMark,
    ) -> Result<Effect, EditError> {
        // A drum with another notehead is another drum, when there is one on
        // the same line.
        if let NoteMark::Head(head) = mark
            && let Some(done) = self.drum_with_head(doc, head)
        {
            return done;
        }
        let score = doc.score();
        let Some(t) = self.targets(score) else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let events: Vec<&Event> = t
            .events
            .iter()
            .map(|e| event_ref(score, &t.section, e))
            .collect::<Result<_, _>>()?;
        let notes = |has: fn(&Note, NoteMark) -> bool| {
            events.iter().all(|e| {
                e.notes.iter().enumerate().all(|(i, n)| {
                    t.only
                        .as_ref()
                        .is_some_and(|(id, o)| *id != e.id || *o != i)
                        || has(n, mark)
                })
            })
        };
        let kind = |e: &Event| e.tremolo.as_ref().map(|t| (t.kind, t.strokes.unwrap_or(3)));
        let command = match mark {
            NoteMark::Strokes(n) => {
                let entry = match events.first().and_then(|e| kind(e)) {
                    Some((TremoloKind::WithNext, now)) => {
                        (now != n).then_some((TremoloKind::WithNext, Some(n)))
                    }
                    _ => {
                        let on = Some((TremoloKind::Single, n));
                        (!events.iter().all(|e| kind(e) == on))
                            .then_some((TremoloKind::Single, Some(n)))
                    }
                };
                return self.write_entry(doc, "Tremolo", &NoteEntry::Tremolo(entry));
            }
            NoteMark::TremoloWithNext => {
                let now = events.first().and_then(|e| kind(e));
                let strokes = now.map(|(_, n)| n);
                let entry = if now.is_some_and(|(k, _)| k == TremoloKind::WithNext) {
                    (TremoloKind::Single, strokes)
                } else {
                    (TremoloKind::WithNext, strokes)
                };
                return self.write_entry(doc, "Tremolo", &NoteEntry::Tremolo(Some(entry)));
            }
            NoteMark::Buzz => {
                let on = |e: &&Event| kind(e).is_some_and(|(k, _)| k == TremoloKind::Buzz);
                let entry = (!events.iter().all(on)).then_some((TremoloKind::Buzz, None));
                return self.write_entry(doc, "Tremolo", &NoteEntry::Tremolo(entry));
            }
            NoteMark::Arpeggio(kind) => {
                let on = |e: &&Event| e.arpeggio.as_ref().is_some_and(|a| a.kind == kind);
                // A sign over two staves is on the upper one only.
                let entry = (!events.iter().any(on)).then_some(kind);
                return self.write_entry(doc, "Arpeggio", &NoteEntry::Arpeggio(entry));
            }
            NoteMark::Head(head) => {
                let on =
                    notes(|n, mark| NoteMark::Head(n.head.unwrap_or(Notehead::Normal)) == mark);
                NoteChange::Head((!on).then_some(head))
            }
            NoteMark::Ghost => NoteChange::Ghost(!notes(|n, _| n.ghost)),
            NoteMark::LetRing => NoteChange::LetRing(!notes(|n, _| n.let_ring)),
            NoteMark::NoStem => {
                let none = Some(StemDirection::None);
                let on = events.iter().all(|e| e.stem == none);
                let out = doc.apply(Command::SetStem {
                    section: t.section,
                    events: t.events,
                    stem: none.filter(|_| !on),
                })?;
                return Ok(Effect::Edited(out));
            }
            NoteMark::Beam(beam) => {
                let on = events.iter().all(|e| e.beam == Some(beam));
                let out = doc.apply(Command::SetBeam {
                    section: t.section,
                    events: t.events,
                    beam: (!on).then_some(beam),
                })?;
                return Ok(Effect::Edited(out));
            }
        };
        Self::change_notes(doc, t, &command)
    }

    /// Takes the tremolo off the selected notes.
    pub(super) fn clear_tremolo(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        self.write_entry(doc, "Tremolo", &NoteEntry::Tremolo(None))
    }

    /// Changes the chosen note of a chord, or every note.
    fn change_notes(
        doc: &mut Document,
        t: Targets,
        change: &NoteChange,
    ) -> Result<Effect, EditError> {
        // A mark at the end of a note goes on the last of the notes tied
        // together, the others on all of them.
        let last = matches!(change, NoteChange::Tie(_) | NoteChange::LetRing(_));
        let skip = if last { t.events.len() - 1 } else { 0 };
        let commands: Vec<Command> = match t.only {
            Some((event, note)) => vec![Command::SetNote {
                section: t.section,
                event,
                note: Some(note),
                change: change.clone(),
            }],
            None => t
                .events
                .into_iter()
                .skip(skip)
                .map(|event| Command::SetNote {
                    section: t.section.clone(),
                    event,
                    note: None,
                    change: change.clone(),
                })
                .collect(),
        };
        let label = commands.first().map_or("Edit", Command::label);
        let out = doc.apply_all(label, commands)?;
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    /// Ties the chosen note of a chord to the next chord, or unties it. `None`
    /// when no single note is chosen.
    pub(super) fn tie_one(&mut self, doc: &mut Document) -> Option<Result<Effect, EditError>> {
        let t = self.targets(doc.score())?;
        let (event, note) = t.only.clone()?;
        let tied = event_ref(doc.score(), &t.section, &event).ok()?.notes[note].tie;
        Some(Self::change_notes(doc, t, &NoteChange::Tie(!tied)))
    }

    /// Puts ties on the other side of the notes, or back where they usually
    /// go.
    pub(super) fn turn_ties(
        &mut self,
        doc: &mut Document,
        automatic: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(t) = self.targets(score) else {
            return Ok(Effect::Status("Select a tied note first".into()));
        };
        let mut commands = Vec::new();
        for id in &t.events {
            let e = event_ref(score, &t.section, id)?;
            for (i, note) in e.notes.iter().enumerate() {
                let chosen = t.only.as_ref().is_none_or(|(e, o)| e == id && *o == i);
                if !chosen || !(note.tie || note.let_ring) {
                    continue;
                }
                let usual = || {
                    if edit::tie_below(score, &score.sections[&t.section], id, note) {
                        Placement::Below
                    } else {
                        Placement::Above
                    }
                };
                let now = note.tie_side.unwrap_or_else(usual);
                let side = match (automatic, now) {
                    (true, _) => None,
                    (false, Placement::Above) => Some(Placement::Below),
                    (false, Placement::Below) => Some(Placement::Above),
                };
                commands.push(Command::SetNote {
                    section: t.section.clone(),
                    event: id.clone(),
                    note: Some(i),
                    change: NoteChange::TieSide(side),
                });
            }
        }
        if commands.is_empty() {
            return Ok(Effect::Status("Select a tied note first".into()));
        }
        let out = doc.apply_all("Flip tie", commands)?;
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    fn write_entry(
        &mut self,
        doc: &mut Document,
        label: &'static str,
        entry: &NoteEntry,
    ) -> Result<Effect, EditError> {
        let commands = self.entry_commands(doc.score(), entry);
        let commands = match commands {
            Ok(c) => c,
            Err(message) => return Ok(Effect::Status(message)),
        };
        let out = doc.apply_all(label, commands)?;
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    /// The commands that write an entry on the notes it goes on.
    pub(super) fn entry_commands(
        &self,
        score: &Score,
        entry: &NoteEntry,
    ) -> Result<Vec<Command>, String> {
        let t = self.targets(score).ok_or("Select a note first")?;
        let section = t.section.clone();
        Ok(match entry {
            NoteEntry::Tremolo(tremolo) => {
                let mut events = t.events;
                if let Some((TremoloKind::WithNext, _)) = tremolo {
                    // In a passage every other note leads to the next one.
                    let mut first = false;
                    events.retain(|_| {
                        first = !first;
                        first
                    });
                }
                vec![Command::SetTremolo {
                    section,
                    events,
                    tremolo: *tremolo,
                }]
            }
            NoteEntry::Arpeggio(kind) => arpeggios(score, &t, *kind),
            NoteEntry::Articulation(a) => t
                .events
                .iter()
                .filter(|id| {
                    event_ref(score, &section, id).is_ok_and(|e| !e.articulations.contains(a))
                })
                .map(|event| Command::ToggleArticulation {
                    section: section.clone(),
                    event: event.clone(),
                    articulation: *a,
                })
                .collect(),
            NoteEntry::Fingering(fingers) => {
                let event = t.events.first().expect("not empty").clone();
                let set = |note, text: Option<String>| Command::SetNote {
                    section: section.clone(),
                    event: event.clone(),
                    note,
                    change: NoteChange::Fingering(text),
                };
                let n = event_ref(score, &section, &event)
                    .map_err(|e| e.to_string())?
                    .notes
                    .len();
                match (&t.only, fingers.as_slice()) {
                    (Some((_, i)), []) => vec![set(Some(*i), None)],
                    (Some((_, i)), [one]) => vec![set(Some(*i), Some(one.clone()))],
                    (Some(_), _) => return Err("One note takes one fingering".into()),
                    (None, []) => vec![set(None, None)],
                    (None, many) if many.len() > n => {
                        return Err(if n == 1 {
                            "One note takes one fingering".into()
                        } else {
                            format!("This chord has {n} notes")
                        });
                    }
                    (None, many) => (0..n).map(|i| set(Some(i), many.get(i).cloned())).collect(),
                }
            }
        })
    }
}

/// Arpeggio signs on chords. Chords that sound together on staves of one
/// instrument share a sign.
fn arpeggios(score: &Score, t: &Targets, kind: Option<ArpeggioKind>) -> Vec<Command> {
    let mut signs: Vec<(String, Fraction, String, Option<String>)> = Vec::new();
    for id in &t.events {
        let Ok((loc, at)) = locate(score, &t.section, id) else {
            continue;
        };
        let together = signs.iter_mut().find(|(_, x, staff, _)| {
            *x == at && *staff != loc.staff && same_instrument(score, staff, &loc.staff)
        });
        match together {
            Some((.., to)) if kind.is_some() => *to = Some(loc.staff),
            _ => signs.push((id.clone(), at, loc.staff, None)),
        }
    }
    signs
        .into_iter()
        .map(|(id, _, _, to_staff)| Command::SetArpeggio {
            section: t.section.clone(),
            events: vec![id],
            kind,
            to_staff,
        })
        .collect()
}

fn same_instrument(score: &Score, a: &str, b: &str) -> bool {
    let of = |staff| score.staff(staff).map(|(i, _)| &i.id);
    of(a).is_some() && of(a) == of(b)
}

/// A tremolo entry, as Dorico writes them: `//` or `2` is two strokes, `//2`
/// or `22` two strokes between two notes, `z` a buzz roll and `0` none.
pub(super) fn parse_tremolo(text: &str) -> Result<NoteEntry, String> {
    let wrong = || format!("“{text}” is not a tremolo (try ///, ///2 or z)");
    let lower = text.to_lowercase();
    match lower.as_str() {
        "0" | "clear" | "none" => return Ok(NoteEntry::Tremolo(None)),
        "z" | "buzz" => return Ok(NoteEntry::Tremolo(Some((TremoloKind::Buzz, None)))),
        "%" => {
            return Err("Bar repeats are not written here: repeat the music with R".into());
        }
        _ => {}
    }
    let bars = lower
        .chars()
        .take_while(|c| matches!(c, '/' | '\\'))
        .count();
    let (strokes, rest) = if bars > 0 {
        (bars as u8, &lower[bars..])
    } else {
        let first = lower.chars().next().and_then(|c| c.to_digit(10));
        (first.ok_or_else(wrong)? as u8, &lower[1..])
    };
    if !(1..=5).contains(&strokes) {
        return Err("A tremolo has 1 to 5 strokes".into());
    }
    let kind = match rest.trim() {
        "" => TremoloKind::Single,
        "2" => TremoloKind::WithNext,
        _ => return Err(wrong()),
    };
    Ok(NoteEntry::Tremolo(Some((kind, Some(strokes)))))
}

/// Fingerings from the lowest note up: `3`, `1,3,5`. `0` alone is an open
/// string; `clear` takes them away.
pub(super) fn parse_fingering(text: &str) -> Result<NoteEntry, String> {
    if matches!(text.to_lowercase().as_str(), "clear" | "none") {
        return Ok(NoteEntry::Fingering(Vec::new()));
    }
    let fingers: Vec<String> = text.split(',').map(|f| f.trim().to_owned()).collect();
    let wrong = |f: &String| {
        f.chars().count() > 5
            || f.is_empty()
            || !f.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    match fingers.iter().find(|f| wrong(f)) {
        Some(_) => Err(format!(
            "“{text}” is not a fingering (try 3, 1-2, or 1,3,5 for a chord)"
        )),
        None => Ok(NoteEntry::Fingering(fingers)),
    }
}

/// An arpeggio sign or jazz articulation written in the ornaments popover.
pub(super) fn parse_note_ornament(text: &str) -> Option<NoteEntry> {
    Some(match text {
        "arp" | "arpup" | "arpeggio" | "arpeggioup" | "arpdown" | "arpeggiodown" | "nonarp"
        | "nonarpeggio" => NoteEntry::Arpeggio(Some(match text {
            "arp" | "arpeggio" => ArpeggioKind::Plain,
            "arpup" | "arpeggioup" => ArpeggioKind::Up,
            "arpdown" | "arpeggiodown" => ArpeggioKind::Down,
            _ => ArpeggioKind::Bracket,
        })),
        "scoop" => NoteEntry::Articulation(Articulation::Scoop),
        "plop" => NoteEntry::Articulation(Articulation::Plop),
        "fall" => NoteEntry::Articulation(Articulation::Fall),
        "doit" => NoteEntry::Articulation(Articulation::Doit),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tremolos_are_read() {
        let read = |t| match parse_tremolo(t) {
            Ok(NoteEntry::Tremolo(Some((kind, strokes)))) => Some((kind, strokes)),
            _ => None,
        };
        assert_eq!(read("//"), Some((TremoloKind::Single, Some(2))));
        assert_eq!(read("3"), Some((TremoloKind::Single, Some(3))));
        assert_eq!(read("///2"), Some((TremoloKind::WithNext, Some(3))));
        assert_eq!(read("22"), Some((TremoloKind::WithNext, Some(2))));
        assert_eq!(read("z"), Some((TremoloKind::Buzz, None)));
        assert_eq!(parse_tremolo("0"), Ok(NoteEntry::Tremolo(None)));
        for text in ["", "//////", "7", "///3", "%", "é"] {
            assert!(parse_tremolo(text).is_err(), "{text}");
        }
    }

    #[test]
    fn fingerings_are_read() {
        let fingers = |list: &[&str]| {
            Ok(NoteEntry::Fingering(
                list.iter().map(|s| (*s).to_owned()).collect(),
            ))
        };
        assert_eq!(parse_fingering("3"), fingers(&["3"]));
        assert_eq!(parse_fingering("1, 3,5"), fingers(&["1", "3", "5"]));
        assert_eq!(parse_fingering("1-2"), fingers(&["1-2"]));
        assert_eq!(parse_fingering("clear"), fingers(&[]));
        for text in ["1,,3", "what is this", "3!"] {
            assert!(parse_fingering(text).is_err(), "{text}");
        }
    }
}
