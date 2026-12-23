//! Alternate endings: sections that end another section, side by side.

use notare_model::{Fraction, Score};

use super::command::Passage;
use super::lookup::{section_mut, unique_section_id};
use super::sections::{empty_section, new_entry};
use super::{EditError, Outcome, instruments, passage};
use crate::bars;

pub(super) fn add_alternate_ending(
    score: &mut Score,
    section: String,
) -> Result<Outcome, EditError> {
    let first = add_ending(score, &section)?;
    if endings_of(score, &section).len() < 2 {
        add_ending(score, &section)?;
    }
    Ok(first)
}

pub(super) fn endings_from_bars(
    score: &mut Score,
    section: String,
    from: Fraction,
    count: u32,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if count < 2 {
        return Err(EditError::Invalid("make at least two endings"));
    }
    let base = score
        .sections
        .get(&section)
        .ok_or_else(|| EditError::NoSection(section.clone()))?
        .clone();
    if base.ending_of.is_some() {
        return Err(EditError::Invalid("an ending cannot have its own endings"));
    }
    if score
        .sections
        .values()
        .any(|s| s.ending_of.as_deref() == Some(&section))
    {
        return Err(EditError::Invalid("this section already has endings"));
    }
    let end = bars::section_length(&base);
    if from <= Fraction::ZERO || from >= end {
        return Err(EditError::Invalid(
            "select the last bars, leaving at least one bar before them",
        ));
    }
    let staves: Vec<String> = score
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .filter(|id| base.staves.contains_key(id))
        .collect();
    let passage = Passage {
        section: section.clone(),
        staves: staves.clone(),
        voice: None,
        from,
        to: end,
    };
    let players = score.instruments.clone();
    let mut first = None;
    for _ in 0..count {
        let added = add_ending(score, &section)?;
        let id = added.section.expect("an ending");
        if !staves.is_empty() {
            passage::copy(score, &base, &passage, &id, &staves, Fraction::ZERO)?;
        }
        let ending = section_mut(score, &id)?;
        for c in base
            .chord_symbols
            .iter()
            .filter(|c| c.at >= from && c.at < end)
        {
            let mut c = c.clone();
            c.at = c.at - from;
            ending.chord_symbols.push(c);
        }
        for b in base.irregular_bars.iter().filter(|b| b.at >= from) {
            let mut b = b.clone();
            b.at = b.at - from;
            ending.irregular_bars.push(b);
        }
        for c in base.instrument_changes.iter().filter(|c| c.at >= from) {
            let mut c = c.clone();
            c.at = c.at - from;
            ending.instrument_changes.push(c);
        }
        instruments::carry(&players, &base, from, ending, Fraction::ZERO);
        first.get_or_insert((id, added.entry));
    }
    let s = section_mut(score, &section)?;
    passage::delete_bars(s, &section, from, end);
    if let Some((id, entry)) = first {
        out.section = Some(id);
        out.entry = entry;
    }
    Ok(out)
}

/// Adds one alternate ending after a section's last ending (with a linked
/// repeat of the section before it), or right after the section.
pub(super) fn add_ending(score: &mut Score, section: &str) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let section = section.to_owned();
    let base = score
        .sections
        .get(&section)
        .ok_or_else(|| EditError::NoSection(section.clone()))?
        .clone();
    if base.ending_of.is_some() {
        return Err(EditError::Invalid("an ending cannot have its own endings"));
    }
    let endings: Vec<String> = score
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(&section))
        .map(|(id, _)| id.clone())
        .collect();
    let number = endings.len() as u32 + 1;
    let mut ending = empty_section(&format!("Ending {number}"), Some(&base));
    ending.pickup = None;
    ending.tempo = None;
    ending.ending_of = Some(section.clone());
    ending.ending_number = Some(number);
    let id = unique_section_id(score, &format!("{} end{number}", base.name));
    score.sections.insert(id.clone(), ending);
    let last_ending = score
        .arrangement
        .iter()
        .rposition(|e| endings.contains(&e.section_id));
    let index = match last_ending {
        Some(i) => {
            let repeat = new_entry(score, &section);
            score.arrangement.insert(i + 1, repeat);
            i + 2
        }
        None => {
            let first = score
                .arrangement
                .iter()
                .position(|e| e.section_id == section);
            first.map_or(score.arrangement.len(), |i| i + 1)
        }
    };
    let entry = new_entry(score, &id);
    score.arrangement.insert(index, entry);
    out.section = Some(id);
    out.entry = Some(index);
    Ok(out)
}

