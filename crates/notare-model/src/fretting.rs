//! Which string and fret a note of a fretted instrument is played on.

use crate::score::Tuning;

/// The highest fret a note is put on, counted from the nut.
pub const LAST_FRET: u8 = 24;

/// A place on the fretboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fretted {
    /// The string, from 1 for the highest.
    pub string: u8,
    /// The fret, counted from the capo: 0 is the open string.
    pub fret: u8,
}

/// The cost of leaving a note out, more than any frets can add up to.
const LEFT_OUT: u32 = 10_000;

impl Tuning {
    /// The sounding MIDI pitch of a fret counted from the capo, up to
    /// [`LAST_FRET`].
    pub fn midi_at(&self, string: u8, fret: u8) -> Option<i32> {
        let open = self.strings.get(usize::from(string).checked_sub(1)?)?;
        let from_nut = u16::from(fret) + u16::from(self.capo);
        (from_nut <= u16::from(LAST_FRET)).then(|| open.midi() + i32::from(from_nut))
    }

    /// The fret for a sounding MIDI pitch on a string, up to [`LAST_FRET`].
    pub fn fret_for(&self, string: u8, midi: i32) -> Option<u8> {
        let open = self.strings.get(usize::from(string).checked_sub(1)?)?;
        let fret = u8::try_from(midi - open.midi() - i32::from(self.capo)).ok()?;
        (u16::from(fret) + u16::from(self.capo) <= u16::from(LAST_FRET)).then_some(fret)
    }

    /// Puts the notes of a chord on the strings, one on each. A note keeps
    /// the string it asks for when that string can play it and is free; the
    /// others go where the frets are lowest. `None` for a note that no free
    /// string can play.
    ///
    /// Each note is its sounding MIDI pitch and the string it asks for.
    pub fn place(&self, notes: &[(i32, Option<u8>)]) -> Vec<Option<Fretted>> {
        let mut placed: Vec<Option<Fretted>> = vec![None; notes.len()];
        let mut used = vec![false; self.strings.len()];
        for (i, &(midi, string)) in notes.iter().enumerate() {
            if let Some(string) = string
                && let Some(fret) = self.fret_for(string, midi)
                && !used[usize::from(string) - 1]
            {
                used[usize::from(string) - 1] = true;
                placed[i] = Some(Fretted { string, fret });
            }
        }
        let open: Vec<(usize, Vec<Fretted>)> = (0..notes.len())
            .filter(|&i| placed[i].is_none())
            .map(|i| {
                let count = u8::try_from(self.strings.len()).unwrap_or(u8::MAX);
                let mut places: Vec<Fretted> = (1..=count)
                    .filter(|&s| !used[usize::from(s) - 1])
                    .filter_map(|string| {
                        let fret = self.fret_for(string, notes[i].0)?;
                        Some(Fretted { string, fret })
                    })
                    .collect();
                places.sort_by_key(|p| p.fret);
                (i, places)
            })
            .collect();
        let mut search = Search {
            open: &open,
            used,
            now: vec![None; open.len()],
            best: vec![None; open.len()],
            cost: u32::MAX,
        };
        search.from(0, 0);
        for ((i, _), place) in open.iter().zip(search.best) {
            placed[*i] = place;
        }
        placed
    }
}

/// Tries the free strings for every note and keeps the lowest frets.
struct Search<'a> {
    open: &'a [(usize, Vec<Fretted>)],
    used: Vec<bool>,
    now: Vec<Option<Fretted>>,
    best: Vec<Option<Fretted>>,
    cost: u32,
}

impl Search<'_> {
    fn from(&mut self, k: usize, cost: u32) {
        // The least the notes still to come can add.
        let rest: u32 = self.open[k..]
            .iter()
            .map(|(_, places)| places.first().map_or(LEFT_OUT, |p| u32::from(p.fret)))
            .sum();
        if cost + rest >= self.cost {
            return;
        }
        let Some((_, places)) = self.open.get(k) else {
            self.cost = cost;
            self.best.clone_from(&self.now);
            return;
        };
        for &place in places {
            let string = usize::from(place.string) - 1;
            if self.used[string] {
                continue;
            }
            self.used[string] = true;
            self.now[k] = Some(place);
            self.from(k + 1, cost + u32::from(place.fret));
            self.used[string] = false;
        }
        self.now[k] = None;
        self.from(k + 1, cost + LEFT_OUT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pitch, Step};

    fn tuning(capo: u8) -> Tuning {
        let strings = [
            (Step::E, 4),
            (Step::B, 3),
            (Step::G, 3),
            (Step::D, 3),
            (Step::A, 2),
            (Step::E, 2),
        ];
        Tuning {
            strings: strings
                .map(|(step, octave)| {
                    Pitch {
                        step,
                        alter: 0,
                        octave,
                    }
                    .into()
                })
                .to_vec(),
            capo,
            extra: Default::default(),
        }
    }

    fn frets(tuning: &Tuning, notes: &[(i32, Option<u8>)]) -> Vec<Option<(u8, u8)>> {
        let places = tuning.place(notes);
        places
            .into_iter()
            .map(|p| p.map(|p| (p.string, p.fret)))
            .collect()
    }

    #[test]
    fn an_open_chord_gets_its_usual_shape() {
        // C E G C E, then G B D G B G.
        let c = [48, 52, 55, 60, 64].map(|m| (m, None));
        assert_eq!(
            frets(&tuning(0), &c),
            [(5, 3), (4, 2), (3, 0), (2, 1), (1, 0)].map(Some)
        );
        let g = [43, 47, 50, 55, 59, 67].map(|m| (m, None));
        assert_eq!(
            frets(&tuning(0), &g),
            [(6, 3), (5, 2), (4, 0), (3, 0), (2, 0), (1, 3)].map(Some)
        );
    }

    #[test]
    fn a_chosen_string_is_kept_when_it_can_play_the_note() {
        // E4 on the second string, and one the first string can't reach.
        assert_eq!(frets(&tuning(0), &[(64, Some(2))]), [Some((2, 5))]);
        assert_eq!(frets(&tuning(0), &[(60, Some(1))]), [Some((2, 1))]);
        // Two notes that ask for the same string.
        let both = frets(&tuning(0), &[(64, Some(1)), (67, Some(1))]);
        assert_eq!(both, [Some((1, 0)), Some((2, 8))]);
    }

    #[test]
    fn frets_count_from_the_capo() {
        assert_eq!(frets(&tuning(2), &[(66, None)]), [Some((1, 0))]);
        // E2 is behind the capo.
        assert_eq!(frets(&tuning(2), &[(40, None)]), [None]);
    }

    #[test]
    fn a_note_out_of_range_is_left_out_and_the_others_are_not() {
        assert_eq!(
            frets(&tuning(0), &[(30, None), (64, None), (100, None)]),
            [None, Some((1, 0)), None]
        );
        // More notes than strings.
        let many: Vec<_> = (60..68).map(|m| (m, None)).collect();
        let placed = tuning(0).place(&many);
        assert_eq!(placed.iter().flatten().count(), 6);
    }
}
