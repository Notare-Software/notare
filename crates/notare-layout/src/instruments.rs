//! The names written where a player changes instrument: "To Piccolo" once their
//! last note before the change is over, and "Piccolo" where it starts.

use std::ops::Range;

use notare_model::{Fraction, InstrumentInUse};

use crate::prepare::{BarPlan, StaffRef};

/// A name written above a staff for a change of instrument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstrumentName {
    /// The first staff of the player's instrument.
    pub staff: String,
    /// Section time in its bar.
    pub at: Fraction,
    pub text: String,
    /// It stands where the score stores a change. The way back to the
    /// player's own instrument at the start of a section is not stored.
    pub stored: bool,
}

/// A change of instrument, in the order the music is played.
struct Change<'a> {
    /// Its bar, and the position in it.
    at: Place,
    to: InstrumentInUse<'a>,
    stored: bool,
}

/// A bar, and a position in its section.
type Place = (usize, Fraction);

/// Names every change of instrument in the order the music is played. The
/// warning before it is for the player, so it is left out unless the part is
/// their own.
pub(crate) fn name(bars: &mut [BarPlan<'_>], staves: &[StaffRef<'_>], own_part: bool) {
    for (s, staff) in staves.iter().enumerate().filter(|s| s.1.first_of_inst) {
        let own = s..s + staff.inst_staves;
        let mut now = InstrumentInUse::from(staff.inst);
        for change in changes(bars, staff, &own, own_part) {
            if change.to == now {
                continue;
            }
            now = change.to;
            // Where their last note is over, or the start when there is none.
            let free = played(bars, own.clone(), (0, bars[0].start()), change.at);
            let free = free.unwrap_or((0, bars[0].start()));
            let mut write = |(b, at): Place, text, stored| {
                bars[b].names.push(InstrumentName {
                    staff: staff.staff.id.clone(),
                    at,
                    text,
                    stored,
                });
            };
            if own_part && free < change.at {
                write(free, format!("To {}", now.name), false);
            }
            write(change.at, now.name.to_owned(), change.stored);
        }
    }
}

/// The changes to write for a player. An instrument that is put down again
/// before a note is played on it is left out: a section without notes starts
/// on the player's own instrument, but they need not take it up. In the score,
/// a change that is stored is always there, to be selected.
fn changes<'a>(
    bars: &[BarPlan<'a>],
    staff: &StaffRef<'a>,
    own: &Range<usize>,
    own_part: bool,
) -> Vec<Change<'a>> {
    let mut all: Vec<Change<'a>> = Vec::new();
    let mut now = InstrumentInUse::from(staff.inst);
    for (b, bar) in bars.iter().enumerate() {
        for (at, stored) in places(bar, staff) {
            let to = bar.section.instrument_at(staff.inst, at);
            if to != now {
                now = to;
                let at = (b, at);
                all.push(Change { at, to, stored });
            }
        }
    }
    let end = (bars.len(), Fraction::ZERO);
    let next: Vec<Place> = all.iter().skip(1).map(|c| c.at).chain([end]).collect();
    let mut next = next.into_iter();
    all.retain(|change| {
        let next = next.next().unwrap_or(end);
        let stays = change.stored && (!own_part || next == end);
        stays || played(bars, own.clone(), change.at, next).is_some()
    });
    all
}

/// Where the player's instrument may change in a bar, and whether the score
/// stores a change there.
fn places(bar: &BarPlan<'_>, staff: &StaffRef<'_>) -> Vec<(Fraction, bool)> {
    let stored = bar.section.instrument_changes.iter();
    let mut at: Vec<_> = stored
        .filter(|c| c.instrument == staff.inst.id)
        .filter(|c| c.at >= bar.start() && c.at < bar.end())
        .map(|c| (c.at, true))
        .collect();
    if bar.section_start && at.iter().all(|c| c.0 != bar.start()) {
        at.push((bar.start(), false));
    }
    at.sort();
    at.dedup();
    at
}

/// Where the last note that starts from `from` and before `to` is over.
/// `None` when there is none.
fn played(bars: &[BarPlan<'_>], own: Range<usize>, from: Place, to: Place) -> Option<Place> {
    let last = to.0.min(bars.len() - 1);
    (from.0..=last).rev().find_map(|b| {
        let events = bars[b].cells[own.clone()].iter().flatten();
        let end = events
            .filter(|ev| !ev.is_rest() && (b, ev.at) >= from && (b, ev.at) < to)
            .map(|ev| ev.at + ev.dur)
            .max()?;
        if end < bars[b].end() {
            return Some((b, end));
        }
        let next = bars.get(b + 1).map(|next| (b + 1, next.start()));
        Some(next.unwrap_or((b, end)))
    })
}
