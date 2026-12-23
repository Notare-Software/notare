//! Chord Diagrams: the built-in shapes for guitar and ukulele, and which
//! diagram an instrument shows for a Chord Symbol.
//!
//! A shape is stored as frets counted from the capo, like tab, for the chord
//! that sounds. So a built-in shape is looked up for the chord the hand plays:
//! with a capo on fret 2, a D is played as a C.

use notare_model::{Barre, ChordDiagram, ChordSymbol, Instrument, Score, Transposition, Tuning};

use crate::edit::tuning_in;
use crate::transpose::{pitch_class, transpose_note_name};

/// The highest fret of a built-in shape.
const TOP_FRET: u8 = 15;

/// What a Chord Diagram shows, without the chord it is for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    /// The fret on each string, from string 1, the highest: 0 is open, and
    /// `None` is not played.
    pub frets: Vec<Option<u8>>,
    /// The finger on each string, or nothing.
    pub fingers: Vec<Option<String>>,
    /// Fingers laid across several strings.
    pub barres: Vec<Barre>,
}

impl Shape {
    /// The shape of a stored diagram.
    pub fn of(diagram: &ChordDiagram) -> Shape {
        Shape {
            frets: diagram.frets.clone(),
            fingers: diagram.fingers.clone(),
            barres: diagram.barres.clone(),
        }
    }

    /// The first and last fret to draw: from the nut when the shape fits
    /// there, and at least four.
    pub fn window(&self) -> (u8, u8) {
        let pressed = || self.frets.iter().flatten().copied().filter(|f| *f > 0);
        let barres = self.barres.iter().map(|b| b.fret);
        let low = pressed().chain(barres.clone()).min().unwrap_or(1).max(1);
        let high = pressed().chain(barres).max().unwrap_or(1);
        let first = if high <= 4 { 1 } else { low };
        (first, high.max(first + 3))
    }
}

/// The intervals of a chord above its root, in half steps.
struct Tones {
    quality: &'static str,
    /// Those a shape must have.
    needed: &'static [u8],
    /// Those it may have too.
    others: &'static [u8],
}

const fn tones(quality: &'static str, needed: &'static [u8], others: &'static [u8]) -> Tones {
    Tones {
        quality,
        needed,
        others,
    }
}

/// The chords that have built-in shapes: the quality with its extensions.
const TONES: &[Tones] = &[
    tones("maj", &[0, 4], &[7]),
    tones("min", &[0, 3], &[7]),
    tones("5", &[0, 7], &[]),
    tones("6", &[4, 9], &[0, 7]),
    tones("min6", &[3, 9], &[0, 7]),
    tones("7", &[4, 10], &[0, 7]),
    tones("min7", &[3, 10], &[0, 7]),
    tones("maj7", &[4, 11], &[0, 7]),
    tones("minMaj7", &[3, 11], &[0, 7]),
    tones("sus2", &[0, 2, 7], &[]),
    tones("sus4", &[0, 5, 7], &[]),
    tones("7sus4", &[5, 10], &[0, 7]),
    tones("add9", &[0, 2, 4], &[7]),
    tones("9", &[2, 4, 10], &[0, 7]),
    tones("min9", &[2, 3, 10], &[0, 7]),
    tones("maj9", &[2, 4, 11], &[0, 7]),
    tones("13", &[4, 9, 10], &[0, 2, 7]),
    tones("7b9", &[1, 4, 10], &[0, 7]),
    tones("7#9", &[3, 4, 10], &[0, 7]),
    tones("aug", &[0, 4, 8], &[]),
    tones("dim", &[0, 3, 6], &[]),
    tones("dim7", &[0, 3, 6, 9], &[]),
    tones("halfDim7", &[3, 6, 10], &[0]),
];

/// The quality and extensions of a chord as [`TONES`] has them.
fn tones_of(chord: &ChordSymbol) -> Option<&'static Tones> {
    if chord.no_chord {
        return None;
    }
    let quality = match chord.quality.as_str() {
        "major" => "maj",
        "minor" => "min",
        "dom7" => "7",
        "sus" => "sus4",
        "dim7" | "halfDim7" => return named(&chord.quality, chord),
        q => q,
    };
    named(quality, chord)
}

