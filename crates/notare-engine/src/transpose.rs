//! Transposition by interval, which keeps spelling, and respelling to the key
//! with fewer accidentals.

use notare_model::{Pitch, STEPS, Section, Step, Transposition};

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

/// No transposition.
pub const UNISON: Transposition = Transposition {
    diatonic: 0,
    chromatic: 0,
};

/// Adds two intervals.
pub fn add_intervals(a: Transposition, b: Transposition) -> Transposition {
    Transposition {
        diatonic: a.diatonic + b.diatonic,
        chromatic: a.chromatic + b.chromatic,
    }
}

/// A plain interval of `semitones` half steps (major and minor seconds and
/// thirds, perfect fourths and fifths, a tritone as an augmented fourth). Use
/// [`respell_for_key`] to pick the spelling that suits a key.
pub fn interval_from_semitones(semitones: i32) -> Transposition {
    // Letter steps for 0 to 11 half steps.
    const STEPS: [i32; 12] = [0, 1, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6];
    let octaves = semitones.div_euclid(12);
    Transposition {
        diatonic: octaves * 7 + STEPS[semitones.rem_euclid(12) as usize],
        chromatic: semitones,
    }
}

/// Respells an interval so that a key of `fifths` lands on the key with fewer
/// accidentals: up a half step from C gives D-flat, not C-sharp.
///
/// The interval keeps its size in half steps; only its letter distance
/// changes. Between F-sharp and G-flat (six either way) it keeps the kind of
/// accidental the original key had, and picks flats from C. A unison is
/// never respelled, so a score in C-sharp major stays in C-sharp.
pub fn respell_for_key(fifths: i8, interval: Transposition) -> Transposition {
    if interval == UNISON {
        return interval;
    }
    let target = transpose_fifths(fifths, interval);
    let wrapped = target.rem_euclid(12);
    let wrapped = if wrapped > 6 { wrapped - 12 } else { wrapped };
    let wrapped = if wrapped.abs() == 6 && fifths > 0 {
        6
    } else if wrapped.abs() == 6 {
        -6
    } else {
        wrapped
    };
    // Each 12 fifths of difference is one letter step.
    let shift = (target - wrapped) / 12;
    Transposition {
        diatonic: interval.diatonic + shift,
        chromatic: interval.chromatic,
    }
}

/// The key, in fifths, after moving by an interval, kept within -7..=7 by
/// choosing the enharmonic key when needed.
pub fn transposed_key(fifths: i8, interval: Transposition) -> i8 {
    let f = transpose_fifths(fifths, interval);
    (if f > 7 {
        f - 12
    } else if f < -7 {
        f + 12
    } else {
        f
    }) as i8
}

/// Transposes a note name such as `"Bb"` or `"F#"` (a Chord Symbol root or
/// bass). Returns the name unchanged if it cannot be read.
pub fn transpose_note_name(name: &str, interval: Transposition) -> String {
    let Some(pitch) = parse_note_name(name) else {
        return name.to_owned();
    };
    let moved = transpose_pitch(pitch, interval);
    if !(-2..=2).contains(&moved.alter) {
        return name.to_owned();
    }
    format_note_name(moved.step, moved.alter)
}

/// The pitch class of a note name such as `Bb`: 0 is C and 11 is B.
pub fn pitch_class(name: &str) -> Option<u8> {
    parse_note_name(name).map(|p| p.midi().rem_euclid(12) as u8)
}

fn parse_note_name(name: &str) -> Option<Pitch> {
    let mut chars = name.chars();
    let step = match chars.next()? {
        'C' => Step::C,
        'D' => Step::D,
        'E' => Step::E,
        'F' => Step::F,
        'G' => Step::G,
        'A' => Step::A,
        'B' => Step::B,
        _ => return None,
    };
    let alter = match chars.as_str() {
        "" => 0,
        "b" => -1,
        "bb" => -2,
        "#" => 1,
        "##" => 2,
        _ => return None,
    };
    Some(Pitch {
        step,
        alter,
        octave: 4,
    })
}

/// Writes a note name: a letter followed by `b`, `bb`, `#` or `##`.
pub fn format_note_name(step: Step, alter: i8) -> String {
    let letter = ["C", "D", "E", "F", "G", "A", "B"][step.index() as usize];
    let accidental = match alter {
        -2 => "bb",
        -1 => "b",
        1 => "#",
        2 => "##",
        _ => "",
    };
    format!("{letter}{accidental}")
}

