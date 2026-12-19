//! Transposition by interval, which keeps spelling.

use notare_model::{Pitch, Step, Transposition};

const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

/// Moves a pitch by an interval: `diatonic` letter steps and `chromatic` half steps.
///
/// A major second up is `(1, 2)`, so B-flat 4 becomes C5 and F-sharp 4 becomes G-sharp 4.
pub fn transpose_pitch(pitch: Pitch, interval: Transposition) -> Pitch {
    let index = pitch.diatonic_index() + interval.diatonic;
    let step = STEPS[index.rem_euclid(7) as usize];
    let octave = index.div_euclid(7);
    let target_midi = pitch.midi() + interval.chromatic;
    let natural_midi = (octave + 1) * 12 + step.semitones();
    Pitch {
        step,
        alter: (target_midi - natural_midi) as i8,
        octave: octave as i8,
    }
}

/// Moves a key signature (in fifths) by an interval.
///
/// The result can fall outside -7..=7 for unusual intervals; callers pick an
/// enharmonic key when that happens.
pub fn transpose_fifths(fifths: i8, interval: Transposition) -> i32 {
    i32::from(fifths) + 7 * interval.chromatic - 12 * interval.diatonic
}

/// The interval from sounding pitch to written pitch for a transposing instrument.
/// A B-flat trumpet (`{ diatonic: -1, chromatic: -2 }`) is written a major second up.
pub fn written_interval(instrument: Transposition) -> Transposition {
    Transposition {
        diatonic: -instrument.diatonic,
        chromatic: -instrument.chromatic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(step: Step, alter: i8, octave: i8) -> Pitch {
        Pitch {
            step,
            alter,
            octave,
        }
    }

    const MAJOR_SECOND_UP: Transposition = Transposition {
        diatonic: 1,
        chromatic: 2,
    };
    const MINOR_SECOND_UP: Transposition = Transposition {
        diatonic: 1,
        chromatic: 1,
    };

    #[test]
    fn keeps_spelling() {
        assert_eq!(
            transpose_pitch(p(Step::B, -1, 4), MAJOR_SECOND_UP),
            p(Step::C, 0, 5)
        );
        assert_eq!(
            transpose_pitch(p(Step::F, 1, 4), MAJOR_SECOND_UP),
            p(Step::G, 1, 4)
        );
        assert_eq!(
            transpose_pitch(p(Step::A, 0, 4), MINOR_SECOND_UP),
            p(Step::B, -1, 4)
        );
        assert_eq!(
            transpose_pitch(p(Step::E, 0, 4), MINOR_SECOND_UP),
            p(Step::F, 0, 4)
        );
        let down = Transposition {
            diatonic: -1,
            chromatic: -2,
        };
        assert_eq!(transpose_pitch(p(Step::C, 0, 4), down), p(Step::B, -1, 3));
    }

    #[test]
    fn moves_key_signatures() {
        assert_eq!(transpose_fifths(-1, MAJOR_SECOND_UP), 1); // F to G
        assert_eq!(transpose_fifths(-1, MINOR_SECOND_UP), -6); // F to G-flat
        let trumpet = Transposition {
            diatonic: -1,
            chromatic: -2,
        };
        assert_eq!(transpose_fifths(0, written_interval(trumpet)), 2); // C to D
    }
}