fn named(quality: &str, chord: &ChordSymbol) -> Option<&'static Tones> {
    let name = format!("{quality}{}", chord.extensions.concat());
    let name = match name.as_str() {
        "maj6" => "6",
        "majadd9" => "add9",
        "minmaj7" => "minMaj7",
        "7sus" => "7sus4",
        "min7b5" => "halfDim7",
        name => name,
    };
    TONES.iter().find(|t| t.quality == name)
}

/// A shape near the nut: the quality, the root it has there, and its frets
/// from the lowest string, with `x` for a string that is not played.
struct Near {
    quality: &'static str,
    root: u8,
    frets: &'static str,
    /// Whether it can move up the neck, with a barre where it has open
    /// strings.
    moves: bool,
}

const fn open(quality: &'static str, root: u8, frets: &'static str) -> Near {
    Near {
        quality,
        root,
        frets,
        moves: false,
    }
}

const fn moves(quality: &'static str, root: u8, frets: &'static str) -> Near {
    Near {
        quality,
        root,
        frets,
        moves: true,
    }
}

const C: u8 = 0;
const D: u8 = 2;
const E: u8 = 4;
const F: u8 = 5;
const G: u8 = 7;
const A: u8 = 9;
const BB: u8 = 10;
const B: u8 = 11;

/// The strings the guitar shapes are for, from the lowest.
const GUITAR_STRINGS: &[u8] = &[E, A, D, G, B, E];

const GUITAR: &[Near] = &[
    open("maj", C, "x32010"),
    open("maj", G, "320003"),
    moves("maj", E, "022100"),
    moves("maj", A, "x02220"),
    moves("maj", D, "xx0232"),
    moves("min", E, "022000"),
    moves("min", A, "x02210"),
    moves("min", D, "xx0231"),
    moves("5", E, "022xxx"),
    moves("5", A, "x022xx"),
    moves("5", D, "xx023x"),
    open("6", C, "x32210"),
    open("6", G, "320000"),
    moves("6", E, "022120"),
    moves("6", A, "x02222"),
    moves("6", D, "xx0202"),
    moves("min6", E, "022020"),
    moves("min6", A, "x02212"),
    moves("min6", D, "xx0201"),
    open("7", C, "x32310"),
    open("7", G, "320001"),
    open("7", B, "x21202"),
    moves("7", E, "020100"),
    moves("7", A, "x02020"),
    moves("7", D, "xx0212"),
    moves("min7", E, "020000"),
    moves("min7", A, "x02010"),
    moves("min7", D, "xx0211"),
    open("maj7", C, "x32000"),
    open("maj7", G, "320002"),
    open("maj7", F, "xx3210"),
    moves("maj7", E, "021100"),
    moves("maj7", A, "x02120"),
    moves("maj7", D, "xx0222"),
    moves("minMaj7", E, "021000"),
    moves("minMaj7", A, "x02110"),
    moves("minMaj7", D, "xx0221"),
    open("sus2", C, "x30033"),
    open("sus2", G, "3x0233"),
    moves("sus2", A, "x02200"),
    moves("sus2", D, "xx0230"),
    open("sus4", C, "x33011"),
    open("sus4", G, "3x0013"),
    moves("sus4", E, "022200"),
    moves("sus4", A, "x02230"),
    moves("sus4", D, "xx0233"),
    moves("7sus4", E, "020200"),
    moves("7sus4", A, "x02030"),
    moves("7sus4", D, "xx0213"),
    open("add9", C, "x32030"),
    open("add9", G, "3x0203"),
    open("add9", F, "xx3213"),
    open("add9", E, "022102"),
    open("add9", A, "x02420"),
    moves("add9", BB, "x10311"),
    open("9", G, "3x0201"),
    moves("9", E, "020102"),
    moves("9", BB, "x10111"),
    open("min9", E, "020002"),
    moves("min9", B, "x2022x"),
    open("maj9", C, "x30000"),
    moves("maj9", BB, "x1021x"),
    moves("13", E, "0x0120"),
    moves("13", A, "x02022"),
    moves("7b9", E, "020101"),
    moves("7b9", BB, "x1010x"),
    moves("7#9", BB, "x1012x"),
    open("aug", E, "032110"),
    moves("aug", D, "xx0332"),
    moves("aug", A, "x03221"),
    moves("dim", A, "x0121x"),
    moves("dim", D, "xx0131"),
    moves("dim7", F, "1x010x"),
    moves("dim7", D, "xx0101"),
    moves("dim7", A, "x01212"),
    moves("halfDim7", F, "1x110x"),
    moves("halfDim7", A, "x0101x"),
    moves("halfDim7", D, "xx0111"),
];

