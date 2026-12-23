//! Commands on the whole score: its information, instruments and views.

use notare_model::{Instrument, InstrumentInUse, Score, View};

use super::command::InfoField;
use super::lookup::{slug, unique_id};
use super::place::{forget_events, pad_bars};
use super::sections::NEW_SECTION_BARS;
use super::{EditError, Outcome};

pub(super) fn set_info(
    score: &mut Score,
    field: InfoField,
    value: Option<String>,
) -> Result<Outcome, EditError> {
    let value = value.filter(|v| !v.trim().is_empty());
    let info = &mut score.info;
    *match field {
        InfoField::Title => &mut info.title,
        InfoField::Subtitle => &mut info.subtitle,
        InfoField::Composer => &mut info.composer,
        InfoField::Arranger => &mut info.arranger,
        InfoField::Lyricist => &mut info.lyricist,
        InfoField::Copyright => &mut info.copyright,
        InfoField::Dedication => &mut info.dedication,
    } = value;
    Ok(Outcome::default())
}

pub(super) fn add_instrument(
    score: &mut Score,
    mut instrument: Instrument,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let base = if instrument.id.is_empty() {
        format!("i-{}", slug(&instrument.name))
    } else {
        instrument.id.clone()
    };
    instrument.id = unique_id(score, &base, &[]);
    let mut taken = vec![instrument.id.clone()];
    let mut renamed = Vec::new();
    for (n, staff) in instrument.staves.iter_mut().enumerate() {
        let base = format!("s-{}{}", slug(&instrument.name), staff_suffix(n));
        let id = unique_id(score, &base, &taken);
        renamed.push((std::mem::replace(&mut staff.id, id.clone()), id.clone()));
        taken.push(id);
    }
    for staff in &mut instrument.staves {
        if let Some(followed) = &mut staff.follows
            && let Some((_, id)) = renamed.iter().find(|(old, _)| old == followed)
        {
            followed.clone_from(id);
        }
    }
    out.id = Some(instrument.id.clone());
    // Sections with no music yet (a blank score's first section) get
    // their four empty bars on the new instrument's first staff.
    let staff = instrument.staves.iter().find(|s| s.follows.is_none());
    if let Some(staff) = staff.map(|s| s.id.clone()) {
        for section in score.sections.values_mut() {
            let empty = section
                .staves
                .values()
                .all(|c| c.voices.iter().all(Vec::is_empty));
            if empty {
                pad_bars(section, &staff, NEW_SECTION_BARS);
            }
        }
    }
    score.instruments.push(instrument);
    Ok(out)
}

/// Removes what the sections hold for a staff that is gone.
pub(super) fn forget_staff(score: &mut Score, staff: &str) {
    for section in score.sections.values_mut() {
        if let Some(content) = section.staves.shift_remove(staff) {
            let gone: Vec<String> = content
                .voices
                .iter()
                .flatten()
                .map(|e| e.id.clone())
                .collect();
            forget_events(section, &gone);
        }
        section.texts.retain(|t| t.staff.as_deref() != Some(staff));
    }
}

pub(super) fn remove_instrument(score: &mut Score, id: String) -> Result<Outcome, EditError> {
    let index = score
        .instruments
        .iter()
        .position(|i| i.id == id)
        .ok_or_else(|| EditError::NotFound(id.clone()))?;
    let inst = score.instruments.remove(index);
    for staff in &inst.staves {
        forget_staff(score, &staff.id);
    }
    for section in score.sections.values_mut() {
        section.hidden_instruments.retain(|i| *i != id);
    }
    for view in &mut score.views {
        view.instruments.retain(|i| *i != id);
    }
    for bracket in &mut score.brackets {
        bracket.instruments.retain(|i| *i != id);
    }
    score.brackets.retain(|b| !b.instruments.is_empty());
    Ok(Outcome::default())
}

pub(super) fn move_instrument(
    score: &mut Score,
    from: usize,
    to: usize,
) -> Result<Outcome, EditError> {
    let n = score.instruments.len();
    if from >= n || to >= n {
        return Err(EditError::Invalid("no such instrument position"));
    }
    let inst = score.instruments.remove(from);
    score.instruments.insert(to, inst);
    Ok(Outcome::default())
}

pub(super) fn rename_instrument(
    score: &mut Score,
    id: String,
    name: String,
    short_name: Option<String>,
) -> Result<Outcome, EditError> {
    let inst = score
        .instruments
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| EditError::NotFound(id.clone()))?;
    let before = inst.clone();
    inst.name = name;
    inst.short_name = short_name.filter(|s| !s.is_empty());
    // A change back to it has the new name too.
    for section in score.sections.values_mut() {
        for change in &mut section.instrument_changes {
            if change.instrument == id && InstrumentInUse::from(&*change) == (&before).into() {
                change.name.clone_from(&inst.name);
                change.short_name.clone_from(&inst.short_name);
            }
        }
    }
    Ok(Outcome::default())
}

pub(super) fn add_view(
    score: &mut Score,
    name: String,
    instruments: Vec<String>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let id = unique_id(score, &format!("v-{}", slug(&name)), &[]);
    score.views.push(View {
        id: id.clone(),
        name,
        instruments: in_score_order(score, instruments),
        extra: Default::default(),
    });
    out.id = Some(id);
    Ok(out)
}

pub(super) fn rename_view(
    score: &mut Score,
    id: String,
    name: String,
) -> Result<Outcome, EditError> {
    view_mut(score, &id)?.name = name;
    Ok(Outcome::default())
}

pub(super) fn set_view_instruments(
    score: &mut Score,
    id: String,
    instruments: Vec<String>,
) -> Result<Outcome, EditError> {
    let instruments = in_score_order(score, instruments);
    view_mut(score, &id)?.instruments = instruments;
    Ok(Outcome::default())
}

pub(super) fn remove_view(score: &mut Score, id: String) -> Result<Outcome, EditError> {
    let before = score.views.len();
    score.views.retain(|v| v.id != id);
    if score.views.len() == before {
        return Err(EditError::NotFound(id));
    }
    Ok(Outcome::default())
}

fn in_score_order(score: &Score, instruments: Vec<String>) -> Vec<String> {
    score
        .instruments
        .iter()
        .filter(|i| instruments.contains(&i.id))
        .map(|i| i.id.clone())
        .collect()
}

fn view_mut<'a>(score: &'a mut Score, id: &str) -> Result<&'a mut View, EditError> {
    score
        .views
        .iter_mut()
        .find(|v| v.id == id)
        .ok_or_else(|| EditError::NotFound(id.to_owned()))
}

fn staff_suffix(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("-{}", n + 1)
    }
}
