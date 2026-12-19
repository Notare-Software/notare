//! Bars, computed from the time signature and never stored.

use notare_model::{Fraction, Section, TimeSignature};

use crate::PerformedEntry;

/// One bar of a section, in section time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionBar {
    /// Start, from the beginning of the section.
    pub start: Fraction,
    /// Length. Shorter than [`SectionBar::time`]'s full bar for a pick-up, a
    /// bar cut short by a time change, or a short last bar.
    pub length: Fraction,
    /// The time signature in force.
    pub time: TimeSignature,
    /// True for the section's pick-up bar.
    pub pickup: bool,
}

impl SectionBar {
    /// End, from the beginning of the section.
    pub fn end(&self) -> Fraction {
        self.start + self.length
    }

    /// True when the bar is shorter than a full bar of its time signature.
    pub fn is_short(&self) -> bool {
        self.length < self.time.bar_length()
    }
}

/// The length of a section: the end of its last event, or one full bar
/// (after any pick-up) when it has no music.
pub fn section_length(section: &Section) -> Fraction {
    let end = section
        .staves
        .values()
        .flat_map(|content| content.voices.iter().flatten())
        .filter(|event| event.grace.is_none())
        .map(|event| event.at + event.dur)
        .max()
        .unwrap_or(Fraction::ZERO);
    let pickup = section.pickup.unwrap_or(Fraction::ZERO);
    if end > pickup {
        end
    } else {
        pickup + section.time.bar_length()
    }
}

/// The time signature in force at a position in the section.
pub fn time_at(section: &Section, at: Fraction) -> TimeSignature {
    section
        .time_changes
        .iter()
        .filter(|c| c.at <= at)
        .max_by_key(|c| c.at)
        .map_or(section.time, |c| c.time)
}

/// The section's bars: the pick-up (if any), then full bars of the time
/// signature in force, restarting at each time change. The last bar ends with
/// the music and may be short.
pub fn section_bars(section: &Section) -> Vec<SectionBar> {
    let length = section_length(section);
    let mut changes: Vec<_> = section
        .time_changes
        .iter()
        .filter(|c| c.at > Fraction::ZERO && c.at < length)
        .map(|c| (c.at, c.time))
        .collect();
    changes.sort_by_key(|c| c.0);

    let mut bars = Vec::new();
    let mut at = Fraction::ZERO;
    let mut time = section.time;
    let mut changes = changes.into_iter().peekable();
    if let Some(pickup) = section.pickup.filter(|p| !p.is_zero()) {
        bars.push(SectionBar {
            start: at,
            length: pickup.min(length),
            time,
            pickup: true,
        });
        at = pickup;
    }
    while at < length {
        while let Some(&(change_at, change_time)) = changes.peek() {
            if change_at <= at {
                time = change_time;
                changes.next();
            } else {
                break;
            }
        }
        let mut end = (at + time.bar_length()).min(length);
        if let Some(&(change_at, _)) = changes.peek() {
            end = end.min(change_at);
        }
        bars.push(SectionBar {
            start: at,
            length: end - at,
            time,
            pickup: false,
        });
        at = end;
    }
    bars
}

/// One bar in performance order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerformedBar {
    /// Global bar number. A pick-up at the start of the song is bar 0; a
    /// pick-up merged with the short bar before it shares that bar's number.
    pub number: u32,
    /// Position of the arrangement entry in performance order, from 0.
    pub entry: usize,
    /// The bar within its section.
    pub bar: SectionBar,
    /// True when this pick-up completes the short last bar of the entry before
    /// it, so the two read as one bar.
    pub merged: bool,
}