/// The strings the ukulele shapes are for, from the fourth.
const UKULELE_STRINGS: &[u8] = &[G, C, E, A];

const UKULELE: &[Near] = &[
    moves("maj", C, "0003"),
    moves("maj", A, "2100"),
    moves("maj", G, "0232"),
    moves("maj", F, "2010"),
    moves("maj", D, "2220"),
    moves("min", A, "2000"),
    moves("min", D, "2210"),
    open("min", E, "0432"),
    moves("min", G, "0231"),
    moves("min", C, "0333"),
    moves("min", F, "1013"),
    moves("5", C, "0033"),
    open("5", G, "0235"),
    moves("6", C, "0000"),
    moves("6", G, "0202"),
    moves("6", F, "2213"),
    moves("min6", D, "2212"),
    moves("min6", E, "0102"),
    moves("min6", G, "0201"),
    moves("7", C, "0001"),
    moves("7", A, "0100"),
    moves("7", G, "0212"),
    moves("7", E, "1202"),
    moves("7", D, "2223"),
    moves("7", F, "2313"),
    moves("min7", A, "0000"),
    moves("min7", D, "2213"),
    moves("min7", E, "0202"),
    moves("min7", G, "0211"),
    moves("min7", F, "1313"),
    moves("maj7", C, "0002"),
    moves("maj7", G, "0222"),
    moves("maj7", A, "1100"),
    moves("maj7", E, "1302"),
    moves("maj7", D, "2224"),
    moves("maj7", F, "2413"),
    moves("minMaj7", A, "1000"),
    moves("minMaj7", D, "2214"),
    moves("sus2", C, "0233"),
    moves("sus2", D, "2200"),
    moves("sus2", G, "0230"),
    moves("sus2", F, "0013"),
    moves("sus4", C, "0013"),
    moves("sus4", D, "0230"),
    moves("sus4", G, "0233"),
    moves("sus4", A, "2200"),
    moves("sus4", F, "3011"),
    moves("7sus4", C, "0011"),
    moves("7sus4", G, "0213"),
    moves("7sus4", A, "0200"),
    moves("7sus4", D, "2233"),
    moves("add9", C, "0203"),
    moves("add9", F, "0010"),
    moves("add9", G, "2232"),
    moves("9", C, "0201"),
    moves("9", G, "2212"),
    moves("9", A, "0102"),
    moves("9", F, "2333"),
    moves("maj9", C, "0202"),
    moves("7b9", C, "0101"),
    moves("7b9", A, "0101"),
    moves("7b9", G, "1212"),
    moves("aug", C, "1003"),
    moves("aug", E, "1003"),
    moves("aug", F, "2110"),
    moves("aug", A, "2110"),
    moves("aug", G, "0332"),
    moves("dim", G, "0131"),
    moves("dim", BB, "3101"),
    moves("dim7", G, "0101"),
    moves("dim7", BB, "0101"),
    moves("dim7", E, "0101"),
    moves("dim7", 1, "0101"),
    moves("halfDim7", B, "2212"),
    moves("halfDim7", E, "0201"),
    moves("halfDim7", D, "1213"),
    moves("halfDim7", 1, "0102"),
];

/// The built-in shapes that fit a tuning, with how far its strings are above
/// the ones they are for. Only the distances between the strings count, so a
/// guitar tuned a half step down has them too.
fn fitting(tuning: &Tuning) -> Option<(&'static [Near], u8)> {
    let strings: Vec<i32> = tuning.strings.iter().rev().map(|s| s.midi()).collect();
    [(GUITAR_STRINGS, GUITAR), (UKULELE_STRINGS, UKULELE)]
        .into_iter()
        .find_map(|(usual, shapes)| {
            let up = (strings.first()? - i32::from(usual[0])).rem_euclid(12);
            let fits = strings.len() == usual.len()
                && strings
                    .iter()
                    .zip(usual)
                    .all(|(s, u)| (s - i32::from(*u) - up).rem_euclid(12) == 0);
            fits.then_some((shapes, up as u8))
        })
}

