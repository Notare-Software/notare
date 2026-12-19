//! The tempo map: when each moment of the song plays, at the written tempo.

use notare_model::{Fraction, Tempo};

use crate::PerformedEntry;
use crate::bars::section_length;

/// The tempo when a score sets none: quarter = 120.
pub const DEFAULT_BPM: f64 = 120.0;

/// Milliseconds per whole note for a tempo.
pub fn ms_per_whole(tempo: &Tempo) -> f64 {
    let beat = tempo.beat_unit.to_f64();
    if tempo.bpm > 0.0 && beat > 0.0 {
        60_000.0 / (tempo.bpm * beat)
    } else {
        default_ms_per_whole()
    }
}

fn default_ms_per_whole() -> f64 {
    60_000.0 / (DEFAULT_BPM * 0.25)
}

/// A point where the tempo is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoPoint {
    /// Position of the arrangement entry in performance order, from 0.
    pub entry: usize,
    /// Position in the entry's section.
    pub at: Fraction,
    /// Milliseconds from the start of the song.
    pub ms: f64,
    /// Milliseconds per whole note from here on.
    pub ms_per_whole: f64,
}

/// One arrangement entry on the time axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntrySpan {
    /// Length of the entry's section in whole notes.
    pub length: Fraction,
    /// Start in milliseconds from the start of the song.
    pub start_ms: f64,
    /// End in milliseconds.
    pub end_ms: f64,
}

/// When every moment of the song plays at the written tempo, including tempo
/// changes. A section without a tempo carries on at the tempo before it.
#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    /// Tempo points in performance order. The first is at the start of the song.
    pub points: Vec<TempoPoint>,
    /// Each entry's span, in performance order.
    pub entries: Vec<EntrySpan>,
}

impl TempoMap {
    /// Builds the tempo map for the arrangement.
    pub fn new(order: &[PerformedEntry<'_>]) -> TempoMap {
        let mut points: Vec<TempoPoint> = Vec::new();
        let mut entries = Vec::new();
        let mut current = default_ms_per_whole();
        let mut ms = 0.0;
        for (entry, performed) in order.iter().enumerate() {
            let section = performed.section;
            let length = section_length(section);
            let mut changes: Vec<(Fraction, f64)> = section
                .tempo
                .iter()
                .map(|t| (Fraction::ZERO, ms_per_whole(t)))
                .chain(
                    section
                        .tempo_changes
                        .iter()
                        .filter(|c| c.at >= Fraction::ZERO && c.at < length)
                        .map(|c| (c.at, ms_per_whole(&c.tempo))),
                )
                .collect();
            changes.sort_by_key(|c| c.0);
            if changes.first().is_none_or(|c| !c.0.is_zero()) {
                changes.insert(0, (Fraction::ZERO, current));
            }
            let start_ms = ms;
            for (i, &(at, rate)) in changes.iter().enumerate() {
                let next = changes.get(i + 1).map_or(length, |c| c.0);
                points.push(TempoPoint {
                    entry,
                    at,
                    ms,
                    ms_per_whole: rate,
                });
                ms += (next - at).to_f64() * rate;
                current = rate;
            }
            entries.push(EntrySpan {
                length,
                start_ms,
                end_ms: ms,
            });
        }
        TempoMap { points, entries }
    }

    /// Total length in milliseconds.
    pub fn total_ms(&self) -> f64 {
        self.entries.last().map_or(0.0, |e| e.end_ms)
    }

    /// Milliseconds from the start of the song to a position in an entry.
    pub fn ms_at(&self, entry: usize, at: Fraction) -> f64 {
        let point = self
            .points
            .iter()
            .rfind(|p| p.entry < entry || (p.entry == entry && p.at <= at));
        match point {
            Some(p) if p.entry == entry => p.ms + (at - p.at).to_f64() * p.ms_per_whole,
            _ => self.entries.get(entry).map_or(0.0, |e| e.start_ms),
        }
    }

    /// The entry and position (in whole notes, approximately) playing at `ms`.
    pub fn position_at(&self, ms: f64) -> Option<(usize, f64)> {
        let point = self
            .points
            .iter()
            .rfind(|p| p.ms <= ms)
            .or(self.points.first())?;
        let length = self.entries[point.entry].length.to_f64();
        let at = point.at.to_f64() + (ms - point.ms).max(0.0) / point.ms_per_whole;
        Some((point.entry, at.min(length)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performance_order;
    use notare_model::TempoChange;

    #[test]
    fn written_tempo_and_changes() {
        let mut score =
            notare_model::load_str(include_str!("../../../fixtures/morning-song.notare.json"))
                .unwrap()
                .score;
        // Verse: quarter = 92. The chorus has no tempo, so it carries on.
        let order = performance_order(&score);
        let map = TempoMap::new(&order);
        let quarter = 60_000.0 / 92.0;
        assert!((map.ms_at(0, Fraction::new(1, 4)) - quarter).abs() < 1e-9);
        let verse = map.entries[0];
        assert!((verse.end_ms - 9.0 * quarter).abs() < 1e-6);
        assert!((map.ms_at(1, Fraction::new(1, 1)) - 13.0 * quarter).abs() < 1e-6);

        // Twice as fast from the chorus's second bar.
        let mut tempo = score.sections["sec-verse"].tempo.clone().unwrap();
        tempo.bpm = 184.0;
        score.sections.get_mut("sec-chorus").unwrap().tempo_changes = vec![TempoChange {
            at: Fraction::new(1, 1),
            tempo,
        }];
        let order = performance_order(&score);
        let map = TempoMap::new(&order);
        let at = map.ms_at(1, Fraction::new(3, 2));
        assert!((at - (9.0 + 4.0 + 1.0) * quarter).abs() < 1e-6);
        let (entry, pos) = map.position_at(at).unwrap();
        assert_eq!(entry, 1);
        assert!((pos - 1.5).abs() < 1e-9);
        // The next verse sets its own tempo again.
        assert!((map.entries[2].end_ms - map.entries[2].start_ms - 9.0 * quarter).abs() < 1e-6);
    }
}
