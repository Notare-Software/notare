//! The lists an add-object key offers (lines and instruments), and what
//! choosing from one does. Clefs, keys and meters are lists in their
//! popovers.

use notare_model::Notehead;

use super::*;
use crate::templates;

/// A list the editor offers for an add-object key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gallery {
    /// Slurs, hairpins and ottavas.
    Lines,
    /// Notehead shapes, brackets and stems.
    Noteheads,
    /// The articulations without a button: bows, mutes, harmonics.
    Articulations,
    /// Instruments.
    Instruments,
}

impl Gallery {
    /// The gallery's title.
    pub fn title(self) -> &'static str {
        match self {
            Gallery::Lines => "Lines",
            Gallery::Noteheads => "Noteheads",
            Gallery::Articulations => "More articulations",
            Gallery::Instruments => "Add instrument",
        }
    }
}

/// The lines in the L gallery: (name, line type).
const LINES: [(&str, LineKind); 7] = [
    ("Slur", LineKind::Slur),
    ("Crescendo hairpin", LineKind::Crescendo),
    ("Diminuendo hairpin", LineKind::Diminuendo),
    ("8va", LineKind::Ottava8va),
    ("8vb", LineKind::Ottava8vb),
    ("15ma", LineKind::Ottava15ma),
    ("15mb", LineKind::Ottava15mb),
];

/// The noteheads gallery: (name, mark).
const NOTEHEADS: [(&str, NoteMark); 12] = [
    ("Normal", NoteMark::Head(Notehead::Normal)),
    ("Cross", NoteMark::Head(Notehead::Cross)),
    ("Diamond", NoteMark::Head(Notehead::Diamond)),
    ("Cross in a circle", NoteMark::Head(Notehead::CircleCross)),
    ("Triangle up", NoteMark::Head(Notehead::TriangleUp)),
    ("Triangle down", NoteMark::Head(Notehead::TriangleDown)),
    ("Square", NoteMark::Head(Notehead::Square)),
    ("Slash", NoteMark::Head(Notehead::Slash)),
    ("No notehead", NoteMark::Head(Notehead::None)),
    ("In brackets (ghost note)", NoteMark::Ghost),
    ("No stem", NoteMark::NoStem),
    ("Let ring", NoteMark::LetRing),
];

/// The articulations gallery: (name, articulation).
const ARTICULATIONS: [(&str, Articulation); 12] = [
    ("Stress", Articulation::Stress),
    ("Unstress", Articulation::Unstress),
    ("Scoop", Articulation::Scoop),
    ("Plop", Articulation::Plop),
    ("Fall", Articulation::Fall),
    ("Doit", Articulation::Doit),
    ("Up-bow", Articulation::UpBow),
    ("Down-bow", Articulation::DownBow),
    ("Open", Articulation::Open),
    ("Stopped (+)", Articulation::Stopped),
    ("Harmonic", Articulation::Harmonic),
    ("Snap pizzicato", Articulation::SnapPizzicato),
];

/// The choices a gallery offers, in order; [`NoteInput::pick`] takes the index.
pub fn gallery_items(gallery: Gallery) -> Vec<String> {
    match gallery {
        Gallery::Lines => LINES.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Noteheads => NOTEHEADS.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Articulations => ARTICULATIONS.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Instruments => templates::INSTRUMENTS
            .iter()
            .map(|n| (*n).to_owned())
            .collect(),
    }
}

impl NoteInput {
    /// Applies a gallery choice (by index into [`gallery_items`]).
    pub fn pick(&mut self, doc: &mut Document, gallery: Gallery, index: usize) -> Effect {
        self.on_gap_rest(doc, |input, doc| input.try_pick(doc, gallery, index))
            .unwrap_or_else(|e| Effect::Status(e.to_string()))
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
                self.start_line(doc, *kind)
            }
            Gallery::Noteheads => match NOTEHEADS.get(index) {
                Some((_, mark)) => self.note_mark(doc, *mark),
                None => Ok(Effect::State),
            },
            Gallery::Articulations => match ARTICULATIONS.get(index) {
                Some((_, a)) => self.articulations(doc, &[*a]),
                None => Ok(Effect::State),
            },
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
