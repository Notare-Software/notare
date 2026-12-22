//! The lists an add-object key offers (lines and instruments), and what
//! choosing from one does. Clefs, keys and meters are lists in their
//! popovers.

use super::*;
use crate::templates;

/// A list the editor offers for an add-object key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gallery {
    /// Slurs, hairpins and ottavas.
    Lines,
    /// Instruments.
    Instruments,
}

impl Gallery {
    /// The gallery's title.
    pub fn title(self) -> &'static str {
        match self {
            Gallery::Lines => "Lines",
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

/// The choices a gallery offers, in order; [`NoteInput::pick`] takes the index.
pub fn gallery_items(gallery: Gallery) -> Vec<String> {
    match gallery {
        Gallery::Lines => LINES.iter().map(|(n, _)| (*n).to_owned()).collect(),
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
        match gallery {
            Gallery::Lines => {
                let Some((_, kind)) = LINES.get(index) else {
                    return Ok(Effect::State);
                };
                self.start_line(doc, kind)
            }
            Gallery::Instruments => {
                let Some(instrument) = templates::INSTRUMENTS
                    .get(index)
                    .and_then(|n| templates::instrument(n))
                else {
                    return Ok(Effect::State);
                };
                let out = doc.apply(Command::AddInstrument { instrument })?;
                Ok(Effect::Edited(out))
            }
        }
    }
}
