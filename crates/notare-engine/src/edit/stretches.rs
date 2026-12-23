//! Commands on bars and passages. They check what is asked for; [`super::passage`]
//! does the work.

use notare_model::{Fraction, IrregularBar, Score, Section};

use super::command::{Loc, Passage};
use super::drums::check_notes_fit;
use super::lookup::{check_own_music, check_staff, follows, section_mut};
use super::place::{place, shift_after};
use super::{EditError, Outcome, instruments, passage};
use crate::bars;

pub(super) fn add_bar(
    score: &mut Score,
    section: String,
    staff: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_own_music(score, &staff)?;
    let s = section_mut(score, &section)?;
    let at = passage::next_bar_start(s);
    let len = bars::time_at(s, at).bar_length();
    let loc = Loc {
        section: section.clone(),
        staff,
        voice: 0,
    };
    let (id, end) = place(s, &loc, at, len, Vec::new());
    out.event = Some((section, id));
    out.next_at = Some(end);
    Ok(out)
}

pub(super) fn insert_bar(
    score: &mut Score,
    section: String,
    at: Fraction,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let s = section_mut(score, &section)?;
    // Notes never cross a bar start, so nothing needs cutting.
    let len = bars::time_at(s, at).bar_length();
    shift_after(s, at, len);
    out.next_at = Some(at);
    Ok(out)
}

pub(super) fn insert_irregular_bar(
    score: &mut Score,
    section: String,
    staff: String,
    at: Fraction,
    length: Fraction,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_own_music(score, &staff)?;
    if length <= Fraction::ZERO || length > Fraction::new(16, 1) {
        return Err(EditError::Invalid("a bar cannot have this length"));
    }
    let s = section_mut(score, &section)?;
    let at = at.max(s.pickup.unwrap_or(Fraction::ZERO));
    let last = at >= bars::section_length(s);
    let at = if last { passage::next_bar_start(s) } else { at };
    if !last {
        // Notes never cross a bar start, so nothing needs cutting.
        shift_after(s, at, length);
    }
    s.irregular_bars.push(IrregularBar {
        at,
        length,
        extra: Default::default(),
    });
    if last {
        let loc = Loc {
            section: section.clone(),
            staff,
            voice: 0,
        };
        let (id, _) = place(s, &loc, at, length, Vec::new());
        out.event = Some((section, id));
    }
    out.next_at = Some(at);
    Ok(out)
}

pub(super) fn delete_bars(
    score: &mut Score,
    section: String,
    from: Fraction,
    to: Fraction,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if to <= from {
        return Err(EditError::Invalid("nothing to delete"));
    }
    let before = score.sections.get(&section);
    let players = score.instruments.clone();
    let back = before.map(|s| instruments::ways_back(&players, s, from, to));
    let s = section_mut(score, &section)?;
    passage::delete_bars(s, &section, from, to);
    instruments::put_back(&players, s, from, back.unwrap_or_default());
    out.next_at = Some(from);
    Ok(out)
}

pub(super) fn flip(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    lines: Vec<String>,
) -> Result<Outcome, EditError> {
    passage::flip(score, &section, &events, &lines)?;
    Ok(Outcome::default())
}

pub(super) fn swap_voices(
    score: &mut Score,
    section: String,
    staff: String,
    from: Fraction,
    to: Fraction,
) -> Result<Outcome, EditError> {
    check_own_music(score, &staff)?;
    let s = section_mut(score, &section)?;
    passage::swap_voices(s, &staff, from, to);
    Ok(Outcome::default())
}

pub(super) fn move_to_staff(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    staff: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_own_music(score, &staff)?;
    let s = section_mut(score, &section)?;
    passage::move_to_staff(s, &section, &events, &staff)?;
    check_notes_fit(score, &section, &staff)?;
    out.event = events.first().map(|e| (section.clone(), e.clone()));
    Ok(out)
}

pub(super) fn copy_passage(
    score: &mut Score,
    passage: Passage,
    to_section: String,
    to_staves: Vec<String>,
    at: Fraction,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if passage.to <= passage.from {
        return Err(EditError::Invalid("nothing to copy"));
    }
    if passage.staves.len() != to_staves.len() {
        return Err(EditError::Invalid("one target staff per staff copied"));
    }
    for staff in passage.staves.iter().chain(&to_staves) {
        check_staff(score, staff)?;
    }
    let source = section_mut(score, &passage.section)?.clone();
    let first = passage::copy(score, &source, &passage, &to_section, &to_staves, at)?;
    for staff in &to_staves {
        check_notes_fit(score, &to_section, staff)?;
    }
    out.event = first.map(|id| (to_section.clone(), id));
    out.next_at = Some(at + (passage.to - passage.from));
    Ok(out)
}

pub(super) fn paste_passage(
    score: &mut Score,
    source: Box<Section>,
    passage: Passage,
    to_section: String,
    to_staves: Vec<String>,
    at: Fraction,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if passage.to <= passage.from {
        return Err(EditError::Invalid("nothing to paste"));
    }
    if passage.staves.len() != to_staves.len() {
        return Err(EditError::Invalid("one target staff per staff copied"));
    }
    for staff in &to_staves {
        check_staff(score, staff)?;
    }
    let first = passage::copy(score, &source, &passage, &to_section, &to_staves, at)?;
    for staff in &to_staves {
        check_notes_fit(score, &to_section, staff)?;
    }
    out.event = first.map(|id| (to_section.clone(), id));
    out.next_at = Some(at + (passage.to - passage.from));
    Ok(out)
}

pub(super) fn clear_passage(score: &mut Score, mut passage: Passage) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if passage.to <= passage.from {
        return Err(EditError::Invalid("nothing to delete"));
    }
    for staff in &passage.staves {
        check_staff(score, staff)?;
    }
    passage.staves.retain(|s| !follows(score, s));
    passage::clear(section_mut(score, &passage.section)?, &passage);
    out.next_at = Some(passage.from);
    Ok(out)
}
