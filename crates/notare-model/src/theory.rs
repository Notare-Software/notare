//! What the notation means: where each clef puts its lines, what a key
//! signature does to a letter, and which key or clef is in force somewhere.
//!
//! Every crate reads these from here, so a rule is written down once.

use crate::{
    Clef, Fraction, Instrument, InstrumentChange, Key, Pitch, Score, Section, Staff, Step,
    Transposition,
};

/// The letters from C to B, in the order of [`Step::index`].
pub const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

impl Pitch {
    /// The natural pitch at a [`Pitch::diatonic_index`].
    pub fn from_diatonic_index(index: i32) -> Pitch {
        Pitch {
            step: STEPS[index.rem_euclid(7) as usize],
            alter: 0,
            octave: index.div_euclid(7) as i8,
        }
    }
}

impl Clef {
    /// The pitch on the bottom line of the staff.
    ///
    /// A percussion or tab staff has no pitches on its lines. Until those
    /// staves are drawn their own way, they are placed as in the treble clef.
    pub fn bottom_line(self) -> Pitch {
        let (step, octave) = match self {
            Clef::Treble | Clef::Percussion | Clef::Tab | Clef::Other(_) => (Step::E, 4),
            Clef::Treble8va => (Step::E, 5),
            Clef::Treble8vb => (Step::E, 3),
            Clef::Bass => (Step::G, 2),
            Clef::Bass8va => (Step::G, 3),
            Clef::Bass8vb => (Step::G, 1),
            Clef::Soprano => (Step::C, 4),
            Clef::MezzoSoprano => (Step::A, 3),
            Clef::Alto => (Step::F, 3),
            Clef::Tenor => (Step::D, 3),
            Clef::Baritone => (Step::B, 2),
        };
        Pitch {
            step,
            alter: 0,
            octave,
        }
    }

    /// The pitch on the middle line of the staff.
    pub fn middle_line(self) -> Pitch {
        Pitch::from_diatonic_index(self.bottom_line().diatonic_index() + 4)
    }
}

/// The alteration a key signature gives a letter: 1 sharp, -1 flat, or 0.
pub fn key_alter(fifths: i8, step: Step) -> i8 {
    // Order of sharps: F C G D A E B. Flats come in the opposite order.
    const ORDER: [Step; 7] = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ];
    let pos = ORDER.iter().position(|s| *s == step).expect("a step") as i8;
    if fifths > 0 && pos < fifths {
        1
    } else if fifths < 0 && 6 - pos < -fifths {
        -1
    } else {
        0
    }
}

/// What a player has in hand: their own instrument, or the one of an
/// instrument change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentInUse<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its abbreviated name.
    pub short_name: Option<&'a str>,
    /// Its transposition; `None` for concert pitch.
    pub transposition: Option<Transposition>,
}

impl<'a> From<&'a Instrument> for InstrumentInUse<'a> {
    fn from(i: &'a Instrument) -> Self {
        InstrumentInUse {
            name: &i.name,
            short_name: i.short_name.as_deref(),
            transposition: i.transposition.as_deref().copied(),
        }
    }
}

impl<'a> From<&'a InstrumentChange> for InstrumentInUse<'a> {
    fn from(c: &'a InstrumentChange) -> Self {
        InstrumentInUse {
            name: &c.name,
            short_name: c.short_name.as_deref(),
            transposition: c.transposition.as_deref().copied(),
        }
    }
}

impl InstrumentChange {
    /// A change at a position to an instrument, or back to it, for the player
    /// of the instrument `player`.
    pub fn to_instrument(at: Fraction, player: &str, to: &Instrument) -> InstrumentChange {
        InstrumentChange {
            at,
            instrument: player.to_owned(),
            instrument_type: to.instrument_type.clone(),
            name: to.name.clone(),
            short_name: to.short_name.clone(),
            transposition: to.transposition.clone(),
            playback: to.playback.clone(),
            extra: Default::default(),
        }
    }
}

