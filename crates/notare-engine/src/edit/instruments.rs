//! A player who takes another instrument for part of a section.

use notare_model::{
    Clef, ClefChange, Fraction, Instrument, InstrumentChange, InstrumentInUse, Score, Section,
    StaffType,
};

use super::{EditError, Outcome, passage};

/// Whether every staff of an instrument is an ordinary one. Tab and drum
/// staves belong to their instrument.
fn all_standard(instrument: &Instrument) -> bool {
    let staves = &instrument.staves;
    staves.iter().all(|s| s.staff_type == StaffType::Standard)
}

/// Whether the player of one instrument can change to another: both have the
/// same number of staves, with no tab or drum staff.
pub fn can_change(player: &Instrument, to: &Instrument) -> bool {
    all_standard(player) && all_standard(to) && player.staves.len() == to.staves.len()
}

/// Puts a clef on a staff at a position, or takes away the change there when
/// it is the clef in force already.
fn put_clef(section: &mut Section, staff: &str, start: Clef, at: Fraction, clef: Clef) {
    let before = if at.is_zero() {
        start
    } else {
        section.clef_at(staff, start, just_before(at))
    };
    if clef != before {
        section.staves.entry(staff.to_owned()).or_default();
    }
    let Some(content) = section.staves.get_mut(staff) else {
        return;
    };
    let changes = &mut content.clef_changes;
    changes.retain(|c| c.at != at || clef != before && c.clef == clef);
    if clef != before && changes.iter().all(|c| c.at != at) {
        changes.push(ClefChange {
            at,
            clef,
            extra: Default::default(),
        });
        changes.sort_by_key(|c| c.at);
    }
}

/// Just before a position, where what a change at it replaces is in force.
fn just_before(at: Fraction) -> Fraction {
    at - Fraction::new(1, 1024)
}

/// The clef in force on each staff of an instrument at a position.
fn clefs_at(section: &Section, player: &Instrument, at: Fraction) -> Vec<Clef> {
    let staves = player.staves.iter();
    staves.map(|s| section.clef_at(&s.id, s.clef, at)).collect()
}

fn put_clefs(section: &mut Section, player: &Instrument, at: Fraction, clefs: &[Clef]) {
    for (staff, clef) in player.staves.iter().zip(clefs) {
        put_clef(section, &staff.id, staff.clef, at, *clef);
    }
}

/// The stored change in force at a position, or one back to the player's own
/// instrument, moved to `to`.
fn change_in_force(
    section: &Section,
    player: &Instrument,
    at: Fraction,
    to: Fraction,
) -> InstrumentChange {
    let stored = section
        .instrument_changes
        .iter()
        .filter(|c| c.instrument == player.id && c.at <= at)
        .max_by_key(|c| c.at);
    match stored {
        Some(change) => InstrumentChange {
            at: to,
            ..change.clone()
        },
        None => InstrumentChange::to_instrument(to, &player.id, player),
    }
}

