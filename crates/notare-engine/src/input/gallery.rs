//! The lists an add-object key offers (clefs, keys, times, lines and
//! instruments), and what choosing from one does.

use notare_model::{Clef, TimeSignature};

use super::*;
use crate::templates;

/// A list the editor offers for an add-object key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gallery {
    /// L: slurs, hairpins and ottavas.
    Lines,
    /// Q: clefs.
    Clefs,
    /// K: key signatures.
    Keys,
    /// T: time signatures.
    Times,
    /// I: instruments.
    Instruments,
}

impl Gallery {
    /// The gallery's title.
    pub fn title(self) -> &'static str {
        match self {
            Gallery::Lines => "Lines",
            Gallery::Clefs => "Clefs",
            Gallery::Keys => "Key signatures",
            Gallery::Times => "Time signatures",
            Gallery::Instruments => "Add instrument",
        }
    }
}

/// The lines in the L gallery: (name, line type).
const LINES: [(&str, &str); 7] = [
    ("Slur", "slur"),
    ("Crescendo hairpin", "hairpin.cresc"),
    ("Diminuendo hairpin", "hairpin.dim"),
    ("8va", "ottava.8va"),
    ("8vb", "ottava.8vb"),
    ("15ma", "ottava.15ma"),
    ("15mb", "ottava.15mb"),
];

const CLEFS: [(Clef, &str); 6] = [
    (Clef::Treble, "Treble clef"),
    (Clef::Treble8vb, "Treble clef, octave down"),
    (Clef::Bass, "Bass clef"),
    (Clef::Alto, "Alto clef"),
    (Clef::Tenor, "Tenor clef"),
    (Clef::Percussion, "Percussion clef"),
];

const MAJOR: [&str; 15] = [
    "C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯",
];

const MINOR: [&str; 15] = [
    "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯",
];

const TIMES: [(u32, u32); 10] = [
    (4, 4),
    (3, 4),
    (2, 4),
    (2, 2),
    (6, 8),
    (3, 8),
    (9, 8),
    (12, 8),
    (5, 4),
    (7, 8),
];

/// The choices a gallery offers, in order; [`NoteInput::pick`] takes the index.
pub fn gallery_items(gallery: Gallery) -> Vec<String> {
    match gallery {
        Gallery::Lines => LINES.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Clefs => CLEFS.iter().map(|(_, n)| (*n).to_owned()).collect(),
        Gallery::Keys => (0..15)
            .map(|i| format!("{} major, {} minor", MAJOR[i], MINOR[i]))
            .collect(),
        Gallery::Times => TIMES.iter().map(|(b, t)| format!("{b}/{t}")).collect(),
        Gallery::Instruments => templates::INSTRUMENTS
            .iter()
            .map(|n| (*n).to_owned())
            .collect(),
    }
}

impl NoteInput {
    /// Applies a gallery choice (by index into [`gallery_items`]).
    pub fn pick(&mut self, doc: &mut Document, gallery: Gallery, index: usize) -> Effect {
        match self.try_pick(doc, gallery, index) {
            Ok(effect) => effect,
            Err(e) => Effect::Status(e.to_string()),
        }
    }

    pub(super) fn try_pick(
        &mut self,
        doc: &mut Document,
        gallery: Gallery,
        index: usize,
    ) -> Result<Effect, EditError> {
        if gallery == Gallery::Lines {
            let Some((_, kind)) = LINES.get(index) else {
                return Ok(Effect::State);
            };
            return self.start_line(doc, kind);
        }
        if gallery == Gallery::Instruments {
            let Some(instrument) = templates::INSTRUMENTS
                .get(index)
                .and_then(|n| templates::instrument(n))
            else {
                return Ok(Effect::State);
            };
            let out = doc.apply(Command::AddInstrument { instrument })?;
            return Ok(Effect::Edited(out));
        }
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Status("Select a note or a bar first".into()));
        };
        let score = doc.score();
        let section = score
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let bar = edit::bar_at(section, at).0;
        let command = match gallery {
            Gallery::Clefs => {
                let Some((clef, _)) = CLEFS.get(index) else {
                    return Ok(Effect::State);
                };
                Command::SetClefChange {
                    section: loc.section.clone(),
                    staff: loc.staff.clone(),
                    at,
                    clef: Some(*clef),
                }
            }
            Gallery::Keys => {
                if index >= 15 {
                    return Ok(Effect::State);
                }
                // Chosen as it is shown on this staff; stored at concert.
                let shown = index as i8 - 7;
                let fifths = match self.shown(score, &loc.staff) {
                    Some(t) => transpose::transposed_key(shown, t),
                    None => shown,
                };
                Command::SetKeyChange {
                    section: loc.section.clone(),
                    at: bar,
                    fifths: Some(fifths),
                }
            }
            Gallery::Times => {
                let Some((beats, beat_type)) = TIMES.get(index) else {
                    return Ok(Effect::State);
                };
                Command::SetTimeChange {
                    section: loc.section.clone(),
                    at: bar,
                    time: Some(TimeSignature {
                        beats: *beats,
                        beat_type: *beat_type,
                    }),
                }
            }
            Gallery::Lines | Gallery::Instruments => unreachable!("handled above"),
        };
        let out = doc.apply(command)?;
        Ok(Effect::Edited(out))
    }
}
