//! Rests that are drawn but not stored. A bar with nothing in it shows a
//! whole rest, and a gap in the first voice shows rests that fill it. They
//! can be selected like stored rests: the selection holds a
//! [`gap_rest_id`], and [`NoteInput::on_gap_rest`] stores the rest only when
//! a key or button changes the score.

use notare_model::{Fraction, Score, Section};

use super::NoteInput;
use crate::bars;
use crate::edit::Document;

const PREFIX: &str = "gap:";

/// The id that stands for a rest filling a gap on a staff.
pub fn gap_rest_id(staff: &str, at: Fraction, dur: Fraction) -> String {
    format!(
        "{PREFIX}{}/{}:{}/{}:{staff}",
        at.num(),
        at.den(),
        dur.num(),
        dur.den()
    )
}

fn fraction(text: &str) -> Option<Fraction> {
    let (n, d) = text.split_once('/')?;
    let d = d.parse().ok().filter(|d| *d > 0)?;
    Some(Fraction::new(n.parse().ok()?, d))
}

/// The staff, start and length of the rest an id stands for, if that rest is
/// still there.
pub fn gap_rest(section: &Section, id: &str) -> Option<(String, Fraction, Fraction)> {
    let mut parts = id.strip_prefix(PREFIX)?.splitn(3, ':');
    let at = fraction(parts.next()?)?;
    let dur = fraction(parts.next()?)?;
    let staff = parts.next()?;
    bars::staff_gap_rests(section, staff)
        .iter()
        .any(|r| r.at == at && r.dur == dur)
        .then(|| (staff.to_owned(), at, dur))
}

/// Everything a voice shows, in order: its notes and stored rests, and in
/// the first voice the rests that fill its gaps. As (id, start, length).
pub(super) fn shown_events(
    section: &Section,
    staff: &str,
    voice: usize,
) -> Vec<(String, Fraction, Fraction)> {
    let mut out: Vec<_> = section
        .staves
        .get(staff)
        .and_then(|c| c.voices.get(voice))
        .into_iter()
        .flatten()
        .filter(|e| e.grace.is_none())
        .map(|e| (e.id.clone(), e.at, e.dur))
        .collect();
    if voice == 0 {
        out.extend(
            bars::staff_gap_rests(section, staff)
                .into_iter()
                .map(|r| (gap_rest_id(staff, r.at, r.dur), r.at, r.dur)),
        );
        out.sort_by_key(|e| e.1);
    }
    out
}

/// Where an event is and how long it lasts: a stored one, or a rest that
/// fills a gap. As (staff, voice, start, length).
pub fn extent(
    score: &Score,
    section: &str,
    event: &str,
) -> Option<(String, usize, Fraction, Fraction)> {
    let s = score.sections.get(section)?;
    if let Some((staff, at, dur)) = gap_rest(s, event) {
        return Some((staff, 0, at, dur));
    }
    let (staff, voice, i) = crate::edit::find_event(s, event)?;
    let e = &s.staves[&staff].voices[voice][i];
    let (at, dur) = (e.at, e.dur);
    Some((staff, voice, at, dur))
}

impl NoteInput {
    /// Runs a key or button. When a rest that only fills a gap is selected,
    /// it is a stored rest while `f` runs, and stays one only if `f` changed
    /// the score. Undo takes back both at once.
    pub(super) fn on_gap_rest<T>(
        &mut self,
        doc: &mut Document,
        f: impl FnOnce(&mut Self, &mut Document) -> T,
    ) -> T {
        let Some((section, id)) = self.selected.clone().filter(|(_, e)| e.starts_with(PREFIX))
        else {
            return f(self, doc);
        };
        let Some(held) = doc.hold_rest(&section, &id) else {
            // An edit elsewhere took the rest away.
            self.selected = None;
            return f(self, doc);
        };
        let stored = (section.clone(), held.event.clone());
        self.selected = Some(stored.clone());
        let out = f(self, doc);
        if !doc.release_rest(held) && self.selected.as_ref() == Some(&stored) {
            self.selected = Some((section, id));
        }
        out
    }
}
