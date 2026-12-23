//! Cue notes: showing a stretch of one staff in the part of another player.

use notare_model::{Cue, Fraction, Score, Section};

use super::lookup::{check_own_music, section_mut, unique_in};
use super::{EditError, Outcome};
use crate::bars;

/// The part of a stretch that is inside a section.
fn inside(
    section: &Section,
    at: Fraction,
    dur: Fraction,
) -> Result<(Fraction, Fraction), EditError> {
    let end = (at + dur).min(bars::section_length(section));
    let at = at.max(Fraction::ZERO);
    if end <= at {
        return Err(EditError::Invalid("a cue needs a stretch of the section"));
    }
    Ok((at, end - at))
}

/// Shows the music of `from` to the player of `staff`. One that meets a cue
/// from the same staff makes it longer.
pub(super) fn add_cue(
    score: &mut Score,
    section: String,
    staff: String,
    from: String,
    at: Fraction,
    dur: Fraction,
) -> Result<Outcome, EditError> {
    check_own_music(score, &staff)?;
    check_own_music(score, &from)?;
    if staff == from {
        return Err(EditError::Invalid("a cue comes from another staff"));
    }
    let s = section_mut(score, &section)?;
    let (mut at, mut dur) = inside(s, at, dur)?;
    let content = s.staves.entry(staff).or_default();
    let mut label = None;
    content.cues.retain(|c| {
        let meets = c.from == from && c.voice.is_none() && c.at <= at + dur && c.at + c.dur >= at;
        if meets {
            let end = (at + dur).max(c.at + c.dur);
            at = at.min(c.at);
            dur = end - at;
            label = label.take().or(c.label.clone());
        }
        !meets
    });
    let id = unique_in(content.cues.iter().map(|c| c.id.as_str()), "cue", 1);
    content.cues.push(Cue {
        id: id.clone(),
        at,
        dur,
        from,
        voice: None,
        label,
        extra: Default::default(),
    });
    content.cues.sort_by_key(|c| c.at);
    Ok(Outcome {
        id: Some(id),
        ..Default::default()
    })
}

/// The cue of a staff with an id.
fn cue_mut<'a>(section: &'a mut Section, staff: &str, id: &str) -> Result<&'a mut Cue, EditError> {
    let cues = section.staves.get_mut(staff).map(|c| &mut c.cues);
    let mut cues = cues.into_iter().flatten();
    cues.find(|c| c.id == id)
        .ok_or_else(|| EditError::NotFound(id.to_owned()))
}

/// Makes a cue show another stretch.
pub(super) fn set_cue_range(
    score: &mut Score,
    section: String,
    staff: String,
    id: String,
    at: Fraction,
    dur: Fraction,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    let (at, dur) = inside(s, at, dur)?;
    let cue = cue_mut(s, &staff, &id)?;
    (cue.at, cue.dur) = (at, dur);
    s.staves[&staff].cues.sort_by_key(|c| c.at);
    Ok(Outcome {
        id: Some(id),
        ..Default::default()
    })
}

/// Takes a cue away. The music it comes from stays.
pub(super) fn remove_cue(
    score: &mut Score,
    section: String,
    staff: String,
    id: String,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    cue_mut(s, &staff, &id)?;
    s.staves[&staff].cues.retain(|c| c.id != id);
    Ok(Outcome::default())
}
