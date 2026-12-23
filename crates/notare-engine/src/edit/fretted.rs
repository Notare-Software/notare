//! Commands for fretted instruments: frets, tunings and tab staves.

use notare_model::{
    Clef, Fraction, Instrument, Note, Pitch, STEPS, Score, Staff, StaffType, Tuning, key_alter,
};

use super::lookup::{check_own_music, event_mut, find_event, section_mut, unique_id};
use super::score::forget_staff;
use super::{EditError, Outcome};

/// Which staves a fretted instrument has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabView {
    /// Only notation.
    Notation,
    /// Notation, with a tab staff below that shows the same notes.
    Both,
    /// Only tab.
    Tab,
}

impl TabView {
    /// The staves an instrument has now. `None` for one without strings.
    pub fn of(instrument: &Instrument) -> Option<TabView> {
        let tab = |s: &Staff| s.staff_type == StaffType::Tab;
        let staves = &instrument.staves;
        tuning_in(instrument)?;
        Some(if staves.iter().any(|s| tab(s) && s.follows.is_some()) {
            TabView::Both
        } else if staves.iter().any(tab) {
            TabView::Tab
        } else {
            TabView::Notation
        })
    }
}

pub(super) const NO_STRINGS: EditError = EditError::Invalid("this instrument has no strings");

/// The tuning of an instrument: the first one its staves have.
pub(crate) fn tuning_in(instrument: &Instrument) -> Option<&Tuning> {
    instrument.staves.iter().find_map(|s| s.tuning.as_ref())
}

/// The tuning notes on a staff are played with.
pub fn tuning_of<'a>(score: &'a Score, staff: &str) -> Option<&'a Tuning> {
    let (instrument, s) = score.staff(staff)?;
    let followed = || {
        let id = s.follows.as_deref()?;
        score.staff(id)?.1.tuning.as_ref()
    };
    s.tuning
        .as_ref()
        .or_else(followed)
        .or_else(|| tuning_in(instrument))
}

/// The pitch at a fret, spelled for the key at a place. `None` when the
/// staff has no such string or the string no such fret.
pub fn fret_pitch(
    score: &Score,
    section: &str,
    staff: &str,
    at: Fraction,
    string: u8,
    fret: u8,
) -> Option<Pitch> {
    let midi = tuning_of(score, staff)?.midi_at(string, fret)?;
    let key = score.sections.get(section)?.whole_key_at(at);
    Some(spell(midi, key.fifths))
}

/// A sound as a note of the key, or else with the accidental the key leans
/// to.
fn spell(midi: i32, fifths: i8) -> Pitch {
    let with = |alter: i8, step: notare_model::Step| {
        let natural = midi - i32::from(alter) - step.semitones();
        (natural.rem_euclid(12) == 0).then(|| Pitch {
            step,
            alter,
            octave: (natural.div_euclid(12) - 1) as i8,
        })
    };
    let lean = if fifths < 0 { -1 } else { 1 };
    STEPS
        .iter()
        .find_map(|&s| with(key_alter(fifths, s), s))
        .or_else(|| STEPS.iter().find_map(|&s| with(0, s)))
        .or_else(|| STEPS.iter().find_map(|&s| with(lean, s)))
        .expect("every sound is a natural, or a half step from one")
}

/// Puts a finger on a string: the note there changes, or joins the chord.
pub(super) fn set_fret(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    string: u8,
    fret: u8,
) -> Result<Outcome, EditError> {
    for (n, event) in events.iter().enumerate() {
        let s = section_mut(score, &section)?;
        let (staff, voice, i) =
            find_event(s, event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
        let at = s.staves[&staff].voices[voice][i].at;
        check_own_music(score, &staff)?;
        let pitch = fret_pitch(score, &section, &staff, at, string, fret)
            .ok_or(EditError::Invalid("there is no such fret"))?;
        let tuning = tuning_of(score, &staff).ok_or(NO_STRINGS)?.clone();
        let ev = event_mut(score, &section, event)?;
        let sounds: Vec<_> = ev
            .notes
            .iter()
            .map(|n| (n.pitch().map_or(0, Pitch::midi), n.string))
            .collect();
        let there = tuning
            .place(&sounds)
            .iter()
            .position(|p| p.is_some_and(|p| p.string == string));
        if let Some(i) = there {
            let note = &mut ev.notes[i];
            if note.pitch() != Some(pitch) {
                note.set_pitch(pitch);
                note.accidental = None;
            }
            note.string = Some(string);
        } else {
            // Tied to the next piece of the same note, not to other music.
            let tie = n + 1 < events.len();
            ev.notes.push(Note {
                tie,
                string: Some(string),
                ..Note::new(pitch)
            });
        }
        ev.slash = false;
        ev.sort_notes();
    }
    Ok(Outcome {
        event: events.into_iter().next().map(|e| (section, e)),
        ..Default::default()
    })
}

pub(super) fn instrument_mut<'a>(
    score: &'a mut Score,
    id: &str,
) -> Result<&'a mut Instrument, EditError> {
    score
        .instruments
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| EditError::NotFound(id.to_owned()))
}

