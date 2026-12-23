//! Commands on sections and the arrangement.

use notare_model::{ArrangementEntry, Fraction, Key, Score, Section, Tempo, TimeSignature};

use super::endings::{add_ending, endings_of};
use super::lookup::{check_fifths, check_time, section_mut, unique_in, unique_section_id};
use super::place::pad_bars;
use super::{EditError, Outcome};
use crate::transpose;

pub(super) fn add_section(
    score: &mut Score,
    name: String,
    after: Option<usize>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let index = match after {
        Some(i) if i < score.arrangement.len() => i + 1,
        Some(i) => return Err(EditError::NoEntry(i)),
        None => score.arrangement.len(),
    };
    let template = index
        .checked_sub(1)
        .and_then(|i| score.arrangement.get(i))
        .and_then(|e| score.sections.get(&e.section_id));
    let mut section = empty_section(&name, template);
    if let Some(staff) = score
        .instruments
        .iter()
        .flat_map(|i| &i.staves)
        .find(|s| s.follows.is_none())
    {
        pad_bars(&mut section, &staff.id, NEW_SECTION_BARS);
    }
    let id = unique_section_id(score, &name);
    score.sections.insert(id.clone(), section);
    let entry = new_entry(score, &id);
    score.arrangement.insert(index, entry);
    out.section = Some(id);
    out.entry = Some(index);
    Ok(out)
}

pub(super) fn rename_section(
    score: &mut Score,
    section: String,
    name: String,
) -> Result<Outcome, EditError> {
    if name.trim().is_empty() {
        return Err(EditError::Invalid("a section needs a name"));
    }
    section_mut(score, &section)?.name = name;
    Ok(Outcome::default())
}

pub(super) fn set_pickup(
    score: &mut Score,
    section: String,
    pickup: Option<Fraction>,
) -> Result<Outcome, EditError> {
    let pickup = pickup.filter(|p| !p.is_zero());
    if pickup.is_some_and(|p| p < Fraction::ZERO) {
        return Err(EditError::Invalid("a pick-up cannot be negative"));
    }
    let s = section_mut(score, &section)?;
    if pickup.is_some_and(|p| p >= s.time.bar_length()) {
        return Err(EditError::Invalid("a pick-up must be shorter than a bar"));
    }
    let staff = rests_only(s);
    s.pickup = pickup;
    // A section with no notes yet keeps its empty bars after the
    // pick-up.
    if let Some((staff, bars)) = staff {
        s.staves.values_mut().for_each(|c| c.voices.clear());
        pad_bars(s, &staff, bars);
    }
    Ok(Outcome::default())
}

pub(super) fn set_key(
    score: &mut Score,
    section: String,
    fifths: i8,
) -> Result<Outcome, EditError> {
    check_fifths(fifths)?;
    section_mut(score, &section)?.key = Key {
        fifths,
        ..Default::default()
    };
    Ok(Outcome::default())
}

pub(super) fn set_time(
    score: &mut Score,
    section: String,
    time: TimeSignature,
) -> Result<Outcome, EditError> {
    check_time(time)?;
    section_mut(score, &section)?.time = time.into();
    Ok(Outcome::default())
}

pub(super) fn set_tempo(
    score: &mut Score,
    section: String,
    tempo: Option<Tempo>,
) -> Result<Outcome, EditError> {
    if tempo
        .as_ref()
        .is_some_and(|t| t.bpm.is_nan() || t.bpm <= 0.0)
    {
        return Err(EditError::Invalid("tempo must be positive"));
    }
    section_mut(score, &section)?.tempo = tempo;
    Ok(Outcome::default())
}

pub(super) fn transpose_section(
    score: &mut Score,
    section: String,
    semitones: i32,
    flip: bool,
) -> Result<Outcome, EditError> {
    transpose::transpose_section(section_mut(score, &section)?, semitones, flip);
    Ok(Outcome::default())
}

pub(super) fn set_hidden_instruments(
    score: &mut Score,
    section: String,
    instruments: Vec<String>,
) -> Result<Outcome, EditError> {
    section_mut(score, &section)?.hidden_instruments = instruments;
    Ok(Outcome::default())
}

pub(super) fn move_entry(score: &mut Score, from: usize, to: usize) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let n = score.arrangement.len();
    if from >= n {
        return Err(EditError::NoEntry(from));
    }
    if to >= n {
        return Err(EditError::NoEntry(to));
    }
    let entry = score.arrangement.remove(from);
    score.arrangement.insert(to, entry);
    out.entry = Some(to);
    Ok(out)
}

pub(super) fn remove_entry(score: &mut Score, index: usize) -> Result<Outcome, EditError> {
    if index >= score.arrangement.len() {
        return Err(EditError::NoEntry(index));
    }
    let entry = score.arrangement.remove(index);
    if !score
        .arrangement
        .iter()
        .any(|e| e.section_id == entry.section_id)
    {
        score.sections.shift_remove(&entry.section_id);
        for section in score.sections.values_mut() {
            if section.ending_of.as_deref() == Some(&entry.section_id) {
                section.ending_of = None;
                section.ending_number = None;
            }
        }
    }
    Ok(Outcome::default())
}

pub(super) fn linked_repeat(score: &mut Score, index: usize) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let source = score
        .arrangement
        .get(index)
        .ok_or(EditError::NoEntry(index))?
        .section_id
        .clone();
    let entry = new_entry(score, &source);
    score.arrangement.insert(index + 1, entry);
    out.entry = Some(index + 1);
    out.section = Some(source);
    Ok(out)
}