impl Section {
    /// The instrument a player has at a position. Every section starts on
    /// their own one, unless a change is at its start.
    pub fn instrument_at<'a>(
        &'a self,
        player: &'a Instrument,
        at: Fraction,
    ) -> InstrumentInUse<'a> {
        self.instrument_changes
            .iter()
            .filter(|c| c.instrument == player.id && c.at <= at)
            .max_by_key(|c| c.at)
            .map_or_else(|| player.into(), Into::into)
    }

    /// The key in force at a position, in fifths, as stored (concert).
    pub fn key_at(&self, at: Fraction) -> i8 {
        self.whole_key_at(at).fifths
    }

    /// The key in force at a position, as stored (concert).
    pub fn whole_key_at(&self, at: Fraction) -> &Key {
        self.key_changes
            .iter()
            .filter(|c| c.at <= at)
            .max_by_key(|c| c.at)
            .map_or(&self.key, |c| &c.key)
    }

    /// The clef in force on a staff at a position, given the clef the staff
    /// starts with. A change to a clef this version does not know is passed
    /// over, so the notes stay where the clef before it puts them.
    pub fn clef_at(&self, staff: &str, start: Clef, at: Fraction) -> Clef {
        self.staves
            .get(staff)
            .and_then(|c| {
                c.clef_changes
                    .iter()
                    .filter(|c| c.at <= at && !matches!(c.clef, Clef::Other(_)))
                    .max_by_key(|c| c.at)
                    .map(|c| c.clef)
            })
            .unwrap_or(start)
    }
}

impl Score {
    /// A staff by id, with the instrument it belongs to.
    pub fn staff(&self, id: &str) -> Option<(&Instrument, &Staff)> {
        self.instruments
            .iter()
            .find_map(|i| i.staves.iter().find(|s| s.id == id).map(|s| (i, s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clef_lines() {
        let lines = |clef: Clef| {
            [clef.bottom_line(), clef.middle_line()].map(|p| format!("{:?}{}", p.step, p.octave))
        };
        assert_eq!(lines(Clef::Treble), ["E4", "B4"]);
        assert_eq!(lines(Clef::Treble8vb), ["E3", "B3"]);
        assert_eq!(lines(Clef::Bass), ["G2", "D3"]);
        assert_eq!(lines(Clef::Alto), ["F3", "C4"]);
        assert_eq!(lines(Clef::Tenor), ["D3", "A3"]);
        assert_eq!(lines(Clef::Treble8va), ["E5", "B5"]);
        assert_eq!(lines(Clef::Bass8va), ["G3", "D4"]);
        assert_eq!(lines(Clef::Bass8vb), ["G1", "D2"]);
        assert_eq!(lines(Clef::Soprano), ["C4", "G4"]);
        assert_eq!(lines(Clef::MezzoSoprano), ["A3", "E4"]);
        assert_eq!(lines(Clef::Baritone), ["B2", "F3"]);
        assert_eq!(lines(Clef::Percussion), ["E4", "B4"]);
        assert_eq!(lines(Clef::Tab), ["E4", "B4"]);
    }

    #[test]
    fn key_alterations() {
        assert_eq!(key_alter(2, Step::C), 1);
        assert_eq!(key_alter(2, Step::G), 0);
        assert_eq!(key_alter(-1, Step::B), -1);
        assert_eq!(key_alter(-1, Step::E), 0);
        assert_eq!(key_alter(-3, Step::A), -1);
        assert_eq!(key_alter(-3, Step::D), 0);
        for step in STEPS {
            assert_eq!(key_alter(0, step), 0);
            assert_eq!(key_alter(7, step), 1);
            assert_eq!(key_alter(-7, step), -1);
        }
    }

    #[test]
    fn keys_and_clefs_in_force() {
        let text = include_str!("../../../fixtures/harbor-lights.notare.json");
        let score = crate::load_str(text).unwrap().score;
        let bridge = &score.sections["sec-bridge"];
        assert_eq!(bridge.key_at(Fraction::new(3, 4)), 1);
        assert_eq!(bridge.key_at(Fraction::new(1, 1)), -2);
        let (instrument, staff) = score.staff("s-bass").unwrap();
        assert_eq!(instrument.id, "i-bass");
        for section in score.sections.values() {
            for (id, content) in &section.staves {
                let start = score.staff(id).unwrap().1.clef;
                for change in &content.clef_changes {
                    assert_eq!(section.clef_at(id, start, change.at), change.clef);
                }
            }
        }
        assert_eq!(
            bridge.clef_at("none", staff.clef, Fraction::ZERO),
            staff.clef
        );
        assert!(score.staff("none").is_none());
    }
}