/// Every bar of the song in performance order, numbered.
///
/// A pick-up joins the section before it when that section ends with a short
/// bar and the two add up to a full bar; otherwise it is its own short bar.
pub fn performed_bars(order: &[PerformedEntry<'_>]) -> Vec<PerformedBar> {
    let mut out: Vec<PerformedBar> = Vec::new();
    for (entry, performed) in order.iter().enumerate() {
        for (i, bar) in section_bars(performed.section).into_iter().enumerate() {
            let merged = i == 0
                && bar.pickup
                && out.last().is_some_and(|prev| {
                    prev.entry + 1 == entry
                        && prev.bar.is_short()
                        && prev.bar.length + bar.length == bar.time.bar_length()
                });
            let number = match out.last() {
                None if bar.pickup => 0,
                None => 1,
                Some(prev) if merged => prev.number,
                Some(prev) => prev.number + 1,
            };
            out.push(PerformedBar {
                number,
                entry,
                bar,
                merged,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performance_order;
    use notare_model::{Score, TimeChange};

    fn morning_song() -> Score {
        notare_model::load_str(include_str!("../../../fixtures/morning-song.notare.json"))
            .unwrap()
            .score
    }

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    #[test]
    fn pickup_then_full_bars() {
        let score = morning_song();
        let bars = section_bars(&score.sections["sec-verse"]);
        assert!(bars[0].pickup);
        assert_eq!(bars[0].length, f(1, 4));
        assert_eq!(bars[1].start, f(1, 4));
        assert!(bars[1..].iter().all(|b| !b.pickup));
    }

    #[test]
    fn time_changes_start_new_bars() {
        let mut section = morning_song().sections["sec-chorus"].clone();
        section.time_changes.push(TimeChange {
            at: f(1, 1),
            time: TimeSignature {
                beats: 3,
                beat_type: 4,
            },
            extra: Default::default(),
        });
        let bars = section_bars(&section);
        assert_eq!(bars[0].length, f(1, 1));
        assert_eq!(bars[1].start, f(1, 1));
        assert_eq!(bars[1].length.min(f(3, 4)), bars[1].length);
        assert_eq!(bars[1].time.beats, 3);
        assert_eq!(time_at(&section, f(5, 4)).beats, 3);
        assert_eq!(time_at(&section, f(1, 2)).beats, 4);
    }

    #[test]
    fn pickup_merges_with_a_short_bar_before_it() {
        let mut score = morning_song();
        // Make the chorus end three beats into its last bar; the verse that
        // follows it has a one-beat pick-up, so the two make one bar.
        let chorus = score.sections.get_mut("sec-chorus").unwrap();
        let length = section_length(chorus);
        for content in chorus.staves.values_mut() {
            for voice in &mut content.voices {
                if let Some(last) = voice.last_mut()
                    && last.at + last.dur == length
                {
                    last.dur = last.dur - f(1, 4);
                }
            }
        }
        let order = performance_order(&score);
        let bars = performed_bars(&order);
        let chorus_last = bars.iter().rfind(|b| b.entry == 1).unwrap();
        assert!(chorus_last.bar.is_short());
        let verse_pickup = bars.iter().find(|b| b.entry == 2).unwrap();
        assert!(verse_pickup.merged);
        assert_eq!(verse_pickup.number, chorus_last.number);

        // The song's opening pick-up is bar 0, and is not merged.
        assert_eq!(bars[0].number, 0);
        assert!(!bars[0].merged);
        assert_eq!(bars[1].number, 1);
    }

    #[test]
    fn unmatched_pickup_is_its_own_bar() {
        let score = morning_song();
        let bars = performed_bars(&performance_order(&score));
        // The chorus ends on a full bar, so the verse pick-up after it stands alone.
        let pickup = bars.iter().find(|b| b.entry == 2).unwrap();
        assert!(pickup.bar.pickup && !pickup.merged);
        let before = bars.iter().rfind(|b| b.entry == 1).unwrap();
        assert_eq!(pickup.number, before.number + 1);
    }

    #[test]
    fn harbor_lights_intro_and_verse_share_a_bar() {
        let score =
            notare_model::load_str(include_str!("../../../fixtures/harbor-lights.notare.json"))
                .unwrap()
                .score;
        let bars = performed_bars(&performance_order(&score));
        // Intro: a full bar and a three-beat bar, completed by the verse pick-up.
        assert_eq!(bars[1].bar.length, f(3, 4));
        assert!(bars[2].merged && bars[2].number == 2);
        // The bridge ends on a half bar; the second verse's pick-up stands alone.
        let bridge_last = bars.iter().rfind(|b| b.entry == 2).unwrap();
        assert_eq!(bridge_last.bar.length, f(1, 2));
        let pickup = bars.iter().find(|b| b.entry == 3).unwrap();
        assert!(!pickup.merged);
        // The bridge has a 2/4 bar between its time changes.
        let two_four: Vec<_> = bars.iter().filter(|b| b.bar.time.beats == 2).collect();
        assert_eq!(two_four.len(), 1);
    }
}
