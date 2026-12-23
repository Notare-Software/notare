//! Commands for Chord Diagrams.

use notare_model::{ChordDiagram, ChordSymbol, Fraction, Score};

use super::chords::chord_text;
use super::fretted::{NO_STRINGS, instrument_mut, tuning_in};
use super::lookup::{section_mut, slug, unique_in};
use super::{EditError, Outcome};
use crate::diagrams::{Shape, built_in};

/// The highest fret a diagram may have.
const TOP_FRET: u8 = 24;

pub(super) fn set_chord_diagrams(
    score: &mut Score,
    instrument: &str,
    on: bool,
) -> Result<Outcome, EditError> {
    let instrument = instrument_mut(score, instrument)?;
    if on && tuning_in(instrument).is_none() {
        return Err(NO_STRINGS);
    }
    instrument.show_chord_diagrams = on;
    // A diagram goes with its symbol.
    instrument.show_chord_symbols |= on;
    Ok(Outcome::default())
}

pub(super) fn set_chord_diagram(
    score: &mut Score,
    section: &str,
    at: Fraction,
    instrument: &str,
    shape: Option<Shape>,
    everywhere: bool,
) -> Result<Outcome, EditError> {
    let found = score.instruments.iter().find(|i| i.id == instrument);
    let tuning = found.and_then(tuning_in).ok_or(NO_STRINGS)?.clone();
    let strings = tuning.strings.len();
    if let Some(shape) = &shape {
        check(shape, strings)?;
    }
    let symbols = &section_mut(score, section)?.chord_symbols;
    let chord = symbols
        .iter()
        .find(|c| c.at == at && !c.no_chord)
        .ok_or(EditError::Invalid("no Chord Symbol there"))?
        .clone();
    let mine = |d: &ChordDiagram| d.is_for(&chord) && d.frets.len() == strings;
    let usual = built_in(&chord, &tuning).into_iter().next();

    if everywhere {
        let gone: Vec<String> = score
            .chord_diagrams
            .iter()
            .filter(|d| mine(d) || chord.diagram.as_ref() == Some(&d.id))
            .map(|d| d.id.clone())
            .collect();
        score.chord_diagrams.retain(|d| !gone.contains(&d.id));
        // Symbols that named one of them go back to the first, in `tidy`.
        if let Some(shape) = shape.filter(|s| usual.as_ref() != Some(s)) {
            add(score, &chord, shape);
        }
        return Ok(Outcome::default());
    }

    let first = score.chord_diagrams.iter().find(|d| mine(d)).map(Shape::of);
    let shown_elsewhere = first.clone().or_else(|| usual.clone());
    let id = match shape {
        Some(shape) if Some(&shape) != shown_elsewhere.as_ref() => {
            let same = |d: &&ChordDiagram| mine(d) && Shape::of(d) == shape;
            let known = score.chord_diagrams.iter().find(same);
            Some(match known.map(|d| d.id.clone()) {
                Some(id) => id,
                None => {
                    // The first diagram of a chord is the one its other
                    // symbols show, so theirs has to come before this one.
                    if let (None, Some(usual)) = (first, usual) {
                        add(score, &chord, usual);
                    }
                    add(score, &chord, shape)
                }
            })
        }
        _ => None,
    };
    let symbols = &mut section_mut(score, section)?.chord_symbols;
    for symbol in symbols.iter_mut().filter(|c| c.at == at) {
        symbol.diagram.clone_from(&id);
    }
    Ok(Outcome::default())
}

/// Stores a diagram for a chord and returns its id.
fn add(score: &mut Score, chord: &ChordSymbol, shape: Shape) -> String {
    let base = format!("cd-{}", slug(&chord_text(chord).replace('#', " sharp ")));
    let taken = score.chord_diagrams.iter().map(|d| d.id.as_str());
    let id = if taken.clone().any(|id| id == base) {
        unique_in(taken, &format!("{base}-"), 2)
    } else {
        base
    };
    score.chord_diagrams.push(ChordDiagram {
        id: id.clone(),
        root: chord.root.clone(),
        quality: chord.quality.clone(),
        extensions: chord.extensions.clone(),
        bass: chord.bass.clone(),
        frets: shape.frets,
        fingers: shape.fingers,
        barres: shape.barres,
        extra: Default::default(),
    });
    id
}

fn check(shape: &Shape, strings: usize) -> Result<(), EditError> {
    if shape.frets.len() != strings || shape.fingers.len() > strings {
        return Err(EditError::Invalid("a diagram has a fret for every string"));
    }
    if shape.frets.iter().all(Option::is_none) {
        return Err(EditError::Invalid(
            "a diagram needs a string that is played",
        ));
    }
    let barres = &shape.barres;
    let frets = shape.frets.iter().flatten().copied();
    if frets.chain(barres.iter().map(|b| b.fret)).max() > Some(TOP_FRET) {
        return Err(EditError::Invalid("a fret is 0 to 24"));
    }
    if barres
        .iter()
        .any(|b| b.fret == 0 || b.from == 0 || b.from >= b.to || usize::from(b.to) > strings)
    {
        return Err(EditError::Invalid("a barre is across several strings"));
    }
    Ok(())
}