pub(super) fn duplicate(score: &mut Score, index: usize) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let entry = score
        .arrangement
        .get(index)
        .ok_or(EditError::NoEntry(index))?
        .clone();
    let mut section = score.sections[&entry.section_id].clone();
    if let Some(lyrics) = entry.lyrics {
        section.lyrics = lyrics;
    }
    // An ending's copy is the next ending of the same section.
    if let Some(base) = section.ending_of.clone() {
        let added = add_ending(score, &base)?;
        let id = added.section.clone().expect("an ending");
        let new = section_mut(score, &id)?;
        section.name = std::mem::take(&mut new.name);
        section.ending_number = new.ending_number;
        *new = section;
        return Ok(added);
    }
    let endings = endings_of(score, &entry.section_id);
    section.name = copy_name(score, &section.name);
    let id = unique_section_id(score, &section.name);
    score.sections.insert(id.clone(), section);
    // A section with endings is copied with them, after its last
    // ending.
    let at = score
        .arrangement
        .iter()
        .rposition(|e| endings.contains(&e.section_id))
        .map_or(index + 1, |i| i + 1);
    let new = new_entry(score, &id);
    score.arrangement.insert(at, new);
    for ending in &endings {
        let content = score.sections[ending].clone();
        let added = add_ending(score, &id)?;
        let new_id = added.section.expect("an ending");
        let new = section_mut(score, &new_id)?;
        let mut content = content;
        content.name = std::mem::take(&mut new.name);
        content.ending_of = Some(id.clone());
        content.ending_number = new.ending_number;
        *new = content;
    }
    out.section = Some(id);
    out.entry = Some(at);
    Ok(out)
}

pub(super) fn make_independent(score: &mut Score, index: usize) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let entry = score
        .arrangement
        .get(index)
        .ok_or(EditError::NoEntry(index))?
        .clone();
    let mut section = score
        .sections
        .get(&entry.section_id)
        .ok_or_else(|| EditError::NoSection(entry.section_id.clone()))?
        .clone();
    if let Some(lyrics) = entry.lyrics {
        section.lyrics = lyrics;
    }
    section.name = copy_name(score, &section.name);
    let id = unique_section_id(score, &section.name);
    score.sections.insert(id.clone(), section);
    let e = &mut score.arrangement[index];
    e.section_id = id.clone();
    e.lyrics = None;
    out.section = Some(id);
    out.entry = Some(index);
    Ok(out)
}

/// How many empty bars a new section starts with.
pub const NEW_SECTION_BARS: usize = 4;

/// For a section that holds only rests, the staff that holds them and how
/// many bars they fill after the pick-up.
fn rests_only(section: &Section) -> Option<(String, usize)> {
    let mut events = section
        .staves
        .iter()
        .flat_map(|(id, c)| c.voices.iter().flatten().map(move |e| (id, e)));
    if events.clone().next().is_none() || events.clone().any(|(_, e)| !e.notes.is_empty()) {
        return None;
    }
    if !section.lyrics.is_empty() || !section.lines.is_empty() {
        return None;
    }
    let (staff, _) = events.clone().next()?;
    let staff = staff.clone();
    let end = events
        .by_ref()
        .map(|(_, e)| e.at + e.dur)
        .max()
        .unwrap_or(Fraction::ZERO);
    let start = section.pickup.unwrap_or(Fraction::ZERO);
    let bar = section.time.bar_length();
    let mut bars = 1;
    while start + bar * bars < end {
        bars += 1;
    }
    Some((staff, bars as usize))
}

pub(super) fn new_entry(score: &Score, section: &str) -> ArrangementEntry {
    let id = unique_in(
        score.arrangement.iter().map(|e| e.id.as_str()),
        "a",
        score.arrangement.len() + 1,
    );
    ArrangementEntry {
        id,
        section_id: section.to_owned(),
        lyrics: None,
        extra: Default::default(),
    }
}

/// "Chorus" becomes "Chorus 2", "Chorus 2" becomes "Chorus 3", skipping names in use.
fn copy_name(score: &Score, name: &str) -> String {
    let stem = match name.rsplit_once(' ') {
        Some((stem, n)) if n.parse::<u32>().is_ok() => stem,
        _ => name,
    };
    (2..)
        .map(|n| format!("{stem} {n}"))
        .find(|candidate| !score.sections.values().any(|s| s.name == *candidate))
        .expect("some name is free")
}

/// An empty section with the key, time and tempo of `template`.
pub fn empty_section(name: &str, template: Option<&Section>) -> Section {
    let (key, time, tempo) = match template {
        Some(t) => {
            // The key and time in force at the end of the template.
            let key = t
                .key_changes
                .iter()
                .max_by_key(|c| c.at)
                .map_or(t.key.clone(), |c| c.key.clone());
            let time = t
                .time_changes
                .iter()
                .max_by_key(|c| c.at)
                .map_or(&t.time, |c| &c.time)
                .clone();
            (key, time, None)
        }
        None => (Key::default(), TimeSignature::new(4, 4).into(), None),
    };
    Section {
        name: name.to_owned(),
        pickup: None,
        key,
        time,
        tempo,
        key_changes: Vec::new(),
        time_changes: Vec::new(),
        tempo_changes: Vec::new(),
        irregular_bars: Vec::new(),
        instrument_changes: Vec::new(),
        barlines: Vec::new(),
        rehearsal_marks: Vec::new(),
        texts: Vec::new(),
        hidden_instruments: Vec::new(),
        staves: Default::default(),
        chord_symbols: Vec::new(),
        lines: Vec::new(),
        lyrics: Vec::new(),
        ending_of: None,
        ending_number: None,
        extra: Default::default(),
    }
}
