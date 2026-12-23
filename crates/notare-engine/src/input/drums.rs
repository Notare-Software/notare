//! Typing on a percussion staff. Every key map's letters, intervals and
//! arrows come here when the caret or the selection is on one: they work with
//! the drums of the staff's drum map instead of pitches.
//!
//! Hands and feet are two voices: a drum whose stem points down goes in
//! voice 2 and any other in voice 1, whichever of the two the caret is in.

use notare_model::{Drum, Fraction, Note, Notehead, Score, Staff, StaffType, StemDirection};

use super::*;

/// What typing on percussion staves remembers.
#[derive(Debug, Clone, Default)]
pub struct DrumState {
    /// The drum chosen or typed last: Enter and Y type it, and the next
    /// letter goes to the drum nearest it.
    pub(super) chosen: Option<String>,
}

/// The percussion staff with this id.
fn kit<'a>(score: &'a Score, staff: &str) -> Option<&'a Staff> {
    let (_, s) = score.staff(staff)?;
    (s.staff_type == StaffType::Percussion && !s.drums.is_empty()).then_some(s)
}

/// The drums of a staff as they are written, from the lowest. Drums on one
/// line are in the drum map's order.
pub fn written_drums(staff: &Staff) -> Vec<(&str, &Drum)> {
    let mut drums: Vec<_> = staff.drums.iter().map(|(id, d)| (id.as_str(), d)).collect();
    drums.sort_by_key(|(_, d)| d.position);
    drums
}

/// The drum written nearest a height, in half spaces above the bottom line.
pub fn drum_near(staff: &Staff, position: f32) -> Option<&str> {
    let off = |d: &Drum| (f32::from(d.position) - position).abs();
    let drums = staff.drums.iter();
    let nearest = drums.min_by(|a, b| off(a.1).total_cmp(&off(b.1)));
    nearest.map(|(id, _)| id.as_str())
}

/// The drum a letter stands for: the letter names the line or space as in the
/// treble clef. Of the drums on such lines it is the one nearest `from`, or
/// with `octave` the nearest above or below it. The only drum of a staff
/// answers to every letter.
fn drum_for(staff: &Staff, letter: char, from: i32, octave: i8) -> Option<&str> {
    if let (1, Some((id, _))) = (staff.drums.len(), staff.drums.first()) {
        return Some(id);
    }
    // The bottom line of five is E4; fewer lines are in the middle of them.
    let lines = i32::from(staff.lines.unwrap_or(5).max(1));
    let bottom = Clef::Treble.bottom_line().diatonic_index() + 5 - lines;
    let step = step_of(letter)?.index();
    let on_letter = |d: &&(&str, &Drum)| (bottom + i32::from(d.1.position)).rem_euclid(7) == step;
    let drums = written_drums(staff);
    let away = |d: &(&str, &Drum)| i32::from(d.1.position) - from;
    let found = drums.iter().filter(on_letter).filter(|d| match octave {
        0 => true,
        o => away(d) != 0 && (away(d) > 0) == (o > 0),
    });
    found.min_by_key(|d| away(d).abs()).map(|d| d.0)
}

/// Where an event is and what is needed to write a drum beside it.
struct Place {
    loc: Loc,
    at: Fraction,
    dur: Fraction,
    pieces: Vec<String>,
}