/// The clef notation for an instrument starts in.
fn notation_clef(instrument: &Instrument) -> Clef {
    match instrument.instrument_type.as_deref().unwrap_or_default() {
        t if t.starts_with("bass.") => Clef::Bass,
        "guitar.ukulele" => Clef::Treble,
        _ => Clef::Treble8vb,
    }
}

pub(super) fn set_tab_view(
    score: &mut Score,
    id: &str,
    view: TabView,
) -> Result<Outcome, EditError> {
    let instrument = instrument_mut(score, id)?;
    let tuning = tuning_in(instrument).ok_or(NO_STRINGS)?.clone();
    if TabView::of(instrument) == Some(view) {
        return Ok(Outcome::default());
    }
    let clef = notation_clef(instrument);
    let main = instrument
        .staves
        .iter_mut()
        .find(|s| s.follows.is_none())
        .ok_or(NO_STRINGS)?;
    let was_tab = main.staff_type == StaffType::Tab;
    if view == TabView::Tab {
        main.staff_type = StaffType::Tab;
        main.clef = Clef::Tab;
        main.lines = None;
    } else if was_tab {
        main.staff_type = StaffType::Standard;
        main.clef = clef;
        main.lines = None;
    }
    main.tuning.get_or_insert_with(|| tuning.clone());
    let main = main.id.clone();
    let follows_as_tab = |s: &Staff| s.staff_type == StaffType::Tab && s.follows.is_some();
    let gone: Vec<String> = instrument
        .staves
        .iter()
        .filter(|s| follows_as_tab(s))
        .map(|s| s.id.clone())
        .collect();
    instrument.staves.retain(|s| !follows_as_tab(s));
    for staff in &gone {
        forget_staff(score, staff);
    }
    if view == TabView::Both {
        let staff = Staff {
            id: unique_id(score, &format!("{main}-tab"), &[]),
            staff_type: StaffType::Tab,
            clef: Clef::Tab,
            lines: None,
            tuning: Some(tuning),
            drums: Default::default(),
            follows: Some(main.clone()),
            extra: Default::default(),
        };
        let staves = &mut instrument_mut(score, id)?.staves;
        let at = staves.iter().position(|s| s.id == main);
        staves.insert(at.map_or(staves.len(), |i| i + 1), staff);
    }
    Ok(Outcome::default())
}

pub(super) fn set_tuning(
    score: &mut Score,
    id: &str,
    tuning: &Tuning,
) -> Result<Outcome, EditError> {
    if !(3..=12).contains(&tuning.strings.len()) {
        return Err(EditError::Invalid("a tuning has 3 to 12 strings"));
    }
    if tuning.capo > 12 {
        return Err(EditError::Invalid("a capo goes on fret 12 at most"));
    }
    let instrument = instrument_mut(score, id)?;
    tuning_in(instrument).ok_or(NO_STRINGS)?;
    for staff in &mut instrument.staves {
        if staff.tuning.is_some() || staff.staff_type == StaffType::Tab {
            staff.tuning = Some(tuning.clone());
        }
    }
    // Strings that are gone can't be asked for any more.
    let staves: Vec<String> = instrument.staves.iter().map(|s| s.id.clone()).collect();
    let count = tuning.strings.len();
    for section in score.sections.values_mut() {
        for staff in &staves {
            let voices = section.staves.get_mut(staff).map(|c| &mut c.voices);
            for note in voices
                .into_iter()
                .flatten()
                .flatten()
                .flat_map(|e| &mut e.notes)
            {
                note.string.take_if(|s| usize::from(*s) > count);
            }
        }
    }
    Ok(Outcome::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frets_are_spelled_for_the_key() {
        let name = |midi, fifths| {
            let p = spell(midi, fifths);
            (p.step, p.alter, p.octave)
        };
        use notare_model::Step::*;
        assert_eq!(name(60, 0), (C, 0, 4));
        assert_eq!(name(61, 0), (C, 1, 4));
        assert_eq!(name(61, -3), (D, -1, 4));
        assert_eq!(name(70, -1), (B, -1, 4));
        // F natural in G, and the B sharp of C sharp major.
        assert_eq!(name(65, 1), (F, 0, 4));
        assert_eq!(name(60, 7), (B, 1, 3));
        for midi in 20..100 {
            for fifths in -7..=7 {
                assert_eq!(spell(midi, fifths).midi(), midi);
            }
        }
    }
}
