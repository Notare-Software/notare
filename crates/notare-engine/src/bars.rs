//! Bars, computed from the time signature and never stored.

use notare_model::{Fraction, Section, TimeSignature};

use crate::PerformedEntry;

/// One bar of a section, in section time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionBar {
    /// Start, from the beginning of the section.
    pub start: Fraction,
    /// Length. Shorter than [`SectionBar::full`] for a pick-up, a bar cut
    /// short by a time change, or a short last bar.
    pub length: Fraction,
    /// How long the bar is when it is complete: a full bar of the time
    /// signature, or the length of an irregular bar.
    pub full: Fraction,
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

    /// True when the bar is not complete. An irregular bar is complete at the
    /// length it was given.
    pub fn is_short(&self) -> bool {
        self.length < self.full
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
        .map_or(*section.time, |c| *c.time)
}

/// The section's bars: the pick-up (if any), then full bars of the time
/// signature in force, restarting at each time change and at each irregular
/// bar. The last bar ends with the music and may be short.
pub fn section_bars(section: &Section) -> Vec<SectionBar> {
    let length = section_length(section);
    let mut changes: Vec<_> = section
        .time_changes
        .iter()
        .filter(|c| c.at > Fraction::ZERO && c.at < length)
        .map(|c| (c.at, *c.time))
        .collect();
    changes.sort_by_key(|c| c.0);
    let pickup = section.pickup.filter(|p| !p.is_zero());
    let mut irregular: Vec<_> = section
        .irregular_bars
        .iter()
        .filter(|b| b.at >= pickup.unwrap_or(Fraction::ZERO) && b.length > Fraction::ZERO)
        .map(|b| (b.at, b.length))
        .collect();
    irregular.sort_by_key(|b| b.0);

    let mut bars = Vec::new();
    let mut at = Fraction::ZERO;
    let mut time = *section.time;
    let mut changes = changes.into_iter().peekable();
    if let Some(pickup) = pickup {
        bars.push(SectionBar {
            start: at,
            length: pickup.min(length),
            full: time.bar_length(),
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
        let full = irregular
            .iter()
            .find(|b| b.0 == at)
            .map_or(time.bar_length(), |b| b.1);
        let mut end = (at + full).min(length);
        if let Some(&(change_at, _)) = changes.peek() {
            end = end.min(change_at);
        }
        if let Some(&(next, _)) = irregular.iter().find(|b| b.0 > at) {
            end = end.min(next);
        }
        bars.push(SectionBar {
            start: at,
            length: end - at,
            full,
            time,
            pickup: false,
        });
        at = end;
    }
    bars
}

/// A rest drawn where the first voice of a staff has nothing. It is not
/// stored in the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GapRest {
    /// Start, from the beginning of the section.
    pub at: Fraction,
    /// Length.
    pub dur: Fraction,
    /// True for the whole rest of an empty bar.
    pub whole_bar: bool,
}

/// The rests that complete a bar, given where the first voice's events start
/// and end in it, in order.
pub fn gap_rests(
    bar: &SectionBar,
    taken: impl IntoIterator<Item = (Fraction, Fraction)>,
) -> Vec<GapRest> {
    let (start, end) = (bar.start, bar.end());
    let mut out = Vec::new();
    let mut cursor = start;
    for (from, to) in taken.into_iter().chain(std::iter::once((end, end))) {
        if from > cursor {
            if cursor == start && from == end && !bar.pickup {
                out.push(GapRest {
                    at: start,
                    dur: bar.length,
                    whole_bar: true,
                });
            } else {
                out.extend(rest_values(cursor - start, from - cursor).into_iter().map(
                    |(at, dur)| GapRest {
                        at: start + at,
                        dur,
                        whole_bar: false,
                    },
                ));
            }
        }
        cursor = cursor.max(to);
    }
    out
}

/// Every rest that fills a gap in the first voice of a staff.
pub fn staff_gap_rests(section: &Section, staff: &str) -> Vec<GapRest> {
    let voice = section.staves.get(staff).and_then(|c| c.voices.first());
    section_bars(section)
        .iter()
        .flat_map(|bar| {
            let taken = voice
                .into_iter()
                .flatten()
                .filter(|e| e.grace.is_none() && e.at >= bar.start && e.at < bar.end())
                .map(|e| (e.at, e.at + e.dur));
            gap_rests(bar, taken)
        })
        .collect()
}

/// What the id of a rest that fills a gap starts with.
const GAP: &str = "gap:";

/// The id that stands for a rest filling a gap on a staff.
pub fn gap_rest_id(staff: &str, at: Fraction, dur: Fraction) -> String {
    format!(
        "{GAP}{}/{}:{}/{}:{staff}",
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
    let mut parts = id.strip_prefix(GAP)?.splitn(3, ':');
    let at = fraction(parts.next()?)?;
    let dur = fraction(parts.next()?)?;
    let staff = parts.next()?;
    staff_gap_rests(section, staff)
        .iter()
        .any(|r| r.at == at && r.dur == dur)
        .then(|| (staff.to_owned(), at, dur))
}

/// True for the id of a rest that fills a gap ([`gap_rest_id`]).
pub fn is_gap_rest_id(id: &str) -> bool {
    id.starts_with(GAP)
}

/// The length of a beat: a dotted value in compound meters such as 6/8. A
/// meter written in groups has beats of several lengths: see [`beat_starts`].
pub fn beat_length(time: TimeSignature) -> Fraction {
    let compound = time.beat_type >= 8 && time.beats > 3 && time.beats.is_multiple_of(3);
    Fraction::new(if compound { 3 } else { 1 }, i64::from(time.beat_type))
}

/// Where the beats of a full bar fall, from its start. In a meter of short
/// notes written in groups, such as 2+3/8, each group is a beat.
pub fn beat_starts(time: TimeSignature) -> Vec<Fraction> {
    let groups = time.groups.as_slice();
    let mut at = Fraction::ZERO;
    let mut out = Vec::new();
    if !groups.is_empty() && time.beat_type >= 8 && time.has_whole_groups() {
        for &n in groups {
            out.push(at);
            at = at + Fraction::new(i64::from(n), i64::from(time.beat_type));
        }
    } else {
        while at < time.bar_length() {
            out.push(at);
            at = at + beat_length(time);
        }
    }
    out
}

/// Which beat a place falls in, counting from 0 at the start of the bar and
/// on into further bars of the meter.
pub fn beat_index(time: TimeSignature, from_start: Fraction) -> usize {
    let starts = beat_starts(time);
    let bar = time.bar_length();
    let (mut at, mut before) = (from_start, 0);
    while at >= bar {
        at = at - bar;
        before += starts.len();
    }
    before + starts.iter().rposition(|s| *s <= at).unwrap_or(0)
}

/// Splits a gap into rests of plain values that start on their own beat.
fn rest_values(from: Fraction, len: Fraction) -> Vec<(Fraction, Fraction)> {
    let mut out = Vec::new();
    let mut at = from;
    let end = from + len;
    let mut guard = 0;
    while at < end && guard < 64 {
        guard += 1;
        let mut value = Fraction::new(1, 1);
        loop {
            let fits = at + value <= end;
            let aligned = {
                let q = Fraction::new(at.num() * value.den(), at.den() * value.num());
                q.reduced().den() == 1
            };
            if (fits && aligned) || value <= Fraction::new(1, 128) {
                break;
            }
            value = Fraction::new(value.num(), value.den() * 2);
        }
        let value = value.min(end - at);
        out.push((at, value));
        at = at + value;
    }
    out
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
            time: TimeSignature::new(3, 4).into(),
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

    #[test]
    fn rests_start_on_their_own_beat() {
        assert_eq!(rest_values(f(0, 1), f(1, 1)), vec![(f(0, 1), f(1, 1))]);
        assert_eq!(
            rest_values(f(1, 4), f(3, 4)),
            vec![(f(1, 4), f(1, 4)), (f(1, 2), f(1, 2))]
        );
        assert_eq!(
            rest_values(f(1, 8), f(3, 8)),
            vec![(f(1, 8), f(1, 8)), (f(1, 4), f(1, 4))]
        );
    }
}