/// A shape moved up the neck by some frets.
fn moved(near: &Near, by: u8) -> Shape {
    let frets: Vec<Option<u8>> = near
        .frets
        .chars()
        .rev()
        .map(|c| c.to_digit(10).map(|f| f as u8 + by))
        .collect();
    let at_nut = |f: &Option<u8>| *f == Some(by);
    let ends = (
        frets.iter().position(at_nut),
        frets.iter().rposition(at_nut),
    );
    let barres = match ends {
        (Some(from), Some(to)) if by > 0 && from < to => vec![Barre {
            fret: by,
            from: from as u8 + 1,
            to: to as u8 + 1,
            extra: Default::default(),
        }],
        _ => Vec::new(),
    };
    Shape {
        frets,
        fingers: Vec::new(),
        barres,
    }
}

/// The built-in shapes of a chord on strings tuned like this, the usual one
/// first. A chord over another bass note gets the shapes that have that note
/// at the bottom; on a ukulele, which has no bass, the bass note is left out.
/// Empty for a chord or a tuning that Notare has no shapes for.
pub fn built_in(chord: &ChordSymbol, tuning: &Tuning) -> Vec<Shape> {
    let Some((shapes, up)) = fitting(tuning) else {
        return Vec::new();
    };
    let Some(tones) = tones_of(chord) else {
        return Vec::new();
    };
    // The chord the hand plays, on strings tuned as usual.
    let played = |name: &str| {
        let pc = i32::from(pitch_class(name)?);
        Some((pc - i32::from(up) - i32::from(tuning.capo)).rem_euclid(12) as u8)
    };
    let Some(root) = played(&chord.root) else {
        return Vec::new();
    };
    let guitar = shapes.len() == GUITAR.len() && std::ptr::eq(shapes, GUITAR);
    let bass = chord.bass.as_deref().and_then(played);
    let bass = bass.filter(|b| guitar && *b != root);
    let mut found: Vec<(u8, Shape)> = Vec::new();
    for near in shapes.iter().filter(|s| s.quality == tones.quality) {
        let by = (root + 12 - near.root) % 12;
        if by > 0 && !near.moves {
            continue;
        }
        let shape = moved(near, by);
        let shape = match bass {
            Some(bass) => over_bass(shape, bass, root, tones),
            None => Some(shape),
        };
        let Some(shape) = shape else { continue };
        let top = shape.frets.iter().flatten().copied().max().unwrap_or(0);
        if top > TOP_FRET || found.iter().any(|f| f.1 == shape) {
            continue;
        }
        // Shapes on four strings of a guitar are the usual ones only near the
        // nut.
        let few = guitar && by > 0 && near.frets.starts_with("xx");
        found.push((top + if few { 5 } else { 0 }, shape));
    }
    // Nearest the nut, and then the one with the most open strings.
    found.sort_by_key(|(top, shape)| {
        let pressed = shape.frets.iter().filter(|f| **f != Some(0));
        (*top, pressed.count())
    });
    found.into_iter().map(|f| f.1).collect()
}

/// A guitar shape with another note at the bottom. A string below the shape
/// plays it, or a string of the shape that has it is the lowest one left, or
/// the lowest note moves to it. `None` when the hand can't reach one.
fn over_bass(mut shape: Shape, bass: u8, root: u8, tones: &Tones) -> Option<Shape> {
    let strings: Vec<u8> = GUITAR_STRINGS.iter().rev().copied().collect();
    let sounds = |s: usize, f: u8| (strings[s] + f) % 12;
    let lowest = shape.frets.iter().rposition(Option::is_some)?;
    let open_strings = shape.barres.is_empty();
    let pressed = || shape.frets.iter().flatten().copied().filter(|f| *f > 0);
    let low = pressed().min().unwrap_or(1);
    let high = pressed().max().unwrap_or(1);
    // Four frets, with the shape's own among them.
    let reach = high.saturating_sub(3).max(1)..=low + 3;
    let on = |s: usize| {
        let nut = std::iter::once(0).filter(|_| open_strings);
        nut.chain(reach.clone()).find(|f| sounds(s, *f) == bass)
    };
    if let Some((string, fret)) = (lowest + 1..strings.len()).find_map(|s| Some((s, on(s)?))) {
        for between in lowest + 1..string {
            let above = (sounds(between, 0) + 12 - root) % 12;
            let rings = tones.needed.contains(&above) || tones.others.contains(&above);
            shape.frets[between] = (open_strings && rings).then_some(0);
        }
        shape.frets[string] = Some(fret);
        return Some(shape);
    }
    let has = |s: &usize| shape.frets[*s].is_some_and(|f| sounds(*s, f) == bass);
    if let Some(inner) = (3..=lowest).rev().find(has) {
        shape.frets[inner + 1..].fill(None);
        for barre in &mut shape.barres {
            barre.to = barre.to.min(inner as u8 + 1);
        }
        shape.barres.retain(|b| b.from < b.to);
        return Some(shape);
    }
    let fret = on(lowest).filter(|_| open_strings)?;
    shape.frets[lowest] = Some(fret);
    Some(shape)
}

