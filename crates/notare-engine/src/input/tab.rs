//! Typing on a tab staff: strings and frets. Which key does what is in each
//! key map's own file; what they share is here.
//!
//! A tab staff that follows a notation staff has no notes of its own, so the
//! caret stays on the notation staff and [`TabState::caret`] says which tab
//! staff and string it is shown on.

use std::time::{Duration, Instant};

use notare_model::{Fraction, Score, StaffType};

use super::{Caret, Effect, NoteInput, base_value, event_ref, locate, step_of};
use crate::edit::{self, Command, Document, EditError, EntryMode, NoteChange};

/// How soon a second digit makes a fret of two digits.
const TWO_DIGITS: Duration = Duration::from_millis(500);

/// The tab staff and the string the caret or the selection is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabCaret {
    /// The tab staff.
    pub staff: String,
    /// The string, from 1 for the highest.
    pub string: u8,
}

/// What typing on tab staves remembers.
#[derive(Debug, Clone, Default)]
pub struct TabState {
    /// Where the caret was put on a tab staff.
    pub(super) caret: Option<TabCaret>,
    /// The digit typed last, which another may follow.
    pub(super) digit: Option<Digit>,
    /// The note or chord typed last: the next fret at its place joins it.
    typed: Option<(String, String)>,
    /// Finale: the string was chosen by its number, not by what is selected.
    chosen: bool,
    /// Finale: the next fret joins the note just typed.
    pub(super) joins: bool,
}

/// A digit typed as a fret.
#[derive(Debug, Clone)]
pub(super) struct Digit {
    digit: u8,
    string: u8,
    event: (String, String),
    when: Instant,
}

/// The staff that holds the music a staff shows: the one it follows, or
/// itself.
pub fn music_staff<'a>(score: &'a Score, staff: &'a str) -> &'a str {
    score
        .staff(staff)
        .and_then(|(_, s)| s.follows.as_deref())
        .unwrap_or(staff)
}

/// Every staff the caret can be shown on, top to bottom.
pub(super) fn shown_staves(score: &Score) -> Vec<String> {
    let staves = score.instruments.iter().flat_map(|i| &i.staves);
    staves.map(|s| s.id.clone()).collect()
}

fn is_tab(score: &Score, staff: &str) -> bool {
    score
        .staff(staff)
        .is_some_and(|(_, s)| s.staff_type == StaffType::Tab)
}

/// The string each note of an event is on, by the note's index.
fn strings(score: &Score, staff: &str, event: &notare_model::Event) -> Vec<Option<u8>> {
    let Some(tuning) = edit::tuning_of(score, staff) else {
        return vec![None; event.notes.len()];
    };
    let sounds: Vec<_> = event
        .notes
        .iter()
        .map(|n| (n.pitch().map_or(0, notare_model::Pitch::midi), n.string))
        .collect();
    let places = tuning.place(&sounds);
    places.iter().map(|p| p.map(|p| p.string)).collect()
}

impl NoteInput {
    /// The tab staff and string the caret is on, or the selection outside
    /// note input. `None` on any other staff.
    pub fn tab(&self, score: &Score) -> Option<TabCaret> {
        let staff = self.position(score)?.0.staff;
        let here = self
            .tab
            .caret
            .as_ref()
            .filter(|t| is_tab(score, &t.staff) && music_staff(score, &t.staff) == staff);
        if let Some(caret) = here {
            return Some(caret.clone());
        }
        is_tab(score, &staff).then_some(TabCaret { staff, string: 1 })
    }

    /// Notes which staff the caret or the selection was put on, and on a tab
    /// staff which string (the one it was on, when that is not known).
    /// Returns the staff that holds the music.
    pub fn enter_staff(&mut self, score: &Score, staff: &str, string: Option<u8>) -> String {
        self.tab.digit = None;
        self.tab.typed = None;
        self.tab.joins = false;
        self.tab.chosen = false;
        let before = self.tab.caret.take().filter(|t| t.staff == staff);
        if is_tab(score, staff) {
            let string = string.or(before.map(|t| t.string)).unwrap_or(1);
            self.tab.caret = Some(TabCaret {
                staff: staff.to_owned(),
                string,
            });
        }
        music_staff(score, staff).to_owned()
    }

    /// The staff the caret or the selection is shown on.
    pub fn shown_staff(&self, score: &Score) -> Option<String> {
        self.tab(score)
            .map(|t| t.staff)
            .or_else(|| Some(self.position(score)?.0.staff))
    }

