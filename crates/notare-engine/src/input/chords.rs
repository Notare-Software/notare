//! Where the Chord Symbol popover stops as it moves along.

use notare_model::{Fraction, Score};

use super::{Loc, NoteInput, beats, rests};
use crate::bars;

impl NoteInput {
    /// The places Chord Symbols are typed at, going along one voice, in
    /// order. Every note and rest is one. An empty bar has two: its first
    /// beat and its middle one (beat 3 of 4/4, beat 2 of 3/4). Dorico's key
    /// map stops on every beat as well.
    pub fn chord_stops(&self, score: &Score, loc: &Loc) -> Vec<Fraction> {
        let Some(section) = score.sections.get(&loc.section) else {
            return Vec::new();
        };
        let events = rests::shown_events(section, &loc.staff, loc.voice);
        let mut stops: Vec<Fraction> = events.iter().map(|e| e.1).collect();
        for bar in bars::section_bars(section) {
            let mut beats = beats(&bar);
            beats.dedup();
            if self.prefs.profile.marks_at_caret() {
                stops.extend(beats);
                continue;
            }
            let mut inside = events
                .iter()
                .filter(|e| e.1 < bar.end() && bar.start < e.1 + e.2);
            // Nothing there, or one rest that fills the bar.
            let empty = match (inside.next(), inside.next()) {
                (None, _) => true,
                (Some((id, at, dur)), None) => {
                    *at == bar.start && *dur == bar.length && rests::is_rest(section, id)
                }
                _ => false,
            };
            if empty {
                stops.push(bar.start);
                stops.push(beats[beats.len() / 2]);
            }
        }
        stops.sort();
        stops.dedup();
        stops
    }
}
