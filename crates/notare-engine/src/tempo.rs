//! The tempo map: when each moment of the song plays, at the written tempo.

use notare_model::{Fraction, LineKind, Section, Tempo};

use crate::PerformedEntry;
use crate::bars::section_length;

/// The tempo when a score sets none: quarter = 120.
pub const DEFAULT_BPM: f64 = 120.0;

/// Milliseconds per whole note for a tempo.
pub fn ms_per_whole(tempo: &Tempo) -> f64 {
    rate(tempo.beat_unit, tempo.bpm)
}

fn rate(beat_unit: Fraction, bpm: f64) -> f64 {
    let beat = beat_unit.to_f64();
    if bpm > 0.0 && beat > 0.0 {
        60_000.0 / (bpm * beat)
    } else {
        default_ms_per_whole()
    }
}

fn default_ms_per_whole() -> f64 {
    60_000.0 / (DEFAULT_BPM * 0.25)
}

/// Tempo reached at the end of a `rit` line, as a share of the tempo where it starts.
pub const RIT_FACTOR: f64 = 0.75;
/// Tempo reached at the end of an `accel` line.
pub const ACCEL_FACTOR: f64 = 1.25;
/// Steps a `rit` or `accel` line's gradual change is cut into.
const RAMP_STEPS: i64 = 16;

/// The tempo a `rit` or `accel` line arrives at.
#[derive(Clone, Copy)]
enum Target {
    /// A share of the tempo where it starts.
    Factor(f64),
    /// A tempo given with the line, in milliseconds per whole note.
    Rate(f64),
}

/// The `rit` and `accel` lines of a section: start, end and the tempo they
/// arrive at, sorted by start. A line runs from the start of its first event
/// to the end of its last, unless it says how far into them it goes.
fn ramps(section: &Section) -> Vec<(Fraction, Fraction, Target)> {
    let event = |id: &str| {
        section
            .staves
            .values()
            .flat_map(|content| content.voices.iter().flatten())
            .find(|e| e.id == id)
    };
    let mut ramps: Vec<_> = section
        .lines
        .iter()
        .filter_map(|line| {
            let factor = match line.kind()? {
                LineKind::Rit => RIT_FACTOR,
                LineKind::Accel => ACCEL_FACTOR,
                _ => return None,
            };
            let target = match &line.target_tempo {
                Some(t) => Target::Rate(rate(t.beat_unit, t.bpm)),
                None => Target::Factor(factor),
            };
            let from = event(&line.from)?.at + line.from_after.unwrap_or(Fraction::ZERO);
            let to = event(&line.to)?;
            let end = to.at + line.to_after.unwrap_or(to.dur);
            (end > from).then_some((from, end, target))
        })
        .collect();
    ramps.sort_by_key(|r| r.0);
    ramps
}

/// Replaces the tempo over each ramp with [`RAMP_STEPS`] steps that move
/// evenly from the tempo at its start to the one it arrives at, which then
/// holds until the next tempo change. Tempo changes inside a ramp are
/// dropped.
fn apply_ramps(changes: &mut Vec<(Fraction, f64)>, ramps: &[(Fraction, Fraction, Target)]) {
    for &(start, end, target) in ramps {
        let rate_at = |changes: &[(Fraction, f64)], at: Fraction| {
            changes
                .iter()
                .rfind(|c| c.0 <= at)
                .map_or(default_ms_per_whole(), |c| c.1)
        };
        let base = rate_at(changes, start);
        let factor = match target {
            Target::Factor(factor) => factor,
            Target::Rate(rate) => base / rate,
        };
        let after = changes.iter().any(|c| c.0 == end);
        changes.retain(|c| c.0 < start || c.0 >= end);
        let span = end - start;
        for k in 0..RAMP_STEPS {
            let at = start + Fraction::new(span.num() * k, span.den() * RAMP_STEPS);
            let tempo = 1.0 + (factor - 1.0) * (k as f64 + 0.5) / RAMP_STEPS as f64;
            changes.push((at, base / tempo));
        }
        if !after {
            changes.push((end, base / factor));
        }
        changes.sort_by_key(|c| c.0);
    }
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
/// changes and `rit` and `accel` lines. A section without a tempo carries on at the tempo before it.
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
            apply_ramps(&mut changes, &ramps(section));
            changes.retain(|c| c.0 < length);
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

    #[test]
    fn rit_slows_gradually_and_holds() {
        let mut score =
            notare_model::load_str(include_str!("../../../fixtures/c-major-scale.notare.json"))
                .unwrap()
                .score;
        let section = score.sections.values_mut().next().unwrap();
        section.lines.clear();
        let events: Vec<_> = section
            .staves
            .values()
            .flat_map(|c| c.voices.iter().flatten())
            .filter(|e| e.grace.is_none())
            .map(|e| (e.id.clone(), e.at, e.dur))
            .collect();
        let plain = TempoMap::new(&performance_order(&score));
        let section = score.sections.values_mut().next().unwrap();
        let (first, last) = (&events[events.len() - 4], &events[events.len() - 1]);
        section.lines.push(notare_model::Line {
            id: "rit".into(),
            line_type: "rit".into(),
            from: first.0.clone(),
            to: last.0.clone(),
            from_note: None,
            to_note: None,
            from_after: None,
            to_after: None,
            from_previous: false,
            into_next: false,
            target_tempo: None,
            niente: false,
            placement: None,
            offset: None,
            extra: Default::default(),
        });
        let map = TempoMap::new(&performance_order(&score));
        // Unchanged before the line, slower over it.
        assert_eq!(map.ms_at(0, first.1), plain.ms_at(0, first.1));
        let span = plain.total_ms() - plain.ms_at(0, first.1);
        let slowed = map.total_ms() - map.ms_at(0, first.1);
        assert!(slowed > span * 1.1 && slowed < span / RIT_FACTOR);
        // Each step is slower than the one before.
        let rates: Vec<_> = map.points.iter().map(|p| p.ms_per_whole).collect();
        assert!(rates.windows(2).all(|w| w[1] >= w[0]));
        assert!(map.points.len() > 10);

        // To half the tempo, starting an eighth into the first note.
        let section = score.sections.values_mut().next().unwrap();
        let line = section.lines.last_mut().unwrap();
        line.from_after = Some(Fraction::new(1, 8));
        line.target_tempo = Some(notare_model::TargetTempo {
            beat_unit: Fraction::new(1, 4),
            bpm: 60_000.0 / plain.points[0].ms_per_whole * 4.0 / 2.0,
            extra: Default::default(),
        });
        let map = TempoMap::new(&performance_order(&score));
        let start = first.1 + Fraction::new(1, 8);
        assert_eq!(map.ms_at(0, start), plain.ms_at(0, start));
        let slowest = map.points.last().unwrap().ms_per_whole;
        assert!(slowest > plain.points[0].ms_per_whole * 1.9);
        assert!(slowest <= plain.points[0].ms_per_whole * 2.0);
    }
}
