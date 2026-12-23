//! Commands for percussion staves: writing drums, changing them, and the
//! drum map.

use indexmap::IndexMap;
use notare_model::{Drum, Event, Fraction, Note, Score, Staff, StaffType};

use super::command::{EntryMode, Loc};
use super::lookup::{check_own_music, event_mut, find_event, section_mut};
use super::place::{place, shift_after};
use super::{EditError, Outcome};

/// The staff positions a drum may have, in half spaces above the bottom line.
pub const DRUM_POSITIONS: std::ops::RangeInclusive<i8> = -6..=14;

/// A percussion staff, by its id.
fn drum_staff<'a>(score: &'a Score, staff: &str) -> Result<&'a Staff, EditError> {
    let (_, s) = score
        .staff(staff)
        .ok_or_else(|| EditError::NoStaff(staff.to_owned()))?;
    if s.staff_type == StaffType::Percussion {
        Ok(s)
    } else {
        Err(EditError::Invalid("this staff takes pitches, not drums"))
    }
}

/// Checks that a staff's drum map has these drums.
fn check_drums(score: &Score, staff: &str, drums: &[String]) -> Result<(), EditError> {
    let staff = drum_staff(score, staff)?;
    if drums.iter().all(|d| staff.drums.contains_key(d)) {
        Ok(())
    } else {
        Err(EditError::Invalid("the drum map has no such drum"))
    }
}

/// Checks that a staff can hold the notes that were moved to it: drums from
/// its own map on a percussion staff, and pitches on any other.
pub(super) fn check_notes_fit(
    score: &Score,
    section: &str,
    staff_id: &str,
) -> Result<(), EditError> {
    let content = score.sections.get(section).map(|s| &s.staves);
    let Some(content) = content.and_then(|c| c.get(staff_id)) else {
        return Ok(());
    };
    let Some((_, staff)) = score.staff(staff_id) else {
        return Ok(());
    };
    let percussion = staff.staff_type == StaffType::Percussion;
    for note in content.voices.iter().flatten().flat_map(|e| &e.notes) {
        match &note.drum {
            None if percussion => {
                return Err(EditError::Invalid("a drum staff takes drums, not pitches"));
            }
            Some(_) if !percussion => {
                return Err(EditError::Invalid("this staff takes pitches, not drums"));
            }
            Some(drum) if !staff.drums.contains_key(drum) => {
                return Err(EditError::Invalid(
                    "the drum map of this staff has not all of these drums",
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Puts the drums of an event in the order they are written, from the
/// lowest, each of them once.
fn sort(event: &mut Event, map: &IndexMap<String, Drum>) {
    let place = |n: &Note| {
        let (i, _, drum) = map.get_full(n.drum.as_deref()?)?;
        Some((drum.position, i))
    };
    event.notes.sort_by_key(place);
    event.notes.dedup_by(|a, b| a.sounds_like(b));
}

pub(super) fn place_drums(
    score: &mut Score,
    loc: Loc,
    at: Fraction,
    dur: Fraction,
    drums: &[String],
    mode: EntryMode,
) -> Result<Outcome, EditError> {
    check_own_music(score, &loc.staff)?;
    check_drums(score, &loc.staff, drums)?;
    if loc.voice > 3 {
        return Err(EditError::Invalid("there are four voices"));
    }
    if dur <= Fraction::ZERO || at < Fraction::ZERO {
        return Err(EditError::Invalid("a note needs a positive duration"));
    }
    let section = section_mut(score, &loc.section)?;
    if mode == EntryMode::Insert {
        shift_after(section, at, dur);
    }
    let notes = drums.iter().map(|d| Note::drum(d)).collect();
    let (id, end) = place(section, &loc, at, dur, notes);
    Ok(Outcome {
        event: Some((loc.section, id)),
        next_at: Some(end),
        ..Default::default()
    })
}

/// The drum map of the staff an event is on.
fn map_of(
    score: &Score,
    section: &str,
    event: &str,
    drum: &str,
) -> Result<IndexMap<String, Drum>, EditError> {
    let s = score
        .sections
        .get(section)
        .ok_or_else(|| EditError::NoSection(section.to_owned()))?;
    let (staff, _, _) = find_event(s, event).ok_or_else(|| EditError::NoEvent(event.to_owned()))?;
    check_drums(score, &staff, &[drum.to_owned()])?;
    Ok(drum_staff(score, &staff)?.drums.clone())
}

pub(super) fn add_drum(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    drum: &str,
) -> Result<Outcome, EditError> {
    for (i, event) in events.iter().enumerate() {
        let map = map_of(score, &section, event, drum)?;
        let ev = event_mut(score, &section, event)?;
        if ev.notes.iter().any(|n| n.drum.as_deref() == Some(drum)) {
            continue;
        }
        ev.notes.push(Note {
            // Tied to the next piece of the same note, not to other music.
            tie: i + 1 < events.len(),
            ..Note::drum(drum)
        });
        ev.slash = false;
        sort(ev, &map);
    }
    Ok(Outcome {
        event: events.into_iter().next().map(|e| (section, e)),
        ..Default::default()
    })
}

pub(super) fn set_drum(
    score: &mut Score,
    section: String,
    event: String,
    note: usize,
    drum: &str,
) -> Result<Outcome, EditError> {
    let map = map_of(score, &section, &event, drum)?;
    let ev = event_mut(score, &section, &event)?;
    let n = ev
        .notes
        .get_mut(note)
        .ok_or(EditError::Invalid("no such note in the chord"))?;
    if n.drum.as_deref() != Some(drum) {
        n.drum = Some(drum.to_owned());
        // The new drum has a notehead of its own.
        n.head = None;
    }
    sort(ev, &map);
    Ok(Outcome {
        event: Some((section, event)),
        ..Default::default()
    })
}

pub(super) fn set_drum_map(
    score: &mut Score,
    staff: &str,
    drums: IndexMap<String, Drum>,
) -> Result<Outcome, EditError> {
    drum_staff(score, staff)?;
    if drums.is_empty() {
        return Err(EditError::Invalid("a drum map needs a drum"));
    }
    for drum in drums.values() {
        if drum.name.trim().is_empty() {
            return Err(EditError::Invalid("every drum needs a name"));
        }
        if !DRUM_POSITIONS.contains(&drum.position) {
            return Err(EditError::Invalid("a drum is written near the staff"));
        }
        if drum.midi.is_some_and(|m| m > 127) {
            return Err(EditError::Invalid("a sound is 0 to 127"));
        }
    }
    if drums_in_use(score, staff)
        .iter()
        .any(|d| !drums.contains_key(d))
    {
        return Err(EditError::Invalid(
            "a drum that the music uses can't be removed",
        ));
    }
    let found = score
        .instruments
        .iter_mut()
        .flat_map(|i| &mut i.staves)
        .find(|s| s.id == staff);
    found.expect("checked").drums = drums;
    Ok(Outcome::default())
}

/// The drums a staff's music uses, each of them once.
pub fn drums_in_use(score: &Score, staff: &str) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    let contents = score.sections.values().filter_map(|s| s.staves.get(staff));
    for note in contents
        .flat_map(|c| c.voices.iter().flatten())
        .flat_map(|e| &e.notes)
    {
        if let Some(drum) = &note.drum
            && !used.contains(drum)
        {
            used.push(drum.clone());
        }
    }
    used
}