/// Whether a stored diagram can be for this chord on these strings. One that
/// was made for another tuning or capo sounds as something else; it is known
/// by most of its notes being strange to the chord.
fn sounds_like(diagram: &ChordDiagram, chord: &ChordSymbol, tuning: &Tuning) -> bool {
    let (Some(tones), Some(root)) = (tones_of(chord), pitch_class(&chord.root)) else {
        return true;
    };
    let bass = chord.bass.as_deref().and_then(pitch_class);
    let notes = diagram.frets.iter().zip(&tuning.strings);
    let notes: Vec<bool> = notes
        .filter_map(|(fret, string)| {
            let pc = string.midi() + i32::from((*fret)?) + i32::from(tuning.capo);
            let above = (pc - i32::from(root)).rem_euclid(12) as u8;
            let known = tones.needed.contains(&above) || tones.others.contains(&above);
            Some(known || bass.is_some_and(|b| i32::from(b) == pc.rem_euclid(12)))
        })
        .collect();
    let fitting = notes.iter().filter(|n| **n).count();
    fitting * 2 >= notes.len()
}

/// The stored diagrams of a chord that an instrument tuned like this can
/// show, the one it does show first.
pub fn stored<'a>(
    score: &'a Score,
    chord: &'a ChordSymbol,
    tuning: &'a Tuning,
) -> impl Iterator<Item = &'a ChordDiagram> {
    let all = &score.chord_diagrams;
    let named = all.iter().filter(|d| chord.diagram.as_ref() == Some(&d.id));
    let others = all
        .iter()
        .filter(|d| chord.diagram.as_ref() != Some(&d.id) && d.is_for(chord));
    named.chain(others).filter(move |d| {
        d.frets.len() == tuning.strings.len()
            && (sounds_like(d, chord, tuning) || built_in(chord, tuning).is_empty())
    })
}

/// A Chord Symbol as it sounds in another key.
pub fn transposed(chord: &ChordSymbol, interval: Transposition) -> ChordSymbol {
    if interval.chromatic == 0 && interval.diatonic == 0 {
        return chord.clone();
    }
    ChordSymbol {
        root: transpose_note_name(&chord.root, interval),
        bass: chord
            .bass
            .as_ref()
            .map(|b| transpose_note_name(b, interval)),
        // It was chosen for the chord in its own key.
        diagram: None,
        ..chord.clone()
    }
}

