//! Percussion instruments the editor can add, with their drum maps, and what
//! a drum map can be made of.

use notare_model::{Clef, Drum, Instrument, Notehead, Staff, StaffType, StemDirection};

/// One drum: id, name, position in half spaces above the bottom line,
/// notehead, stem and General MIDI drum note.
type Spec = (&'static str, &'static str, i8, Notehead, StemDirection, u8);

use Notehead::{CircleCross, Cross, Diamond, Normal};
use StemDirection::{Down, Up};

/// A drum kit on five lines. Hands have their stems up and feet down.
const DRUM_KIT: &[Spec] = &[
    ("kick", "Kick", 1, Normal, Down, 36),
    ("hihat-pedal", "Hi-hat pedal", -1, Cross, Down, 44),
    ("snare", "Snare", 5, Normal, Up, 38),
    ("side-stick", "Side stick", 5, Cross, Up, 37),
    ("floor-tom", "Floor tom", 3, Normal, Up, 43),
    ("low-tom", "Low tom", 6, Normal, Up, 47),
    ("high-tom", "High tom", 7, Normal, Up, 50),
    ("hihat", "Hi-hat", 9, Cross, Up, 42),
    ("hihat-open", "Open hi-hat", 9, CircleCross, Up, 46),
    ("ride", "Ride", 8, Cross, Up, 51),
    ("ride-bell", "Ride bell", 8, Diamond, Up, 53),
    ("crash", "Crash", 10, Cross, Up, 49),
    ("crash-2", "Crash 2", 11, Cross, Up, 57),
];

/// General MIDI has no cajon: a kick and a snare are the nearest.
const CAJON: &[Spec] = &[
    ("bass", "Bass", -1, Normal, Up, 36),
    ("slap", "Slap", 1, Normal, Up, 38),
];

/// A percussion instrument by name, or `None` for a name that is not one. Ids
/// are left empty, as in [`crate::templates::instrument`].
pub(crate) fn instrument(name: &str) -> Option<Instrument> {
    // (type, short name, staff lines, drums)
    let (kind, short, lines, drums): (_, _, _, &[Spec]) = match name {
        "Drum Kit" => ("percussion.drumset", "Dr.", None, DRUM_KIT),
        "Cajon" => ("percussion.cajon", "Caj.", Some(1), CAJON),
        "Tambourine" => (
            "percussion.tambourine",
            "Tamb.",
            Some(1),
            &[("tambourine", "Tambourine", 0, Normal, Up, 54)],
        ),
        // The maracas are the nearest General MIDI sound.
        "Shaker" => (
            "percussion.shaker",
            "Shk.",
            Some(1),
            &[("shaker", "Shaker", 0, Normal, Up, 70)],
        ),
        "Claps" => (
            "percussion.claps",
            "Clp.",
            Some(1),
            &[("clap", "Clap", 0, Cross, Up, 39)],
        ),
        _ => return None,
    };
    let drums = drums.iter().map(|&(id, name, position, head, stem, midi)| {
        let drum = Drum {
            name: name.to_owned(),
            position,
            head: (head != Normal).then_some(head),
            stem: Some(stem),
            midi: Some(midi),
            extra: Default::default(),
        };
        (id.to_owned(), drum)
    });
    Some(Instrument {
        id: String::new(),
        instrument_type: Some(kind.to_owned()),
        name: name.to_owned(),
        short_name: Some(short.to_owned()),
        transposition: None,
        staves: vec![Staff {
            id: String::new(),
            staff_type: StaffType::Percussion,
            clef: Clef::Percussion,
            lines,
            tuning: None,
            drums: drums.collect(),
            follows: None,
            extra: Default::default(),
        }],
        show_chord_symbols: false,
        show_chord_diagrams: false,
        playback: None,
        extra: Default::default(),
    })
}

/// The noteheads a drum can have, with their names.
pub const HEADS: &[(Notehead, &str)] = &[
    (Notehead::Normal, "Normal"),
    (Notehead::Cross, "Cross"),
    (Notehead::CircleCross, "Circled cross"),
    (Notehead::Diamond, "Diamond"),
    (Notehead::TriangleUp, "Triangle up"),
    (Notehead::TriangleDown, "Triangle down"),
    (Notehead::Square, "Square"),
    (Notehead::Slash, "Slash"),
];

/// General MIDI's drum notes, with their names.
pub const SOUNDS: &[(u8, &str)] = &[
    (35, "Acoustic bass drum"),
    (36, "Bass drum"),
    (37, "Side stick"),
    (38, "Acoustic snare"),
    (39, "Hand clap"),
    (40, "Electric snare"),
    (41, "Low floor tom"),
    (42, "Closed hi-hat"),
    (43, "High floor tom"),
    (44, "Pedal hi-hat"),
    (45, "Low tom"),
    (46, "Open hi-hat"),
    (47, "Low-mid tom"),
    (48, "High-mid tom"),
    (49, "Crash cymbal 1"),
    (50, "High tom"),
    (51, "Ride cymbal 1"),
    (52, "Chinese cymbal"),
    (53, "Ride bell"),
    (54, "Tambourine"),
    (55, "Splash cymbal"),
    (56, "Cowbell"),
    (57, "Crash cymbal 2"),
    (58, "Vibraslap"),
    (59, "Ride cymbal 2"),
    (60, "High bongo"),
    (61, "Low bongo"),
    (62, "Mute high conga"),
    (63, "Open high conga"),
    (64, "Low conga"),
    (65, "High timbale"),
    (66, "Low timbale"),
    (67, "High agogo"),
    (68, "Low agogo"),
    (69, "Cabasa"),
    (70, "Maracas"),
    (71, "Short whistle"),
    (72, "Long whistle"),
    (73, "Short guiro"),
    (74, "Long guiro"),
    (75, "Claves"),
    (76, "High wood block"),
    (77, "Low wood block"),
    (78, "Mute cuica"),
    (79, "Open cuica"),
    (80, "Mute triangle"),
    (81, "Open triangle"),
];

/// Where a drum is written, in words: "Line 1" is the bottom line of a staff
/// with this many lines and "Space 1" the space above it.
pub fn position_name(position: i8, lines: u8) -> String {
    let top = 2 * (i32::from(lines.max(1)) - 1);
    let position = i32::from(position);
    // Half spaces past the staff: 1 is the space beside it, 2 a ledger line.
    let outside = |past: i32, side: &str| match (past, past % 2) {
        (1, _) => format!("Just {side}"),
        (_, 0) => format!("Ledger line {} {side}", past / 2),
        _ => format!("Space {} {side}", past / 2 + 1),
    };
    match position {
        p if p < 0 => outside(-p, "below"),
        p if p > top => outside(p - top, "above"),
        _ if top == 0 => "On the line".into(),
        p if p % 2 == 0 => format!("Line {}", p / 2 + 1),
        p => format!("Space {}", p / 2 + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::position_name;

    #[test]
    fn places_have_names() {
        let names = |lines, places: &[i8]| -> Vec<String> {
            places.iter().map(|p| position_name(*p, lines)).collect()
        };
        assert_eq!(
            names(5, &[-2, -1, 0, 1, 5, 8, 9, 10, 11]),
            [
                "Ledger line 1 below",
                "Just below",
                "Line 1",
                "Space 1",
                "Space 3",
                "Line 5",
                "Just above",
                "Ledger line 1 above",
                "Space 2 above",
            ]
        );
        assert_eq!(
            names(1, &[-1, 0, 1]),
            ["Just below", "On the line", "Just above"]
        );
    }
}
