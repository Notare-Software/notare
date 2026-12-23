//! Notare editing engine.
//!
//! Performance order, bar computation, the tempo map, transposition with
//! respelling, editing commands with undo and redo ([`edit`]), the note input
//! key maps ([`input`]) and new-score templates ([`templates`]).

pub mod bars;
pub mod diagrams;
pub mod edit;
pub mod input;
pub mod percussion;
pub mod templates;
pub mod tempo;
pub mod transpose;
pub mod tunings;

use notare_model::{ArrangementEntry, Meta, Score, Section};

/// One arrangement entry resolved to the section it plays.
#[derive(Debug, Clone, Copy)]
pub struct PerformedEntry<'a> {
    /// Position in the arrangement, from 0.
    pub index: usize,
    /// The arrangement entry.
    pub entry: &'a ArrangementEntry,
    /// The section the entry plays.
    pub section: &'a Section,
    /// True when an earlier entry already played this section (a linked repeat).
    pub is_linked_repeat: bool,
}

/// The arrangement read top to bottom: exactly what the viewer draws, plays and scrolls.
///
/// Entries that point at a missing section are skipped; `notare_model::validate`
/// reports them.
pub fn performance_order(score: &Score) -> Vec<PerformedEntry<'_>> {
    let mut seen = std::collections::HashSet::new();
    score
        .arrangement
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let section = score.sections.get(&entry.section_id)?;
            Some(PerformedEntry {
                index,
                entry,
                section,
                is_linked_repeat: !seen.insert(entry.section_id.as_str()),
            })
        })
        .collect()
}

/// Ids of sections that are not in the arrangement (they sit on the Shelf).
pub fn shelf(score: &Score) -> Vec<&str> {
    score
        .sections
        .keys()
        .filter(|id| !score.arrangement.iter().any(|e| &e.section_id == *id))
        .map(String::as_str)
        .collect()
}

/// The quick-read metadata for a `.notare` archive, with the bar count and
/// the length at the written tempo.
pub fn meta(score: &Score) -> Meta {
    let order = performance_order(score);
    let bars = bars::performed_bars(&order);
    let distinct = bars.iter().filter(|b| !b.merged).count();
    let mut meta = Meta::from_score(score);
    meta.bars = Some(distinct as u32);
    let ms = tempo::TempoMap::new(&order).total_ms();
    meta.duration_seconds = Some((ms / 10.0).round() / 100.0);
    meta
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_repeats_and_shelf() {
        let text = include_str!("../../../fixtures/two-endings.notare.json");
        let score = notare_model::load_str(text).unwrap().score;
        let order = performance_order(&score);
        let ids: Vec<_> = order.iter().map(|p| p.entry.section_id.as_str()).collect();
        assert_eq!(ids, ["sec-a", "sec-a-end1", "sec-a", "sec-a-end2"]);
        let linked: Vec<_> = order.iter().map(|p| p.is_linked_repeat).collect();
        assert_eq!(linked, [false, false, true, false]);
        assert_eq!(shelf(&score), ["sec-sketch"]);
    }

    #[test]
    fn meta_counts_bars_and_time() {
        let text = include_str!("../../../fixtures/morning-song.notare.json");
        let score = notare_model::load_str(text).unwrap().score;
        let meta = meta(&score);
        assert_eq!(meta.title.as_deref(), Some("Morning Song"));
        assert_eq!(meta.instruments, ["Voice", "Trumpet in Bb"]);
        // Verse: pick-up + 2 bars; chorus: 2 bars; twice, then the final chorus.
        assert_eq!(meta.bars, Some(3 + 2 + 3 + 2));
        assert!(meta.duration_seconds.unwrap() > 0.0);
    }
}
