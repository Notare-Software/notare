//! Notare editing engine.
//!
//! Will hold editing commands with undo and redo, transposition and respelling,
//! bar computation and the tempo map. Phase 0 provides performance order and
//! transposition by interval, which the viewers need first.

pub mod transpose;

use notare_model::{ArrangementEntry, Score, Section};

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
}