/// Transpose section: moves every note of a section by `semitones` half steps
/// and respells the key signature and Chord Symbols. It rewrites the section;
/// the viewer's transpose setting is the only non-destructive transpose.
///
/// The spelling follows the key with fewer accidentals; pass `flip` to take
/// the other enharmonic spelling (C-sharp instead of D-flat).
pub fn transpose_section(section: &mut Section, semitones: i32, flip: bool) {
    let mut interval = respell_for_key(section.key.fifths, interval_from_semitones(semitones));
    if flip {
        let other = transpose_fifths(section.key.fifths, interval);
        interval.diatonic += if other > 0 { 1 } else { -1 };
    }
    let changes = section.key_changes.iter_mut().map(|c| &mut c.key);
    // An open key has no signature in any transposition.
    for key in std::iter::once(&mut section.key)
        .chain(changes)
        .filter(|k| !k.open)
    {
        key.fifths = transposed_key(key.fifths, interval);
    }
    for content in section.staves.values_mut() {
        for event in content.voices.iter_mut().flatten() {
            for note in &mut event.notes {
                if let Some(pitch) = note.pitch() {
                    note.set_pitch(transpose_pitch(pitch, interval));
                }
            }
        }
    }
    for chord in &mut section.chord_symbols {
        // The diagram was for the chord it was.
        chord.diagram = None;
        chord.root = transpose_note_name(&chord.root, interval);
        if let Some(bass) = &mut chord.bass {
            *bass = transpose_note_name(bass, interval);
        }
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

    #[test]
    fn picks_the_key_with_fewer_accidentals() {
        let up = interval_from_semitones(1);
        // C up a half step is D-flat, not C-sharp.
        let i = respell_for_key(0, up);
        assert_eq!(transposed_key(0, i), -5);
        assert_eq!(transpose_pitch(p(Step::C, 0, 4), i), p(Step::D, -1, 4));
        // F (one flat) up a half step is G-flat (six flats), not F-sharp.
        assert_eq!(transposed_key(-1, respell_for_key(-1, up)), -6);
        // G (one sharp) up a half step is A-flat.
        assert_eq!(transposed_key(1, respell_for_key(1, up)), -4);
        // E up a whole step is F-sharp (six sharps): keeps sharps.
        let two = interval_from_semitones(2);
        assert_eq!(transposed_key(4, respell_for_key(4, two)), 6);
        // Down a half step from C is B, not C-flat.
        assert_eq!(
            transposed_key(0, respell_for_key(0, interval_from_semitones(-1))),
            5
        );
        // A B-flat trumpet in concert B major reads D-flat, not C-sharp.
        let trumpet = written_interval(Transposition {
            diatonic: -1,
            chromatic: -2,
        });
        assert_eq!(transposed_key(5, respell_for_key(5, trumpet)), -5);
        // No transposition never respells.
        assert_eq!(respell_for_key(7, UNISON), UNISON);
    }

    #[test]
    fn transposes_note_names() {
        let i = respell_for_key(-1, interval_from_semitones(1));
        assert_eq!(transpose_note_name("F", i), "Gb");
        assert_eq!(transpose_note_name("Bb", i), "Cb");
        assert_eq!(transpose_note_name("C", i), "Db");
        assert_eq!(transpose_note_name("x", i), "x");
    }

    #[test]
    fn transposes_a_section() {
        let score =
            notare_model::load_str(include_str!("../../../fixtures/morning-song.notare.json"))
                .unwrap()
                .score;
        let mut chorus = score.sections["sec-chorus"].clone();
        transpose_section(&mut chorus, 1, false);
        // The fixture's final chorus is the chorus up a half step.
        let final_chorus = &score.sections["sec-final-chorus"];
        assert_eq!(chorus.key, final_chorus.key);
        assert_eq!(chorus.chord_symbols, final_chorus.chord_symbols);
        assert_eq!(chorus.staves, final_chorus.staves);

        let mut flipped = score.sections["sec-chorus"].clone();
        transpose_section(&mut flipped, 1, true);
        assert_eq!(flipped.key.fifths, 6);
        assert_eq!(flipped.chord_symbols[0].root, "F#");
    }
}
