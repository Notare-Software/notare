//! The lists an add-object key offers (lines and instruments), and what
//! choosing from one does. Clefs, keys and meters are lists in their
//! popovers.

use notare_model::{Fraction, Instrument, Notehead, Score};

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
    /// The instruments the player at the selection can change to.
    InstrumentChange,
}

impl Gallery {
    /// The gallery's title.
    pub fn title(self) -> &'static str {
        match self {
            Gallery::Lines => "Lines",
            Gallery::Noteheads => "Noteheads",
            Gallery::Articulations => "More articulations",
            Gallery::Instruments => "Add instrument",
            Gallery::InstrumentChange => "Change instrument",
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

/// The choices of a gallery that offers the same ones everywhere.
fn gallery_items(gallery: Gallery) -> Vec<String> {
    match gallery {
        Gallery::Lines => LINES.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Noteheads => NOTEHEADS.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Articulations => ARTICULATIONS.iter().map(|(n, _)| (*n).to_owned()).collect(),
        Gallery::Instruments => templates::INSTRUMENTS
            .iter()
            .map(|n| (*n).to_owned())
            .collect(),
        Gallery::InstrumentChange => Vec::new(),
    }
}

impl NoteInput {
    /// The choices a gallery offers for the selection, in order.
    pub fn items(&self, score: &Score, gallery: Gallery) -> Vec<String> {
        match gallery {
            Gallery::InstrumentChange => self
                .player(score)
                .map(|(player, ..)| templates::changes_for(player))
                .unwrap_or_default(),
            _ => gallery_items(gallery),
        }
    }

    /// The instrument of the staff with the caret or the selection, with the
    /// section and the position there.
    fn player<'a>(&self, score: &'a Score) -> Option<(&'a Instrument, String, Fraction)> {
        let (loc, at) = self.position(score)?;
        let (player, _) = score.staff(&loc.staff)?;
        Some((player, loc.section, at))
    }

    /// Opens the list for Change Instrument.
    pub fn instrument_changes(&self, score: &Score) -> Effect {
        if self.player(score).is_none() {
            return Effect::Status("Select a note, a bar or a passage first".into());
        }
        if self.items(score, Gallery::InstrumentChange).is_empty() {
            return Effect::Status("A tab or drum staff can't change instrument".into());
        }
        Effect::Gallery(Gallery::InstrumentChange)
    }

    /// Changes the instrument from the caret or the selection on: to the end
    /// of a selected passage, else to the end of the section.
    fn change_instrument(&self, doc: &mut Document, index: usize) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((player, section, at)) = self.player(score) else {
            return Ok(Effect::State);
        };
        let names = templates::changes_for(player);
        let to = match names.get(index) {
            Some(_) if index == 0 => Some(player.clone()),
            Some(name) => templates::instrument(name),
            None => None,
        };
        let Some(to) = to else {
            return Ok(Effect::State);
        };
        let passage = self.cursor.range.as_ref().filter(|_| !self.active);
        let command = Command::ChangeInstrument {
            section,
            player: player.id.clone(),
            at,
            until: passage.map(|r| r.to),
            to: Some(to),
        };
        Ok(Effect::Edited(doc.apply(command)?))
    }

    /// Applies a gallery choice (by index into [`NoteInput::items`]).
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
            Gallery::InstrumentChange => self.change_instrument(doc, index),
        }
    }
}
