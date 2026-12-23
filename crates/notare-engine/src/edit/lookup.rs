//! Finding things in a score by id, checking what a command is given, and
//! making new ids.

use notare_model::{Event, Key, Score, Section, StaffType, TimeSignature};

use super::EditError;

// ---------------------------------------------------------------------------
// Lookups and ids

pub(super) fn section_mut<'a>(
    score: &'a mut Score,
    id: &str,
) -> Result<&'a mut Section, EditError> {
    score
        .sections
        .get_mut(id)
        .ok_or_else(|| EditError::NoSection(id.to_owned()))
}

/// Finds an event: (staff id, voice, index).
pub fn find_event(section: &Section, id: &str) -> Option<(String, usize, usize)> {
    for (staff, content) in &section.staves {
        for (v, voice) in content.voices.iter().enumerate() {
            if let Some(i) = voice.iter().position(|e| e.id == id) {
                return Some((staff.clone(), v, i));
            }
        }
    }
    None
}

pub(super) fn event_mut<'a>(
    score: &'a mut Score,
    section: &str,
    event: &str,
) -> Result<&'a mut Event, EditError> {
    let s = section_mut(score, section)?;
    let (staff, v, i) = find_event(s, event).ok_or_else(|| EditError::NoEvent(event.into()))?;
    Ok(&mut s.staves.get_mut(&staff).expect("found").voices[v][i])
}

pub(super) fn check_staff(score: &Score, staff: &str) -> Result<(), EditError> {
    if score
        .instruments
        .iter()
        .any(|i| i.staves.iter().any(|s| s.id == staff))
    {
        Ok(())
    } else {
        Err(EditError::NoStaff(staff.to_owned()))
    }
}

/// Checks that a staff can hold music. One that follows another staff shows
/// that staff's music and holds none of its own.
pub(super) fn check_own_music(score: &Score, staff: &str) -> Result<(), EditError> {
    let (_, s) = score
        .staff(staff)
        .ok_or_else(|| EditError::NoStaff(staff.to_owned()))?;
    if s.follows.is_some() {
        return Err(EditError::Invalid(
            "this staff shows the music of another staff; change it there",
        ));
    }
    Ok(())
}

/// Checks that a staff can hold a note with a pitch: a percussion staff holds
/// drums only.
pub(super) fn check_pitched(score: &Score, staff: &str) -> Result<(), EditError> {
    let staff = score.staff(staff).map(|(_, s)| s);
    if staff.is_some_and(|s| s.staff_type == StaffType::Percussion) {
        return Err(EditError::Invalid("a drum staff takes drums, not pitches"));
    }
    Ok(())
}

/// Whether a staff shows another staff's music instead of its own.
pub(super) fn follows(score: &Score, staff: &str) -> bool {
    score.staff(staff).is_some_and(|(_, s)| s.follows.is_some())
}

pub(super) fn check_key(key: &Key) -> Result<(), EditError> {
    if key.open && key.fifths != 0 {
        Err(EditError::Invalid("an open key has no sharps or flats"))
    } else if (-7..=7).contains(&key.fifths) {
        Ok(())
    } else {
        Err(EditError::Invalid("a key has at most 7 sharps or flats"))
    }
}

pub(super) fn check_time(time: TimeSignature) -> Result<(), EditError> {
    if time.beats == 0
        || time.beats > 32
        || !time.beat_type.is_power_of_two()
        || time.beat_type > 64
        || !time.has_whole_groups()
    {
        Err(EditError::Invalid("not a time signature"))
    } else {
        Ok(())
    }
}

/// What the editor calls a section: its name, or "Section 2" for the second
/// section of the score when it has none.
pub fn section_label(score: &Score, id: &str) -> String {
    match score.sections.get_full(id) {
        Some((i, _, s)) if s.name.trim().is_empty() => format!("Section {}", i + 1),
        Some((_, _, s)) => s.name.clone(),
        None => String::new(),
    }
}

/// Lower-case letters and digits joined by hyphens.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.is_empty() { "x".into() } else { out }
}

/// True when an id is used in the score's shared id space (instruments,
/// staves, views) or in `also`.
fn id_taken(score: &Score, id: &str, also: &[String]) -> bool {
    score
        .instruments
        .iter()
        .any(|i| i.id == id || i.staves.iter().any(|s| s.id == id))
        || score.views.iter().any(|v| v.id == id)
        || also.iter().any(|a| a == id)
}

pub(super) fn unique_id(score: &Score, base: &str, also: &[String]) -> String {
    if !id_taken(score, base, also) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !id_taken(score, id, also))
        .expect("some id is free")
}

pub(super) fn unique_in<'a>(
    taken: impl Iterator<Item = &'a str> + Clone,
    prefix: &str,
    start: usize,
) -> String {
    (start..)
        .map(|n| format!("{prefix}{n}"))
        .find(|id| !taken.clone().any(|t| t == id))
        .expect("some id is free")
}

pub(super) fn unique_section_id(score: &Score, name: &str) -> String {
    let base = if name.is_empty() {
        "sec-section".to_owned()
    } else {
        format!("sec-{}", slug(name))
    };
    if !score.sections.contains_key(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !score.sections.contains_key(id))
        .expect("some id is free")
}