    /// The place of the staff the caret is shown on, among all staves.
    pub(super) fn staff_index(&self, score: &Score, staves: &[String]) -> usize {
        self.shown_staff(score)
            .and_then(|staff| staves.iter().position(|s| *s == staff))
            .unwrap_or(0)
    }

    /// The string a note of an event is on.
    pub fn string_of(&self, score: &Score, section: &str, event: &str, note: usize) -> Option<u8> {
        let (loc, _) = locate(score, section, event).ok()?;
        let e = event_ref(score, section, event).ok()?;
        *strings(score, &loc.staff, e).get(note)?
    }

    /// Moves the caret to the string above or below. False at the edge of
    /// the staff.
    pub(super) fn step_string(&mut self, score: &Score, tab: &TabCaret, up: bool) -> bool {
        let count = edit::tuning_of(score, &tab.staff).map_or(0, |t| t.strings.len());
        let string = if up {
            tab.string.saturating_sub(1)
        } else {
            tab.string + 1
        };
        if string == 0 || usize::from(string) > count {
            return false;
        }
        self.tab.caret = Some(TabCaret {
            staff: tab.staff.clone(),
            string,
        });
        true
    }

    /// Puts the caret on a string by its number.
    pub(super) fn choose_string(&mut self, score: &Score, tab: &TabCaret, string: u8) -> Effect {
        let count = edit::tuning_of(score, &tab.staff).map_or(0, |t| t.strings.len());
        if usize::from(string) > count {
            return Effect::Status(format!("This staff has {count} strings"));
        }
        self.tab.caret = Some(TabCaret {
            staff: tab.staff.clone(),
            string,
        });
        self.tab.chosen = true;
        Effect::State
    }

    /// Where a fret goes: on the caret's string during input. Otherwise on
    /// the string of the chosen note, or of the only one that is selected.
    fn fret_place(&mut self, score: &Score, tab: &TabCaret) -> TabCaret {
        let selected = self.cursor.selected.as_ref();
        let string = selected
            .filter(|_| !self.active && !self.tab.chosen)
            .and_then(|(section, event)| {
                let notes = event_ref(score, section, event).ok()?.notes.len();
                let chosen = self.cursor.chord_note.as_ref().filter(|n| n.0 == *event);
                let note = chosen.map(|n| n.1).or((notes == 1).then_some(0))?;
                self.string_of(score, section, event, note)
            });
        let place = TabCaret {
            string: string.unwrap_or(tab.string),
            ..tab.clone()
        };
        self.tab.caret = Some(place.clone());
        place
    }

    /// A digit as a fret. The caret stays, so that frets on other strings
    /// join the chord. A second digit typed quickly makes a fret of two.
    pub(super) fn type_fret(
        &mut self,
        doc: &mut Document,
        tab: &TabCaret,
        digit: u8,
        last: Option<&Digit>,
    ) -> Result<Effect, EditError> {
        if self.active && self.dorico.rest_mode && self.prefs.profile.latches() {
            return self.type_rest(doc);
        }
        let tab = &self.fret_place(doc.score(), tab);
        if let Some(done) = self.second_digit(doc, tab, digit, last) {
            return done;
        }
        let effect = self.put_fret(doc, tab, digit, true)?;
        self.remember_digit(&effect, tab, digit);
        Ok(effect)
    }

    /// Lets another digit follow the one just typed.
    pub(super) fn remember_digit(&mut self, effect: &Effect, tab: &TabCaret, digit: u8) {
        if let (Effect::Edited(_), Some(event)) = (effect, &self.cursor.selected) {
            self.tab.digit = Some(Digit {
                digit,
                string: tab.string,
                event: event.clone(),
                when: Instant::now(),
            });
        }
    }

    /// A digit typed so soon after another that the two are one fret. `None`
    /// when it is a fret of its own.
    pub(super) fn second_digit(
        &mut self,
        doc: &mut Document,
        tab: &TabCaret,
        digit: u8,
        last: Option<&Digit>,
    ) -> Option<Result<Effect, EditError>> {
        let l = last.filter(|l| {
            l.digit > 0
                && l.when.elapsed() < TWO_DIGITS
                && l.string == tab.string
                && self.cursor.selected.as_ref() == Some(&l.event)
        })?;
        let fret = l.digit * 10 + digit;
        edit::tuning_of(doc.score(), &tab.staff)?.midi_at(tab.string, fret)?;
        let (section, event) = l.event.clone();
        let command = Command::SetFret {
            events: self.pieces_typed(doc.score(), &section, &event),
            section,
            string: tab.string,
            fret,
        };
        Some(doc.apply_amend(command).map(Effect::Edited))
    }

