//! The names a score uses for clefs, barlines, articulations and other kinds
//! of things.
//!
//! These lists are open: a file may hold a name that is not here, because a
//! newer Notare wrote it. Such a name is read as `Other`, which keeps it to be
//! saved again, and whatever has it is drawn the plain way or not at all. So
//! adding a name never stops an older app from opening a file.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The longest name a file may hold, in bytes.
pub const MAX_NAME: usize = 40;

/// A name this version does not know, kept to be saved again. It is held in
/// place, so the kinds stay easy to copy and compare.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Name {
    len: u8,
    bytes: [u8; MAX_NAME],
}

impl Name {
    /// The name, or `None` when it is longer than [`MAX_NAME`].
    pub fn new(text: &str) -> Option<Name> {
        let mut bytes = [0; MAX_NAME];
        bytes
            .get_mut(..text.len())?
            .copy_from_slice(text.as_bytes());
        Some(Name {
            len: text.len() as u8,
            bytes,
        })
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).expect("made from text")
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Declares an open list of names: the known ones, each with the text a file
/// holds for it, and `Other`.
macro_rules! names {
    (
        $(#[$meta:meta])*
        $list:ident {
            $( $(#[$doc:meta])* $variant:ident = $text:literal, )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $list {
            $( $(#[$doc])* $variant, )+
            /// A name this version does not know.
            Other(Name),
        }

        impl $list {
            /// Every name this version knows.
            pub const KNOWN: &'static [$list] = &[$( $list::$variant, )+];

            /// The text a file holds. It never changes.
            pub fn as_str(&self) -> &str {
                match self {
                    $( $list::$variant => $text, )+
                    $list::Other(name) => name.as_str(),
                }
            }

            /// Reads the text of a file. `None` when it is longer than
            /// [`MAX_NAME`].
            pub fn parse(text: &str) -> Option<$list> {
                Some(match text {
                    $( $text => $list::$variant, )+
                    other => $list::Other(Name::new(other)?),
                })
            }
        }

        impl Serialize for $list {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $list {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                $list::parse(&text).ok_or_else(|| {
                    serde::de::Error::custom(format!(
                        "{text:?} is longer than the {MAX_NAME} letters a name may have"
                    ))
                })
            }
        }
    };
}

names! {
    /// Staff type. An unknown one is shown as a standard staff.
    #[derive(Default)]
    StaffType {
        /// Five lines with a pitch on each line and space.
        #[default]
        Standard = "standard",
        /// Tablature: a line for each string.
        Tab = "tab",
        /// Drums, placed by the staff's drum map.
        Percussion = "percussion",
    }
}

names! {
    /// Clef. An unknown one is read as a treble clef.
    Clef {
        /// Treble clef.
        Treble = "treble",
        /// Treble clef an octave up.
        Treble8va = "treble8va",
        /// Treble clef an octave down (tenor voice, guitar).
        Treble8vb = "treble8vb",
        /// Bass clef.
        Bass = "bass",
        /// Bass clef an octave up.
        Bass8va = "bass8va",
        /// Bass clef an octave down (double bass at sounding pitch).
        Bass8vb = "bass8vb",
        /// C clef on the bottom line.
        Soprano = "soprano",
        /// C clef on the second line.
        MezzoSoprano = "mezzoSoprano",
        /// C clef on the middle line.
        Alto = "alto",
        /// C clef on the fourth line.
        Tenor = "tenor",
        /// C clef on the top line.
        Baritone = "baritone",
        /// Percussion clef.
        Percussion = "percussion",
        /// Tab clef.
        Tab = "tab",
    }
}

names! {
    /// How a time signature is written. An unknown one is written with its
    /// two numbers.
    TimeSymbol {
        /// C, for 4/4.
        Common = "common",
        /// C with a line through it, for 2/2.
        Cut = "cut",
    }
}

names! {
    /// Major or minor.
    KeyMode {
        /// Major.
        Major = "major",
        /// Minor.
        Minor = "minor",
    }
}

names! {
    /// Beam override, as on Sibelius Keypad layout 3. An unknown one is
    /// beamed automatically.
    BeamMode {
        /// Begin a new beam at this note.
        Start = "start",
        /// Join the beam from the previous note.
        Middle = "middle",
        /// No beam.
        None = "none",
    }
}

names! {
    /// A mark on a note, chord or rest. An unknown one is not drawn.
    Articulation {
        /// Staccato.
        Staccato = "staccato",
        /// Staccatissimo.
        Staccatissimo = "staccatissimo",
        /// Accent.
        Accent = "accent",
        /// Tenuto.
        Tenuto = "tenuto",
        /// Marcato.
        Marcato = "marcato",
        /// Fermata.
        Fermata = "fermata",
        /// Breath mark, after the note.
        BreathMark = "breathMark",
        /// Caesura, after the note.
        Caesura = "caesura",
        /// Stressed syllable or beat.
        Stress = "stress",
        /// Unstressed syllable or beat.
        Unstress = "unstress",
        /// Slide up into the note from below (jazz).
        Scoop = "scoop",
        /// Drop into the note from above (jazz).
        Plop = "plop",
        /// Drop off the end of the note (jazz).
        Fall = "fall",
        /// Slide up off the end of the note (jazz).
        Doit = "doit",
        /// Up-bow (strings).
        UpBow = "upBow",
        /// Down-bow (strings).
        DownBow = "downBow",
        /// Open: a brass mute taken off, or a drum left to ring.
        Open = "open",
        /// Stopped or closed: brass, hi-hat, or left-hand pizzicato (+).
        Stopped = "stopped",
        /// Harmonic (a small circle).
        Harmonic = "harmonic",
        /// Snap pizzicato (Bartók pizzicato).
        SnapPizzicato = "snapPizzicato",
    }
}

names! {
    /// The kind of a grace note. An unknown one is drawn without a slash.
    Grace {
        /// Slashed.
        Acciaccatura = "acciaccatura",
        /// Unslashed.
        Appoggiatura = "appoggiatura",
    }
}

names! {
    /// How a note's accidental is shown. An unknown one is automatic.
    #[derive(Default)]
    AccidentalDisplay {
        /// Follow the key signature and earlier notes in the bar.
        #[default]
        Auto = "auto",
        /// Always show it.
        Show = "show",
        /// Never show it.
        Hide = "hide",
        /// Show it in parentheses.
        Courtesy = "courtesy",
    }
}

names! {
    /// The shape of a notehead. An unknown one is drawn as a normal notehead.
    Notehead {
        /// The usual oval.
        Normal = "normal",
        /// A cross.
        Cross = "cross",
        /// A cross in a circle.
        CircleCross = "circleCross",
        /// A diamond.
        Diamond = "diamond",
        /// A triangle pointing up.
        TriangleUp = "triangleUp",
        /// A triangle pointing down.
        TriangleDown = "triangleDown",
        /// A square.
        Square = "square",
        /// A slash.
        Slash = "slash",
        /// No notehead.
        None = "none",
    }
}

names! {
    /// The kind of a tremolo. An unknown one is not drawn.
    TremoloKind {
        /// Strokes through the stem of one note.
        Single = "single",
        /// Strokes between this note and the next one in its voice. Each of
        /// the two lasts half of the tremolo and is written as if it lasted
        /// all of it.
        WithNext = "withNext",
        /// A buzz roll (a z on the stem).
        Buzz = "buzz",
    }
}

names! {
    /// The kind of an arpeggio. An unknown one is drawn as a plain one.
    ArpeggioKind {
        /// A wavy line.
        Plain = "plain",
        /// A wavy line with an arrow pointing up.
        Up = "up",
        /// A wavy line with an arrow pointing down.
        Down = "down",
        /// A bracket: the notes are not spread.
        Bracket = "bracket",
    }
}

names! {
    /// The shape joining a group of staves. An unknown one is not drawn.
    BracketType {
        /// A bracket.
        Bracket = "bracket",
        /// A brace.
        Brace = "brace",
    }
}

names! {
    /// Straight or swing feel. An unknown one is played straight.
    Feel {
        /// Straight.
        Straight = "straight",
        /// Swing.
        Swing = "swing",
    }
}

names! {
    /// Barline styles. An unknown one is drawn as a single barline.
    #[derive(Default)]
    BarlineType {
        /// One thin line.
        #[default]
        Single = "single",
        /// Two thin lines.
        Double = "double",
        /// A thin and a thick line.
        Final = "final",
        /// A dashed line.
        Dashed = "dashed",
        /// A dotted line.
        Dotted = "dotted",
        /// A short line in the middle of the staff.
        Short = "short",
        /// A tick through the top line.
        Tick = "tick",
        /// No line.
        Hidden = "hidden",
    }
}

names! {
    /// The kind of a text. An unknown one is treated as plain text.
    TextType {
        /// Dynamics and mood words, below the staff.
        Expression = "expression",
        /// Playing instructions, above the staff.
        Technique = "technique",
        /// Any other text.
        Plain = "plain",
    }
}

names! {
    /// Whether a tuplet shows a bracket. An unknown one is automatic.
    #[derive(Default)]
    TupletBracket {
        /// Only when the notes are not beamed together.
        #[default]
        Auto = "auto",
        /// Always.
        Show = "show",
        /// Never.
        Hide = "hide",
    }
}

names! {
    /// The number shown on a tuplet. An unknown one shows the usual number.
    #[derive(Default)]
    TupletNumber {
        /// `3`.
        #[default]
        Actual = "actual",
        /// `3:2`.
        Ratio = "ratio",
        /// No number.
        None = "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_read_back() {
        for a in Articulation::KNOWN {
            assert_eq!(Articulation::parse(a.as_str()), Some(*a));
            assert!(!matches!(a, Articulation::Other(_)));
        }
        for c in Clef::KNOWN {
            assert_eq!(Clef::parse(c.as_str()), Some(*c));
        }
    }

    #[test]
    fn unknown_names_are_kept() {
        let clef: Clef = serde_json::from_str("\"gregorian\"").unwrap();
        assert!(matches!(clef, Clef::Other(_)));
        assert_eq!(serde_json::to_string(&clef).unwrap(), "\"gregorian\"");
        assert_eq!(format!("{clef:?}"), "Other(\"gregorian\")");
        assert_ne!(clef, Clef::parse("other").unwrap());
        let long = format!("\"{}\"", "x".repeat(MAX_NAME + 1));
        assert!(serde_json::from_str::<Clef>(&long).is_err());
    }
}