/// Gives a player another instrument from `at`, until `until` or the end of
/// the section. With no instrument, takes away the change at `at`.
pub(super) fn change_instrument(
    score: &mut Score,
    section: String,
    player: String,
    at: Fraction,
    until: Option<Fraction>,
    to: Option<Instrument>,
) -> Result<Outcome, EditError> {
    let Some(inst) = score.instruments.iter().find(|i| i.id == player) else {
        return Err(EditError::NotFound(player));
    };
    let inst = inst.clone();
    let Some(s) = score.sections.get_mut(&section) else {
        return Err(EditError::NoSection(section));
    };
    if to.as_ref().is_some_and(|to| !can_change(&inst, to)) {
        return Err(EditError::Invalid(
            "a player can only change to an instrument with as many staves, \
             and no tab or drum staff",
        ));
    }
    let length = passage::next_bar_start(s);
    if at < Fraction::ZERO || at >= length {
        return Err(EditError::Invalid(
            "an instrument change must be inside the section",
        ));
    }
    if until.is_some_and(|until| until <= at) {
        return Err(EditError::Invalid("the passage has no length"));
    }
    let own = |c: &InstrumentChange| c.instrument == inst.id;
    // Where the music after this change starts: at the end of the passage, or
    // at the next change. It keeps its instrument and its clef.
    let next = s.instrument_changes.iter().filter(|c| own(c) && c.at > at);
    let end = match until.filter(|_| to.is_some()) {
        Some(until) => Some(until).filter(|u| *u < length),
        None => next.map(|c| c.at).min(),
    };
    let after = end.map(|end| (end, change_in_force(s, &inst, end, end)));
    let clefs_after = end.map(|end| clefs_at(s, &inst, end));
    let open_end = until.is_some() && end.is_none();
    s.instrument_changes.retain(|c| {
        let replaced = c.at >= at && end.map_or(open_end || c.at == at, |end| c.at <= end);
        !(own(c) && replaced)
    });
    match to {
        Some(to) => {
            let clefs: Vec<Clef> = to.staves.iter().map(|s| s.clef).collect();
            let change = InstrumentChange::to_instrument(at, &inst.id, &to);
            s.instrument_changes.push(change);
            put_clefs(s, &inst, at, &clefs);
        }
        None => {
            for staff in &inst.staves {
                if let Some(content) = s.staves.get_mut(&staff.id) {
                    content.clef_changes.retain(|c| c.at != at);
                }
            }
        }
    }
    if let (Some((end, after)), Some(clefs)) = (after, clefs_after) {
        s.instrument_changes.push(after);
        put_clefs(s, &inst, end, &clefs);
    }
    drop_unneeded(s, &inst);
    Ok(Outcome::default())
}

/// Sorts the changes of a section, and drops the player's changes to what
/// they have already, with a clef they brought.
fn drop_unneeded(section: &mut Section, player: &Instrument) {
    section.instrument_changes.sort_by_key(|c| c.at);
    let changes = std::mem::take(&mut section.instrument_changes);
    let mut kept: Vec<InstrumentChange> = Vec::with_capacity(changes.len());
    for change in changes {
        let last = kept.iter().rfind(|c| c.instrument == player.id);
        let now = last.map_or_else(|| InstrumentInUse::from(player), Into::into);
        if change.instrument != player.id || now != InstrumentInUse::from(&change) {
            kept.push(change);
        } else {
            let clefs = clefs_at(section, player, change.at);
            put_clefs(section, player, change.at, &clefs);
        }
    }
    section.instrument_changes = kept;
}

/// The changes back to their own instrument that deleting `[from, to)` would
/// lose, so that the music after it stays on the instrument it was on.
pub(super) fn ways_back(
    players: &[Instrument],
    section: &Section,
    from: Fraction,
    to: Fraction,
) -> Vec<(Instrument, Vec<Clef>)> {
    let own = |player: &Instrument, at| section.instrument_at(player, at) == player.into();
    if from <= Fraction::ZERO || to >= passage::next_bar_start(section) {
        return Vec::new();
    }
    players
        .iter()
        .filter(|p| !own(p, just_before(from)) && own(p, to))
        .map(|p| (p.clone(), clefs_at(section, p, to)))
        .collect()
}

/// Puts those changes back where the deleted music was, and drops the ones
/// that have nothing to come back from any more.
pub(super) fn put_back(
    players: &[Instrument],
    section: &mut Section,
    at: Fraction,
    back: Vec<(Instrument, Vec<Clef>)>,
) {
    for (player, clefs) in back {
        let change = InstrumentChange::to_instrument(at, &player.id, &player);
        section.instrument_changes.push(change);
        put_clefs(section, &player, at, &clefs);
    }
    for player in players {
        drop_unneeded(section, player);
    }
}

/// Brings the instruments in use at `at` in one section to the start of
/// `target`, which goes on from there: at `start` in it.
pub(super) fn carry(
    players: &[Instrument],
    source: &Section,
    at: Fraction,
    target: &mut Section,
    start: Fraction,
) {
    for player in players {
        let there = target
            .instrument_changes
            .iter()
            .any(|c| c.instrument == player.id && c.at == start);
        if there || source.instrument_at(player, at) == target.instrument_at(player, start) {
            continue;
        }
        let change = change_in_force(source, player, at, start);
        target.instrument_changes.push(change);
        put_clefs(target, player, start, &clefs_at(source, player, at));
        drop_unneeded(target, player);
    }
}
