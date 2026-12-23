//! Percussion instruments the editor can add, with their drum maps.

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