impl NoteInput {
    /// The percussion staff the caret or the selection is on.
    pub fn kit<'a>(&self, score: &'a Score) -> Option<&'a Staff> {
        kit(score, &self.position(score)?.0.staff)
    }

    /// The drum that is chosen on the percussion staff the caret is on, or
    /// selected there. `None` on any other staff.
    pub fn drum(&self, score: &Score) -> Option<String> {
        let staff = self.kit(score)?;
        let selected = self.cursor.selected.as_ref().filter(|_| !self.active);
        let selected = selected.and_then(|(section, event)| {
            let e = event_ref(score, section, event).ok()?;
            let one = self.cursor.chord_note.as_ref().filter(|n| n.0 == *event);
            let note = one.map_or(e.notes.last(), |n| e.notes.get(n.1));
            note?.drum.clone()
        });
        let known = |d: &String| staff.drums.contains_key(d);
        selected
            .or_else(|| self.drums.chosen.clone())
            .filter(known)
            .or_else(|| staff.drums.keys().next().cloned())
    }

    /// The staff position of the drum chosen last.
    fn drum_height(&self, score: &Score, staff: &Staff) -> i32 {
        let chosen = self.drum(score).and_then(|d| staff.drums.get(&d));
        chosen.map_or(4, |d| d.position.into())
    }

    /// The voice a drum goes in. The user's own choice of voice 3 or 4 stays,
    /// and so does the voice of the tuplet at the place.
    fn drum_voice(&self, score: &Score, loc: &Loc, at: Fraction, drum: &str) -> usize {
        let caret = Caret {
            loc: loc.clone(),
            at,
            pitch: None,
        };
        if loc.voice > 1 || self.tuplet_member(score, &caret).is_some() {
            return loc.voice;
        }
        let stem = kit(score, &loc.staff).and_then(|s| s.drums.get(drum)?.stem);
        usize::from(stem == Some(StemDirection::Down))
    }

    /// A letter: types the drum on that line, or changes the selected note to
    /// it.
    pub(super) fn drum_letter(
        &mut self,
        doc: &mut Document,
        letter: char,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(staff) = self.kit(score) else {
            return Ok(Effect::Unhandled);
        };
        let octave = std::mem::take(&mut self.next.octave);
        let from = self.drum_height(score, staff);
        let Some(drum) = drum_for(staff, letter, from, octave).map(str::to_owned) else {
            return Ok(no_drum());
        };
        self.type_drum(doc, &drum)
    }

    /// Types a drum: at the caret during input, else over the selected note,
    /// which starts input after it. What a click in the list of drums does.
    pub fn enter_drum(&mut self, doc: &mut Document, drum: &str) -> Effect {
        self.on_gap_rest(doc, |input, doc| input.type_drum(doc, drum))
            .unwrap_or_else(|e| Effect::Status(e.to_string()))
    }

    pub(super) fn type_drum(
        &mut self,
        doc: &mut Document,
        drum: &str,
    ) -> Result<Effect, EditError> {
        if !self.active {
            return self.retype_drum(doc, drum);
        }
        let Some(caret) = self.cursor.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        if self.reinput {
            return self.reinput_drum(doc, &caret, drum);
        }
        self.drums.chosen = Some(drum.to_owned());
        if let Some(kind) = self.next.grace {
            return self.grace_note(doc, &caret, Note::drum(drum), kind);
        }
        if !self.dorico.chord_mode {
            return self.place_drum(doc, &caret, drum);
        }
        if let Some((section, event)) = self.chord_here(doc.score()) {
            return self.join_drum(doc, &section, &event, drum);
        }
        let effect = self.place_drum(doc, &caret, drum)?;
        if let Some(event) = self.cursor.selected.clone() {
            self.dorico.chord_at = Some((event, caret.at));
        }
        if let Some(c) = &mut self.cursor.caret {
            c.at = caret.at;
        }
        Ok(effect)
    }

    /// Writes a drum at the caret with the chosen duration.
    fn place_drum(
        &mut self,
        doc: &mut Document,
        caret: &Caret,
        drum: &str,
    ) -> Result<Effect, EditError> {
        let sticky = self.sticky_tuplet(doc, caret)?;
        let mut caret = caret.clone();
        caret.loc.voice = self.drum_voice(doc.score(), &caret.loc, caret.at, drum);
        let dur = self.entry_value(doc.score(), &caret);
        let drums = |mode| Command::PlaceDrums {
            loc: caret.loc.clone(),
            at: caret.at,
            dur,
            drums: vec![drum.to_owned()],
            mode,
        };
        // Dorico's Insert opens the gap with a rest and fills it.
        let commands = match self.entry(doc.score(), &caret, dur, Vec::new()) {
            gap @ Command::InsertEvent { .. } => vec![gap, drums(EntryMode::Overwrite)],
            Command::PlaceEvent { mode, .. } => vec![drums(mode)],
            _ => unreachable!("an entry is one of these"),
        };
        let mut out = Outcome::default();
        for (i, command) in commands.into_iter().enumerate() {
            out = if sticky || i > 0 {
                doc.apply_amend(command)?
            } else {
                doc.apply(command)?
            };
        }
        self.wrote(doc, &caret, &out)?;
        Ok(Effect::Edited(out))
    }

    /// Where the selected event is.
    fn place_of(&self, score: &Score, section: &str, event: &str) -> Result<Place, EditError> {
        let pieces = self.pieces_of(score, section, event);
        let (loc, at) = locate(score, section, pieces.first().map_or(event, |p| p))?;
        let mut dur = Fraction::ZERO;
        for piece in &pieces {
            dur = dur + event_ref(score, section, piece)?.dur;
        }
        Ok(Place {
            loc,
            at,
            dur,
            pieces,
        })
    }

    /// The command that puts a drum beside or in place of an event, in the
    /// drum's own voice. A note that starts there gets it as a chord.
    fn beside(&self, score: &Score, place: &Place, drum: &str) -> Command {
        let voice = self.drum_voice(score, &place.loc, place.at, drum);
        let loc = Loc {
            voice,
            ..place.loc.clone()
        };
        let there = self.event_at(score, &loc, place.at);
        match there.filter(|e| !e.notes.is_empty()) {
            Some(e) => Command::AddDrum {
                section: loc.section.clone(),
                events: vec![e.id.clone()],
                drum: drum.to_owned(),
            },
            None => Command::PlaceDrums {
                loc,
                at: place.at,
                dur: place.dur,
                drums: vec![drum.to_owned()],
                mode: EntryMode::Overwrite,
            },
        }
    }

    /// Adds a drum to a note. In the other voice it is a note of its own at
    /// the same time.
    fn join_drum(
        &mut self,
        doc: &mut Document,
        section: &str,
        event: &str,
        drum: &str,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let place = self.place_of(score, section, event)?;
        let same = self.drum_voice(score, &place.loc, place.at, drum) == place.loc.voice;
        let command = if same || event_ref(score, section, event)?.grace.is_some() {
            Command::AddDrum {
                section: section.to_owned(),
                events: place.pieces,
                drum: drum.to_owned(),
            }
        } else {
            self.beside(score, &place, drum)
        };
        let out = doc.apply(command)?;
        self.drums.chosen = Some(drum.to_owned());
        Ok(Effect::Edited(out))
    }

    /// Adds a drum to a note anywhere in the score. What a Shift-click on it
    /// does.
    pub fn add_drum(
        &mut self,
        doc: &mut Document,
        section: &str,
        event: &str,
        drum: &str,
    ) -> Effect {
        self.join_drum(doc, section, event, drum)
            .unwrap_or_else(|e| Effect::Status(e.to_string()))
    }

    /// Shift+letter: adds the drum on that line to the note just typed.
    pub(super) fn add_drum_letter(
        &mut self,
        doc: &mut Document,
        letter: char,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(staff) = self.kit(score) else {
            return Ok(Effect::Unhandled);
        };
        let from = self.drum_height(score, staff);
        match drum_for(staff, letter, from, 0).map(str::to_owned) {
            Some(drum) => self.add_to_selected(doc, &drum),
            None => Ok(no_drum()),
        }
    }

    /// Adds the chosen drum to the note just typed.
    pub(super) fn add_chosen_drum(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        match self.drum(doc.score()) {
            Some(drum) => self.add_to_selected(doc, &drum),
            None => Ok(Effect::Unhandled),
        }
    }

    fn add_to_selected(&mut self, doc: &mut Document, drum: &str) -> Result<Effect, EditError> {
        match self.cursor.selected.clone() {
            Some((section, event)) => self.join_drum(doc, &section, &event, drum),
            None => Ok(Effect::Unhandled),
        }
    }

    /// An interval key: adds the drum that is written so far above the top
    /// note, or below the bottom one.
    pub(super) fn drum_interval(
        &mut self,
        doc: &mut Document,
        number: u8,
        above: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let (Some(staff), Some((section, event))) = (self.kit(score), &self.cursor.selected) else {
            return Ok(Effect::Unhandled);
        };
        let notes = &event_ref(score, section, event)?.notes;
        let edge = if above { notes.last() } else { notes.first() };
        let Some(from) = edge.and_then(|n| staff.drums.get(n.drum.as_ref()?)) else {
            return Ok(Effect::Status("Intervals are added to a note".into()));
        };
        let steps = i32::from(number) - 1;
        let to = i32::from(from.position) + if above { steps } else { -steps };
        match drum_at(staff, to).map(str::to_owned) {
            Some(drum) => self.add_to_selected(doc, &drum),
            None => Ok(no_drum()),
        }
    }

    /// Chooses the next drum up or down. False past the last one.
    pub(super) fn step_drum(&mut self, score: &Score, up: bool) -> bool {
        let next = self
            .kit(score)
            .and_then(|staff| next_drum(staff, &self.drum(score)?, up).map(str::to_owned));
        let moved = next.is_some();
        if moved {
            self.drums.chosen = next;
        }
        moved
    }

    /// The arrows that change a pitch: the selected note becomes the next
    /// drum up or down, or with an octave the drum on the line of the same
    /// letter.
    pub(super) fn move_drum(
        &mut self,
        doc: &mut Document,
        steps: i32,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let (Some(staff), Some((note, now))) = (self.kit(score), self.one_drum(score)?) else {
            return Ok(one_drum_first());
        };
        let to = if steps.abs() == 7 {
            let from = staff.drums.get(&now).map_or(0, |d| i32::from(d.position));
            drum_at(staff, from + steps)
        } else {
            next_drum(staff, &now, steps > 0)
        };
        match to.map(str::to_owned) {
            Some(drum) => self.change_drum(doc, note, &drum),
            None => Ok(no_drum()),
        }
    }

    /// Changes the selected note to the drum on the same line that has this
    /// notehead. `None` when the drum map has none.
    pub(super) fn drum_with_head(
        &mut self,
        doc: &mut Document,
        head: Notehead,
    ) -> Option<Result<Effect, EditError>> {
        let score = doc.score();
        let staff = self.kit(score)?;
        let (note, now) = self.one_drum(score).ok()??;
        let line = staff.drums.get(&now)?.position;
        let same = |d: &Drum| d.position == line && d.head.unwrap_or(Notehead::Normal) == head;
        let (drum, _) = staff.drums.iter().find(|(_, d)| same(d))?;
        let drum = drum.clone();
        Some(self.change_drum(doc, note, &drum))
    }

    /// The one selected drum: its place in its chord and its id.
    fn one_drum(&self, score: &Score) -> Result<Option<(usize, String)>, EditError> {
        let Some((section, event)) = &self.cursor.selected else {
            return Ok(None);
        };
        let notes = &event_ref(score, section, event)?.notes;
        let chosen = self.cursor.chord_note.as_ref().filter(|n| n.0 == *event);
        let Some(i) = chosen.map(|n| n.1).or((notes.len() == 1).then_some(0)) else {
            return Ok(None);
        };
        let drum = notes.get(i).and_then(|n| n.drum.clone());
        Ok(drum.map(|d| (i, d)))
    }

    /// Changes one note to another drum, which may be one of the other voice.
    fn change_drum(
        &mut self,
        doc: &mut Document,
        note: usize,
        drum: &str,
    ) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let score = doc.score();
        let place = self.place_of(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let voice = self.drum_voice(score, &place.loc, place.at, drum);
        let stays = voice == place.loc.voice || e.grace.is_some();
        let chord = e.notes.len() > 1;
        let mut commands: Vec<Command> = Vec::new();
        for event in &place.pieces {
            let (section, event) = (section.clone(), event.clone());
            commands.push(if stays {
                Command::SetDrum {
                    section,
                    event,
                    note,
                    drum: drum.to_owned(),
                }
            } else if chord {
                Command::RemovePitch {
                    section,
                    event,
                    note,
                }
            } else {
                Command::DeleteEvent { section, event }
            });
        }
        if !stays {
            commands.push(self.beside(score, &place, drum));
        }
        let out = doc.apply_all("Change drum", commands)?;
        let out = if stays {
            out.into_iter().next()
        } else {
            out.into_iter().last()
        };
        let out = out.unwrap_or_default();
        if !stays {
            self.cursor.selected.clone_from(&out.event);
            if let Some(c) = &mut self.cursor.caret {
                c.loc.voice = voice;
            }
        }
        // The chosen note of a chord stays chosen, wherever it is now.
        if self.cursor.chord_note.take().is_some()
            && let Some((section, event)) = &self.cursor.selected
        {
            let notes = &event_ref(doc.score(), section, event)?.notes;
            let i = notes.iter().position(|n| n.drum.as_deref() == Some(drum));
            self.cursor.chord_note = i.filter(|_| notes.len() > 1).map(|i| (event.clone(), i));
        }
        self.drums.chosen = Some(drum.to_owned());
        Ok(Effect::Edited(out))
    }

    /// Outside input: the selected note or rest becomes this drum, and input
    /// starts after it.
    fn retype_drum(&mut self, doc: &mut Document, drum: &str) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            let Some((loc, at)) = self.position(doc.score()) else {
                return Ok(Effect::Unhandled);
            };
            self.start(Caret {
                loc,
                at,
                pitch: None,
            });
            return self.type_drum(doc, drum);
        };
        let score = doc.score();
        let place = self.place_of(score, &section, &event)?;
        let voice = self.drum_voice(score, &place.loc, place.at, drum);
        let loc = Loc {
            voice,
            ..place.loc.clone()
        };
        let mut commands = Vec::new();
        if voice != place.loc.voice && !event_ref(score, &section, &event)?.notes.is_empty() {
            commands.extend(place.pieces.into_iter().map(|event| Command::DeleteEvent {
                section: section.clone(),
                event,
            }));
        }
        commands.push(Command::PlaceDrums {
            loc: loc.clone(),
            at: place.at,
            dur: place.dur,
            drums: vec![drum.to_owned()],
            mode: EntryMode::Overwrite,
        });
        let out = doc.apply_all("Drum", commands)?;
        let out = out.into_iter().last().unwrap_or_default();
        self.cursor.selected.clone_from(&out.event);
        self.cursor.chord_note = None;
        self.start(Caret {
            loc,
            at: place.at + place.dur,
            pitch: None,
        });
        self.drums.chosen = Some(drum.to_owned());
        Ok(Effect::Edited(out))
    }

    /// Re-input: the next note at or after the caret becomes this drum, in
    /// its rhythm and its voice.
    fn reinput_drum(
        &mut self,
        doc: &mut Document,
        caret: &Caret,
        drum: &str,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let events = score
            .sections
            .get(&caret.loc.section)
            .and_then(|s| s.staves.get(&caret.loc.staff)?.voices.get(caret.loc.voice));
        let mut notes = events
            .into_iter()
            .flatten()
            .filter(|e| e.grace.is_none() && !e.notes.is_empty() && e.at >= caret.at);
        let Some(e) = notes.next() else {
            return Ok(Effect::Status("No more notes to re-input".into()));
        };
        let end = e.at + e.dur;
        let more = notes.next().is_some();
        let out = doc.apply(Command::PlaceDrums {
            loc: caret.loc.clone(),
            at: e.at,
            dur: e.dur,
            drums: vec![drum.to_owned()],
            mode: EntryMode::Overwrite,
        })?;
        self.drums.chosen = Some(drum.to_owned());
        self.cursor.selected.clone_from(&out.event);
        if let Some(c) = &mut self.cursor.caret {
            c.at = end;
        }
        // Dorico's Lock Duration ends with the last note.
        if !more && self.prefs.profile.ties_make_one_note() {
            self.reinput = false;
        }
        Ok(Effect::Edited(out))
    }
}

/// The first drum written at a height.
fn drum_at(staff: &Staff, position: i32) -> Option<&str> {
    let mut drums = staff.drums.iter();
    let found = drums.find(|(_, d)| i32::from(d.position) == position);
    found.map(|(id, _)| id.as_str())
}

/// The drum after another, up or down.
fn next_drum<'a>(staff: &'a Staff, drum: &str, up: bool) -> Option<&'a str> {
    let drums = written_drums(staff);
    let i = drums.iter().position(|d| d.0 == drum)?;
    let to = if up { i + 1 } else { i.checked_sub(1)? };
    drums.get(to).map(|d| d.0)
}

fn no_drum() -> Effect {
    Effect::Status("The drum map has no drum there".into())
}

fn one_drum_first() -> Effect {
    Effect::Status("Select one note of the chord first".into())
}
