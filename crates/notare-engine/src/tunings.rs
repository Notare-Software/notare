//! The common tunings of fretted instruments, and tunings as text.

use notare_model::{Instrument, Pitch, STEPS, Tuning};

use crate::edit::tuning_in;

/// A tuning that is used often.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommonTuning {
    /// Its name.
    pub name: &'static str,
    /// Its strings, from the lowest: `E2 A2 D3 G3 B3 E4`.
    pub strings: &'static str,
}

const fn tuning(name: &'static str, strings: &'static str) -> CommonTuning {
    CommonTuning { name, strings }
}

const GUITAR: &[CommonTuning] = &[
    tuning("Standard", "E2 A2 D3 G3 B3 E4"),
    tuning("Drop D", "D2 A2 D3 G3 B3 E4"),
    tuning("Half step down", "Eb2 Ab2 Db3 Gb3 Bb3 Eb4"),
    tuning("DADGAD", "D2 A2 D3 G3 A3 D4"),
    tuning("Open G", "D2 G2 D3 G3 B3 D4"),
    tuning("Open D", "D2 A2 D3 F#3 A3 D4"),
];

/// The fourth string of a ukulele is usually higher than the third.
const UKULELE: &[CommonTuning] = &[
    tuning("Standard", "G4 C4 E4 A4"),
    tuning("Low G", "G3 C4 E4 A4"),
    tuning("D tuning", "A4 D4 F#4 B4"),
    tuning("Baritone", "D3 G3 B3 E4"),
];

const BASS: &[CommonTuning] = &[
    tuning("Standard", "E1 A1 D2 G2"),
    tuning("Drop D", "D1 A1 D2 G2"),
    tuning("Half step down", "Eb1 Ab1 Db2 Gb2"),
];

const FIVE_STRING_BASS: &[CommonTuning] = &[
    tuning("Standard", "B0 E1 A1 D2 G2"),
    tuning("High C", "E1 A1 D2 G2 C3"),
];

/// The common tunings of an instrument, its usual one first. None for an
/// instrument without strings, or one that Notare doesn't know.
pub fn common(instrument: &Instrument) -> &'static [CommonTuning] {
    let kind = instrument.instrument_type.as_deref().unwrap_or_default();
    match tuning_in(instrument) {
        Some(_) => of_type(kind),
        None => &[],
    }
}

fn of_type(kind: &str) -> &'static [CommonTuning] {
    match kind {
        "guitar.ukulele" => UKULELE,
        "bass.electric.fivestring" => FIVE_STRING_BASS,
        k if k.starts_with("bass.") => BASS,
        k if k.starts_with("guitar.") => GUITAR,
        _ => &[],
    }
}

/// The usual tuning of a type of instrument.
pub(crate) fn usual(kind: &str) -> Option<Tuning> {
    parse(of_type(kind).first()?.strings)
}

/// The strings of a tuning as text, from the lowest: `E2 A2 D3 G3 B3 E4`.
pub fn text(tuning: &Tuning) -> String {
    let name = |p: &Pitch| {
        let sign = match p.alter {
            0 => String::new(),
            a if a > 0 => "#".repeat(a.unsigned_abs().into()),
            a => "b".repeat(a.unsigned_abs().into()),
        };
        format!("{:?}{sign}{}", p.step, p.octave)
    };
    let strings: Vec<String> = tuning.strings.iter().rev().map(|s| name(s)).collect();
    strings.join(" ")
}

/// A tuning from its strings as text, from the lowest, without a capo.
/// `None` when a string is not a note with its octave.
pub fn parse(text: &str) -> Option<Tuning> {
    let words = text.split(|c: char| c.is_whitespace() || c == ',');
    let strings: Option<Vec<Pitch>> = words.filter(|w| !w.is_empty()).map(pitch).collect();
    Some(Tuning {
        strings: strings?.into_iter().rev().map(Into::into).collect(),
        capo: 0,
        extra: Default::default(),
    })
}

/// `E2`, `Bb3` or `F#3`.
fn pitch(word: &str) -> Option<Pitch> {
    let mut chars = word.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let step = STEPS
        .into_iter()
        .find(|s| format!("{s:?}") == letter.to_string())?;
    let rest = chars.as_str();
    let (alter, octave) = if let Some(octave) = rest.strip_prefix(['#', '♯']) {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix(['b', '♭']) {
        (-1, octave)
    } else {
        (0, rest)
    };
    let octave = octave.parse().ok().filter(|o| (0..=8).contains(o))?;
    Some(Pitch {
        step,
        alter,
        octave,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates;

    #[test]
    fn common_tunings_can_be_read() {
        for list in [GUITAR, UKULELE, BASS, FIVE_STRING_BASS] {
            for common in list {
                let tuning = parse(common.strings).expect(common.name);
                assert_eq!(text(&tuning), common.strings);
            }
        }
        for name in templates::INSTRUMENTS {
            let instrument = templates::instrument(name).unwrap();
            let usual = common(&instrument).first().map(|t| t.strings);
            let own = tuning_in(&instrument).map(text);
            assert_eq!(usual, own.as_deref(), "{name}");
            let strings = ["Guitar", "Ukulele", "Electric Bass", "5-string"];
            let fretted = strings.iter().any(|s| name.contains(s));
            assert_eq!(own.is_some(), fretted, "{name}");
        }
    }

    #[test]
    fn other_words_are_no_tuning() {
        for word in ["H2", "E", "E9", "2", "Ex", "E2 x"] {
            assert_eq!(parse(word), None, "{word}");
        }
        assert_eq!(text(&parse("d2,a2 D3").unwrap()), "D2 A2 D3");
    }
}