/// The shape an instrument shows for a Chord Symbol: the diagram stored for
/// it, or else the usual built-in one. `None` for a chord without either, and
/// on an instrument without strings.
pub fn shape_for(score: &Score, instrument: &Instrument, chord: &ChordSymbol) -> Option<Shape> {
    let tuning = tuning_in(instrument).filter(|_| !chord.no_chord)?;
    let stored = stored(score, chord, tuning).next().map(Shape::of);
    stored.or_else(|| built_in(chord, tuning).into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::parse_chord;
    use crate::tunings;

    fn guitar() -> Tuning {
        tunings::parse("E2 A2 D3 G3 B3 E4").unwrap()
    }

    fn ukulele() -> Tuning {
        tunings::parse("G4 C4 E4 A4").unwrap()
    }

    /// The frets from the lowest string, as they are written in books.
    fn text(shape: &Shape) -> String {
        let fret = |f: &Option<u8>| f.map_or("x".into(), |f| format!("{f}"));
        let frets: Vec<String> = shape.frets.iter().rev().map(fret).collect();
        let high = frets.iter().any(|f| f.len() > 1);
        frets.join(if high { " " } else { "" })
    }

    fn first(chord: &str, tuning: &Tuning) -> String {
        let shapes = built_in(&parse_chord(chord).unwrap(), tuning);
        shapes.first().map(text).unwrap_or_default()
    }

    /// Every shape of every root has the notes of its chord and no other.
    #[test]
    fn built_in_shapes_have_the_right_notes() {
        let roots = [
            "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ];
        for tuning in [guitar(), ukulele()] {
            for tones in TONES {
                for root in roots {
                    let mut chord = parse_chord(root).unwrap();
                    chord.quality = tones.quality.to_owned();
                    let shapes = built_in(&chord, &tuning);
                    let guitar = tuning.strings.len() == 6;
                    let few = ["min9", "13", "7#9"].contains(&tones.quality);
                    assert!(
                        !shapes.is_empty() || (!guitar && few),
                        "{root}{} has no shape",
                        tones.quality
                    );
                    let root_pc = i32::from(pitch_class(root).unwrap());
                    for shape in shapes {
                        let notes = shape.frets.iter().zip(&tuning.strings);
                        let above: Vec<u8> = notes
                            .filter_map(|(f, s)| Some(s.midi() + i32::from((*f)?) - root_pc))
                            .map(|n| n.rem_euclid(12) as u8)
                            .collect();
                        let name = format!("{root}{} {}", tones.quality, text(&shape));
                        for n in &above {
                            let known = tones.needed.contains(n) || tones.others.contains(n);
                            assert!(known, "{name}: {n} half steps above the root");
                        }
                        for n in tones.needed {
                            assert!(above.contains(n), "{name}: lacks {n}");
                        }
                        let pressed = shape.frets.iter().flatten().filter(|f| **f > 0);
                        let (low, high) = (pressed.clone().min(), pressed.max());
                        if let (Some(low), Some(high)) = (low, high) {
                            assert!(high - low <= 4, "{name}: too far for a hand");
                        }
                        // Barres are on frets that are pressed there.
                        for b in &shape.barres {
                            let across = &shape.frets[b.from as usize - 1..b.to as usize];
                            assert!(across.iter().flatten().all(|f| *f >= b.fret), "{name}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_usual_shape_comes_first() {
        for (chord, frets) in [
            ("C", "x32010"),
            ("D", "xx0232"),
            ("E", "022100"),
            ("F", "133211"),
            ("G", "320003"),
            ("A", "x02220"),
            ("Bb", "x13331"),
            ("B", "x24442"),
            ("Am", "x02210"),
            ("Bm", "x24432"),
            ("Em7", "020000"),
            ("G7", "320001"),
            ("B7", "x21202"),
            ("Cadd9", "x32030"),
            ("Dsus4", "xx0233"),
            ("Fmaj7", "xx3210"),
            ("D/F#", "200232"),
            ("G/B", "x20003"),
            ("C/G", "332010"),
            ("Am/G", "302210"),
            ("D/A", "x00232"),
            ("C/E", "032010"),
        ] {
            assert_eq!(first(chord, &guitar()), frets, "{chord}");
        }
        for (chord, frets) in [
            ("C", "0003"),
            ("Am", "2000"),
            ("F", "2010"),
            ("G", "0232"),
            ("G7", "0212"),
            ("D", "2220"),
            ("Bb", "3211"),
            ("Em", "0432"),
            ("C/E", "0003"),
        ] {
            assert_eq!(first(chord, &ukulele()), frets, "{chord}");
        }
        let f = &built_in(&parse_chord("F").unwrap(), &guitar())[0];
        assert_eq!((f.barres[0].from, f.barres[0].to), (1, 6));
        assert_eq!(f.window(), (1, 4));
    }

    #[test]
    fn chords_and_tunings_without_shapes() {
        assert_eq!(first("C7alt", &guitar()), "");
        assert_eq!(first("N.C.", &guitar()), "");
        for strings in ["D2 A2 D3 G3 A3 D4", "E1 A1 D2 G2"] {
            assert_eq!(first("C", &tunings::parse(strings).unwrap()), "");
        }
    }

    #[test]
    fn the_capo_and_the_tuning_choose_the_shape() {
        let capo = Tuning {
            capo: 2,
            ..guitar()
        };
        assert_eq!(first("D", &capo), "x32010");
        let down = tunings::parse("Eb2 Ab2 Db3 Gb3 Bb3 Eb4").unwrap();
        assert_eq!(first("Eb", &down), "022100");
        let baritone = tunings::parse("D3 G3 B3 E4").unwrap();
        assert_eq!(first("G", &baritone), "0003");
    }
}