/// Deletes an ending: its section, its entry, and the linked repeat of the
/// shared section that led into it; then renumbers the rest. A last
/// remaining ending is merged into the shared section or deleted.
pub(super) fn delete_ending(
    score: &mut Score,
    ending: &str,
    merge_last: bool,
) -> Result<Outcome, EditError> {
    let base = score
        .sections
        .get(ending)
        .ok_or_else(|| EditError::NoSection(ending.to_owned()))?
        .ending_of
        .clone()
        .ok_or(EditError::Invalid("not an alternate ending"))?;
    remove_ending_entries(score, &base, ending);
    score.sections.shift_remove(ending);
    let rest = endings_of(score, &base);
    for (n, id) in rest.iter().enumerate() {
        let s = score.sections.get_mut(id).expect("listed");
        let number = n as u32 + 1;
        if s.ending_number
            .is_some_and(|old| s.name == format!("Ending {old}"))
        {
            s.name = format!("Ending {number}");
        }
        s.ending_number = Some(number);
    }
    let mut out = Outcome::default();
    if let [last] = rest.as_slice() {
        if merge_last {
            merge_ending(score, &base, last)?;
        } else {
            remove_ending_entries(score, &base, last);
            score.sections.shift_remove(last);
        }
    }
    out.section = Some(base.clone());
    out.entry = score.arrangement.iter().position(|e| e.section_id == base);
    Ok(out)
}

/// Removes an ending's entries and, for each, the linked repeat of the
/// shared section that led into it (the one before it, or for the first
/// ending, the one after it).
fn remove_ending_entries(score: &mut Score, base: &str, ending: &str) {
    let is_ending = |score: &Score, i: usize| {
        score
            .arrangement
            .get(i)
            .and_then(|e| score.sections.get(&e.section_id))
            .is_some_and(|s| s.ending_of.as_deref() == Some(base))
    };
    let is_base = |score: &Score, i: usize| {
        score
            .arrangement
            .get(i)
            .is_some_and(|e| e.section_id == base)
    };
    while let Some(i) = score
        .arrangement
        .iter()
        .position(|e| e.section_id == ending)
    {
        score.arrangement.remove(i);
        if i >= 2 && is_base(score, i - 1) && is_ending(score, i - 2) {
            score.arrangement.remove(i - 1);
        } else if is_base(score, i) && is_ending(score, i + 1) {
            score.arrangement.remove(i);
        }
    }
}

/// Moves a last ending's music onto the end of its shared section and
/// deletes the ending.
fn merge_ending(score: &mut Score, base: &str, ending: &str) -> Result<(), EditError> {
    let source = score.sections[ending].clone();
    let len = bars::section_length(&source);
    let at = passage::next_bar_start(&score.sections[base]);
    let staves: Vec<String> = score
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .filter(|id| source.staves.contains_key(id))
        .collect();
    if !staves.is_empty() {
        let passage = Passage {
            section: ending.to_owned(),
            staves: staves.clone(),
            voice: None,
            from: Fraction::ZERO,
            to: len,
        };
        passage::copy(score, &source, &passage, base, &staves, at)?;
    }
    let players = score.instruments.clone();
    let target = section_mut(score, base)?;
    for c in &source.chord_symbols {
        let mut c = c.clone();
        c.at = c.at + at;
        target.chord_symbols.push(c);
    }
    for b in &source.irregular_bars {
        let mut b = b.clone();
        b.at = b.at + at;
        target.irregular_bars.push(b);
    }
    for c in &source.instrument_changes {
        let mut c = c.clone();
        c.at = c.at + at;
        target.instrument_changes.push(c);
    }
    instruments::carry(&players, &source, Fraction::ZERO, target, at);
    remove_ending_entries(score, base, ending);
    score.sections.shift_remove(ending);
    Ok(())
}

/// A section's alternate endings, first to last.
pub(super) fn endings_of(score: &Score, section: &str) -> Vec<String> {
    let mut endings: Vec<(u32, String)> = score
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(section))
        .map(|(id, s)| (s.ending_number.unwrap_or(0), id.clone()))
        .collect();
    endings.sort();
    endings.into_iter().map(|(_, id)| id).collect()
}