    /// Writes a fret on the caret's string: at the caret during input, else
    /// on the selected note. With `chords` the caret stays, and a fret where
    /// there is a chord joins it; otherwise it writes over what is there and
    /// moves on.
    pub(super) fn put_fret(
        &mut self,
        doc: &mut Document,
        tab: &TabCaret,
        fret: u8,
        chords: bool,
    ) -> Result<Effect, EditError> {
        let tab = &self.fret_place(doc.score(), tab);
        let joins = std::mem::take(&mut self.tab.joins);
        self.tab.chosen = false;
        let caret = self.cursor.caret.clone().filter(|_| self.active);
        let Some(caret) = caret.filter(|_| !joins) else {
            let Some((section, event)) = self.cursor.selected.clone() else {
                return Ok(Effect::Status("Select a note first".into()));
            };
            return self.finger(doc, tab, section, event, fret);
        };
        let score = doc.score();
        let (section, at) = (&caret.loc.section, caret.at);
        let stored = edit::fret_pitch(score, section, &tab.staff, at, tab.string, fret)
            .ok_or(EditError::Invalid("there is no such fret"))?;
        let shown = self.to_shown(score, &caret.loc, caret.at, stored);
        self.next.accidental = None;
        if let Some(kind) = self.next.grace {
            return self.type_grace(doc, &caret, shown, kind);
        }
        if chords
            && let Some(e) = self
                .event_at(score, &caret.loc, at)
                .filter(|e| !e.notes.is_empty())
        {
            let event = (section.clone(), e.id.clone());
            // Insert mode pushes along what was there before.
            if self.mode == EntryMode::Overwrite || self.tab.typed.as_ref() == Some(&event) {
                return self.finger(doc, tab, event.0, event.1, fret);
            }
        }
        let effect = self.place_pitch(doc, shown)?;
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(effect);
        };
        for event in self.pieces_of(doc.score(), &section, &event) {
            doc.apply_amend(Command::SetNote {
                section: section.clone(),
                event,
                note: None,
                change: NoteChange::String(Some(tab.string)),
            })?;
        }
        self.tab.typed = Some((section, event));
        if chords && let Some(c) = &mut self.cursor.caret {
            c.at = caret.at;
        }
        Ok(effect)
    }

    /// Puts a fret on a note or chord that is there, and selects it.
    fn finger(
        &mut self,
        doc: &mut Document,
        tab: &TabCaret,
        section: String,
        event: String,
        fret: u8,
    ) -> Result<Effect, EditError> {
        let out = doc.apply(Command::SetFret {
            events: self.pieces_typed(doc.score(), &section, &event),
            section: section.clone(),
            string: tab.string,
            fret,
        })?;
        // The chosen note of a chord stays the one on this string.
        if self.cursor.chord_note.is_some() {
            let score = doc.score();
            let notes = event_ref(score, &section, &event)?;
            self.cursor.chord_note = strings(score, &tab.staff, notes)
                .iter()
                .position(|s| *s == Some(tab.string))
                .map(|i| (event.clone(), i));
        }
        self.cursor.selected = Some((section, event));
        Ok(Effect::Edited(out))
    }

    /// The pieces of a note: all of one just typed, though the caret is
    /// still at its start.
    fn pieces_typed(&self, score: &Score, section: &str, event: &str) -> Vec<String> {
        let typed = self
            .tab
            .typed
            .as_ref()
            .is_some_and(|t| t.0 == section && t.1 == event);
        let s = score.sections.get(section).filter(|_| typed);
        let Some((s, (staff, v, i))) = s.and_then(|s| Some((s, edit::find_event(s, event)?)))
        else {
            return self.pieces_of(score, section, event);
        };
        let voice = &s.staves[&staff].voices[v];
        let end = *edit::tied_chain(voice, i).end();
        voice[i..=end].iter().map(|e| e.id.clone()).collect()
    }

    /// `=` and `-` on a tab staff: the next longer or shorter value, for the
    /// next note or the selected one.
    pub(super) fn step_duration(
        &mut self,
        doc: &mut Document,
        longer: bool,
    ) -> Result<Effect, EditError> {
        let mut from = self.next.duration;
        if !self.active
            && let Some((section, event)) = &self.cursor.selected
            && let Some((value, _)) = base_value(event_ref(doc.score(), section, event)?.dur)
        {
            from = value;
        }
        let to = if longer {
            Fraction::new(from.num() * 2, from.den()).min(Fraction::new(2, 1))
        } else {
            Fraction::new(from.num(), from.den() * 2).max(Fraction::new(1, 128))
        };
        self.set_duration(doc, to)
    }

    /// A letter on a tab staff in Dorico's key map: the note of that name
    /// nearest the nut on the caret's string.
    pub(super) fn tab_letter(
        &mut self,
        doc: &mut Document,
        tab: &TabCaret,
        letter: char,
    ) -> Result<Effect, EditError> {
        let (Some(step), Some(caret)) = (step_of(letter), self.cursor.caret.clone()) else {
            return Ok(Effect::Unhandled);
        };
        if self.dorico.rest_mode {
            return self.type_rest(doc);
        }
        let first = notare_model::Pitch {
            step,
            alter: 0,
            octave: 0,
        };
        let written = self.spell(doc.score(), &caret.loc, caret.at, first);
        let fret = (0..=9).find_map(|octave| {
            let shown = notare_model::Pitch { octave, ..written };
            let stored = self.to_stored(doc.score(), &caret.loc, caret.at, shown);
            edit::tuning_of(doc.score(), &tab.staff)?.fret_for(tab.string, stored.midi())
        });
        match fret {
            Some(fret) => self.put_fret(doc, tab, fret, true),
            None => Ok(Effect::Status("This string has no such note".into())),
        }
    }

    /// Plays the selected note on the string above or below, at the same
    /// pitch: the nearest that can and has no note yet.
    pub(super) fn move_string(
        &mut self,
        doc: &mut Document,
        up: bool,
    ) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let score = doc.score();
        let (loc, _) = locate(score, &section, &event)?;
        let Some(tuning) = edit::tuning_of(score, &loc.staff) else {
            return Ok(Effect::Status("This instrument has no strings".into()));
        };
        let e = event_ref(score, &section, &event)?;
        let on = strings(score, &loc.staff, e);
        let tab = self.tab(score);
        let chosen = self
            .cursor
            .chord_note
            .as_ref()
            .filter(|(id, _)| *id == event)
            .map(|(_, i)| *i)
            .or_else(|| (on.len() == 1).then_some(0))
            .or_else(|| {
                let string = tab.as_ref()?.string;
                on.iter().position(|s| *s == Some(string))
            });
        let Some((i, pitch)) = chosen.and_then(|i| Some((i, e.notes.get(i)?.pitch()?))) else {
            return Ok(Effect::Status("Choose one note of the chord first".into()));
        };
        let from = on[i].unwrap_or(1);
        let free = |s: &u8| !on.contains(&Some(*s)) && tuning.fret_for(*s, pitch.midi()).is_some();
        let count = u8::try_from(tuning.strings.len()).unwrap_or(u8::MAX);
        let to = if up {
            (1..from).rev().find(free)
        } else {
            (from + 1..=count).find(free)
        };
        let Some(to) = to else {
            return Ok(Effect::Status(
                if up {
                    "No free string above can play this note"
                } else {
                    "No free string below can play this note"
                }
                .into(),
            ));
        };
        let pieces = self.pieces_typed(score, &section, &event);
        let commands: Vec<Command> = pieces
            .into_iter()
            .map(|event| Command::SetNote {
                section: section.clone(),
                event,
                note: Some(i),
                change: NoteChange::String(Some(to)),
            })
            .collect();
        let out = doc.apply_all("String", commands)?;
        if let Some(tab) = tab {
            self.tab.caret = Some(TabCaret { string: to, ..tab });
        }
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    /// Starts note input at the caret when nothing is selected, as Finale
    /// does when a fret is typed.
    pub(super) fn start_at_caret(&mut self) {
        if !self.active
            && self.cursor.selected.is_none()
            && let Some(Caret { loc, at, .. }) = self.cursor.caret.clone()
        {
            self.start(Caret {
                loc,
                at,
                pitch: None,
            });
        }
    }

    /// The staff above or below the one the caret is shown on.
    pub(super) fn next_staff(&self, score: &Score, up: bool) -> Option<String> {
        let staves = shown_staves(score);
        let i = self.staff_index(score, &staves);
        let to = if up { i.checked_sub(1)? } else { i + 1 };
        staves.get(to).cloned()
    }
}
