//! Popovers: one small text field for each kind of marking, and what each
//! understands. They are the same in every key map; only the keys that open
//! them differ.
//!
//! [`NoteInput::enter`] writes an entry. Text it can't read comes back as a
//! message to show under the field, which stays open.

use notare_model::{
    Articulation, BarlineType, BeatGroups, Clef, Feel, Fraction, Key, KeyMode, Line, LineKind,
    Score, Section, Tempo, Text, TextType, TimeSignature, TimeSymbol, Transposition,
};

use super::note_marks::{parse_fingering, parse_note_ornament, parse_tremolo};
use super::*;
use crate::bars;

/// A popover: what the text typed into the field makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Popover {
    /// `p`, `mp<f`, `cresc`.
    Dynamics,
    /// `Eb`, `f#`, `open`.
    Key,
    /// `3/4`, `4/4,1`, `2+3/8`.
    Time,
    /// `Allegro`, `q=120`, `rit.`.
    Tempo,
    /// `bass`, `8va`.
    Clef,
    /// `2`, `-2`, `3q`, `||`.
    Bars,
    /// `tr`, `gliss`, `arp`, `scoop`.
    Ornaments,
    /// `3`, `1,3,5`.
    Fingerings,
    /// `//`, `///2`, `z`.
    Tremolos,
    /// `pizz`, `arco`.
    Techniques,
    /// `fermata`, `breath`.
    Holds,
    /// Free text on a staff.
    StaffText,
    /// Free text above the system.
    SystemText,
    /// Syllables, typed note by note. The editor writes these itself, as a
    /// linked repeat has lyrics of its own.
    Lyrics,
    /// `Cmaj7`, `G/B`.
    Chords,
    /// The next Rehearsal Mark, or the one typed.
    RehearsalMark,
    /// `3`, `-6`, `t3`: adds intervals or transposes.
    NoteTools,
    /// `3:2`, `5:4x`.
    Tuplet,
    /// `Guitar`: the instrument whose music is shown as cue notes.
    Cue,
}

/// Something written with a popover that is already in the score, which can
/// be opened in one again.
#[derive(Debug, Clone, PartialEq)]
pub enum Marking {
    /// A text, by id.
    Text(String),
    /// A hairpin, trill or other line, by id.
    Line(String),
    /// The key signature at a position.
    Key(Fraction),
    /// The time signature at a position.
    Time(Fraction),
    /// The tempo mark at a position.
    Tempo(Fraction),
    /// The clef of a staff at a position.
    Clef(String, Fraction),
    /// The Rehearsal Mark at a position.
    RehearsalMark(Fraction),
    /// The Chord Symbol at a position.
    Chord(Fraction),
    /// The change of instrument of a staff's player at a position. It has no
    /// popover: [`Gallery::InstrumentChange`] has the instruments.
    Instrument(String, Fraction),
    /// A cue of a staff, by id.
    Cue(String, String),
}

impl Popover {
    /// Every popover, in menu order.
    pub const ALL: [Popover; 19] = [
        Popover::Dynamics,
        Popover::Key,
        Popover::Time,
        Popover::Tempo,
        Popover::Clef,
        Popover::Bars,
        Popover::Ornaments,
        Popover::Fingerings,
        Popover::Tremolos,
        Popover::Techniques,
        Popover::Holds,
        Popover::StaffText,
        Popover::SystemText,
        Popover::Lyrics,
        Popover::Chords,
        Popover::RehearsalMark,
        Popover::NoteTools,
        Popover::Tuplet,
        Popover::Cue,
    ];

    /// The popover's title.
    pub fn title(self) -> &'static str {
        match self {
            Popover::Dynamics => "Dynamics",
            Popover::Key => "Key signature",
            Popover::Time => "Time signature",
            Popover::Tempo => "Tempo",
            Popover::Clef => "Clef or octave line",
            Popover::Bars => "Bars and barlines",
            Popover::Ornaments => "Ornaments",
            Popover::Fingerings => "Fingering",
            Popover::Tremolos => "Tremolo",
            Popover::Techniques => "Technique",
            Popover::Holds => "Holds and pauses",
            Popover::StaffText => "Staff text",
            Popover::SystemText => "System text",
            Popover::Lyrics => "Lyrics",
            Popover::Chords => "Chord Symbol",
            Popover::RehearsalMark => "Rehearsal Mark",
            Popover::NoteTools => "Add intervals or transpose",
            Popover::Tuplet => "Tuplet",
            Popover::Cue => "Cue",
        }
    }

    /// Examples of what to type.
    pub fn hint(self) -> &'static str {
        match self {
            Popover::Dynamics => "p, mf, sfz, mp<f, <, >, cresc, or any text",
            Popover::Key => "Eb, f# (lower case is minor), 3 sharps, open",
            Popover::Time => "3/4, 2+3/8, C, or 4/4,1 for a one-beat pick-up",
            Popover::Tempo => "Allegro, q=120, Allegro q=120, rit., a tempo",
            Popover::Clef => "treble, bass, alto, tenor, 8va, 8vb",
            Popover::Bars => "2 adds bars, -2 deletes bars, 3q adds a bar of 3 quarters, |, ||, |]",
            Popover::Ornaments => "tr, gliss, arp, arpup, arpdown, scoop, fall",
            Popover::Fingerings => "3, 1-2, or 1,3,5 from the lowest note of a chord",
            Popover::Tremolos => "/, //, ///, or ///2 with the next note, z, 0 for none",
            Popover::Techniques => "pizz., arco, con sord.",
            Popover::Holds => "fermata, breath, caesura",
            Popover::StaffText => "Text above this staff",
            Popover::SystemText => "Text above the top staff",
            Popover::Lyrics => "Space moves to the next note, a hyphen splits a word",
            Popover::Chords => "C, Am7, F/A, Bb7(b9)… Space moves on",
            Popover::RehearsalMark => "A, B, 1, Verse",
            Popover::NoteTools => "3 or -6 adds a note, t3 or t-min6 transposes",
            Popover::Tuplet => "3:2, 5:4, 3:2e for eighths",
            Popover::Cue => "The instrument to show over these rests",
        }
    }

    /// The list under the field: what each choice types, and its name. That of
    /// a cue has the score's instruments, from [`NoteInput::choices`].
    pub fn choices(self) -> Vec<(String, String)> {
        let list: &[(&str, &str)] = match self {
            Popover::Clef => &[
                ("treble", "Treble clef"),
                ("treble8vb", "Treble clef, octave down"),
                ("bass", "Bass clef"),
                ("alto", "Alto clef"),
                ("tenor", "Tenor clef"),
                ("percussion", "Percussion clef"),
                ("bass8vb", "Bass clef, octave down"),
                ("soprano", "Soprano clef"),
                ("mezzo-soprano", "Mezzo-soprano clef"),
                ("baritone", "Baritone clef"),
                ("8va", "8va"),
                ("8vb", "8vb"),
                ("15ma", "15ma"),
                ("15mb", "15mb"),
            ],
            Popover::Dynamics => &[
                ("pp", "pp"),
                ("p", "p"),
                ("mp", "mp"),
                ("mf", "mf"),
                ("f", "f"),
                ("ff", "ff"),
                ("sfz", "sfz"),
                ("<", "Crescendo hairpin"),
                (">", "Diminuendo hairpin"),
                ("cresc.", "cresc."),
                ("dim.", "dim."),
            ],
            Popover::Tempo => &[
                ("Adagio", "Adagio"),
                ("Andante", "Andante"),
                ("Moderato", "Moderato"),
                ("Allegro", "Allegro"),
                ("Presto", "Presto"),
                ("rit.", "rit."),
                ("accel.", "accel."),
                ("a tempo", "a tempo"),
            ],
            Popover::Bars => &[
                ("1", "Add a bar"),
                ("-1", "Delete the bar"),
                ("|", "Single barline"),
                ("||", "Double barline"),
                ("|]", "Final barline"),
                ("dashed", "Dashed barline"),
                ("dotted", "Dotted barline"),
                ("tick", "Tick barline"),
                ("short", "Short barline"),
                ("hidden", "Hidden barline"),
            ],
            Popover::Ornaments => &[
                ("tr", "Trill"),
                ("gliss", "Glissando"),
                ("arp", "Arpeggio"),
                ("arpup", "Arpeggio upwards"),
                ("arpdown", "Arpeggio downwards"),
                ("nonarp", "Not arpeggiated"),
                ("scoop", "Scoop"),
                ("plop", "Plop"),
                ("fall", "Fall"),
                ("doit", "Doit"),
            ],
            Popover::Tremolos => &[
                ("/", "One stroke"),
                ("//", "Two strokes"),
                ("///", "Three strokes"),
                ("///2", "Three strokes, with the next note"),
                ("z", "Buzz roll"),
                ("0", "No tremolo"),
            ],
            Popover::Holds => &[
                ("fermata", "Fermata"),
                ("breath", "Breath mark"),
                ("caesura", "Caesura"),
            ],
            Popover::Key => {
                return (0..15)
                    .map(|i| {
                        (
                            MAJOR[i].replace('♭', "b").replace('♯', "#"),
                            format!("{} major, {} minor", MAJOR[i], MINOR[i]),
                        )
                    })
                    .chain([("open".to_owned(), "Open, no key signature".to_owned())])
                    .collect();
            }
            Popover::Time => {
                return TIMES
                    .iter()
                    .map(|t| ((*t).to_owned(), (*t).to_owned()))
                    .collect();
            }
            _ => &[],
        };
        list.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    }

    /// Whether the popover belongs to notes: during Dorico input an entry
    /// waits for the note about to be typed at the caret.
    fn on_notes(self, text: &str) -> bool {
        match self {
            Popover::Dynamics
            | Popover::Techniques
            | Popover::Ornaments
            | Popover::Fingerings
            | Popover::Tremolos
            | Popover::Holds => true,
            Popover::Clef => ottava(text).is_some(),
            _ => false,
        }
    }
}

const MAJOR: [&str; 15] = [
    "C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯",
];

const MINOR: [&str; 15] = [
    "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯",
];

const TIMES: [&str; 14] = [
    "4/4", "3/4", "2/4", "2/2", "C", "C|", "6/8", "3/8", "9/8", "12/8", "5/4", "7/8", "2+3/8",
    "2+2+3/8",
];

// ---------------------------------------------------------------------------
// Parsers

/// A dynamics entry.
#[derive(Debug, Clone, PartialEq)]
enum Dynamic {
    /// A dynamic or other expression text.
    Text(String),
    /// A hairpin with the dynamics at its ends.
    Hairpin {
        kind: LineKind,
        from: Option<String>,
        to: Option<String>,
    },
    /// Ends the hairpin being drawn.
    Stop,
}

/// Whether a text is a dynamic, drawn with the music font.
fn is_dynamic(text: &str) -> bool {
    !text.trim().is_empty()
        && text
            .split_whitespace()
            .all(|w| w.chars().all(|c| "pmfrszn".contains(c)))
}

fn parse_dynamics(text: &str) -> Result<Dynamic, String> {
    if matches!(text, "?" | "!") {
        return Ok(Dynamic::Stop);
    }
    let hairpins: Vec<usize> = text
        .char_indices()
        .filter(|(_, c)| matches!(c, '<' | '>'))
        .map(|(i, _)| i)
        .collect();
    let [at] = hairpins[..] else {
        if hairpins.is_empty() {
            let text = match text {
                "cresc" | "dim" | "decresc" => format!("{text}."),
                _ => text.to_owned(),
            };
            return Ok(Dynamic::Text(text));
        }
        return Err("Type one hairpin at a time, such as p<f".into());
    };
    let end = |s: &str| -> Result<Option<String>, String> {
        let s = s.trim();
        if s.is_empty() {
            Ok(None)
        } else if is_dynamic(s) {
            Ok(Some(s.to_owned()))
        } else {
            Err(format!("“{s}” is not a dynamic (try p<f)"))
        }
    };
    Ok(Dynamic::Hairpin {
        kind: if text[at..].starts_with('<') {
            LineKind::Crescendo
        } else {
            LineKind::Diminuendo
        },
        from: end(&text[..at])?,
        to: end(&text[at + 1..])?,
    })
}

/// A key signature: `Eb` or `Eb major`, `f#` or `F# minor`, `3 sharps`, `2b`,
/// `open`. A number of sharps or flats says nothing about major or minor.
fn parse_key(text: &str) -> Result<Key, String> {
    let key = |fifths, mode| Key {
        fifths,
        mode,
        ..Default::default()
    };
    let wrong = || format!("“{text}” is not a key (try Eb, or f# for minor)");
    let plain = text.replace('♭', "b").replace('♯', "#");
    let lower = plain.to_lowercase();
    if matches!(lower.as_str(), "open" | "atonal" | "none") {
        return Ok(Key {
            open: true,
            ..Default::default()
        });
    }
    if let Some(first) = lower.chars().next().filter(char::is_ascii_digit) {
        let n = first as i8 - b'0' as i8;
        let rest = lower[1..].trim();
        let sign = match rest {
            "#" | "s" | "sharp" | "sharps" => 1,
            "b" | "f" | "flat" | "flats" => -1,
            _ if n == 0 => 0,
            _ => return Err(wrong()),
        };
        return if n <= 7 {
            Ok(key(sign * n, None))
        } else {
            Err(wrong())
        };
    }
    let mut chars = plain.chars();
    let letter = chars.next().ok_or_else(wrong)?;
    let mut rest = chars.as_str();
    let step = step_of(letter.to_ascii_lowercase()).ok_or_else(wrong)?;
    let mut alter = 0;
    if let Some(r) = rest.strip_prefix('#') {
        (alter, rest) = (1, r);
    } else if let Some(r) = rest.strip_prefix('b') {
        (alter, rest) = (-1, r);
    }
    let minor = match rest.trim() {
        "" => letter.is_lowercase(),
        "m" | "min" | "minor" => true,
        "M" | "maj" | "major" => false,
        _ => return Err(wrong()),
    };
    // Fifths of the major keys on the natural letters, C to B.
    let fifths: i32 =
        [0, 2, 4, -1, 1, 3, 5][step.index() as usize] + 7 * alter - if minor { 3 } else { 0 };
    if fifths.abs() > 7 {
        return Err("That key has more than 7 sharps or flats".into());
    }
    let mode = if minor {
        KeyMode::Minor
    } else {
        KeyMode::Major
    };
    Ok(key(fifths as i8, Some(mode)))
}

/// A key the way [`parse_key`] reads it. `fifths` is the key as shown.
fn key_text(key: &Key, fifths: i8) -> Option<String> {
    if key.open {
        return Some("open".to_owned());
    }
    let i = usize::try_from(fifths + 7).ok()?;
    let name = if key.mode == Some(KeyMode::Minor) {
        MINOR.get(i)?.to_lowercase()
    } else {
        (*MAJOR.get(i)?).to_owned()
    };
    Some(name.replace('♭', "b").replace('♯', "#"))
}

/// A key's name, such as "F♯ minor" or "Open key".
pub fn key_label(key: &Key) -> String {
    if key.open {
        return "Open key".to_owned();
    }
    let (names, mode) = match key.mode {
        Some(KeyMode::Minor) => (&MINOR, "minor"),
        _ => (&MAJOR, "major"),
    };
    let name = usize::try_from(key.fifths + 7)
        .ok()
        .and_then(|i| names.get(i));
    format!("{} {mode}", name.copied().unwrap_or("?"))
}

/// A time signature as it is typed: `3/4`, `2+3/8`, `C` or `C|`.
pub fn time_text(t: TimeSignature) -> String {
    let groups = t.groups.as_slice();
    match t.symbol {
        Some(TimeSymbol::Common) if (t.beats, t.beat_type) == (4, 4) => "C".to_owned(),
        Some(TimeSymbol::Cut) if (t.beats, t.beat_type) == (2, 2) => "C|".to_owned(),
        _ if groups.is_empty() => format!("{}/{}", t.beats, t.beat_type),
        _ => {
            let sum: Vec<String> = groups.iter().map(u8::to_string).collect();
            format!("{}/{}", sum.join("+"), t.beat_type)
        }
    }
}

/// A time signature, and the pick-up after a comma in beats.
fn parse_time(text: &str) -> Result<(TimeSignature, Option<Fraction>), String> {
    let wrong = || format!("“{text}” is not a time signature (try 3/4)");
    let (meter, pickup) = match text.split_once(',') {
        Some((m, p)) => (m.trim(), Some(p.trim())),
        None => (text, None),
    };
    if matches!(meter.to_lowercase().as_str(), "open" | "x") {
        return Err("Open meters are not supported".into());
    }
    let time = match meter {
        "C" | "c" => TimeSignature {
            symbol: Some(TimeSymbol::Common),
            ..TimeSignature::new(4, 4)
        },
        "C|" | "c|" | "¢" => TimeSignature {
            symbol: Some(TimeSymbol::Cut),
            ..TimeSignature::new(2, 2)
        },
        _ => {
            let (a, b) = meter.split_once('/').ok_or_else(wrong)?;
            let number = |t: &str| t.trim().parse::<u8>().map_err(|_| wrong());
            let groups: Vec<u8> = a.split('+').map(number).collect::<Result<_, _>>()?;
            let beats = groups.iter().map(|g| u32::from(*g)).sum();
            let time = TimeSignature::new(beats, u32::from(number(b)?));
            if groups.contains(&0) {
                return Err(wrong());
            }
            match groups.as_slice() {
                [_] => time,
                many => TimeSignature {
                    groups: BeatGroups::new(many).ok_or_else(wrong)?,
                    ..time
                },
            }
        }
    };
    if time.beats == 0
        || time.beats > 32
        || !time.beat_type.is_power_of_two()
        || time.beat_type > 64
    {
        return Err(wrong());
    }
    let pickup = match pickup {
        None => None,
        Some(p) => {
            let beats: f64 = p.parse().map_err(|_| wrong())?;
            let eighths = beats * 8.0;
            if beats <= 0.0 || eighths.fract() != 0.0 || beats >= f64::from(time.beats) {
                return Err("The pick-up is a number of beats, shorter than a bar".into());
            }
            Some(Fraction::new(eighths as i64, 8 * i64::from(time.beat_type)))
        }
    };
    Ok((time, pickup))
}

/// A note value as popovers write it: `q`, `e.`.
fn parse_unit(text: &str) -> Option<Fraction> {
    let (letter, dotted) = match text.strip_suffix('.') {
        Some(t) => (t, true),
        None => (text, false),
    };
    let den = match letter {
        "w" => 1,
        "h" => 2,
        "q" => 4,
        "e" => 8,
        "x" => 16,
        "y" => 32,
        "z" => 64,
        _ => return None,
    };
    Some(if dotted {
        Fraction::new(3, den * 2)
    } else {
        Fraction::new(1, den)
    })
}

/// A note value the way [`parse_unit`] reads it.
fn unit_text(unit: Fraction) -> Option<String> {
    ["w", "h", "q", "e", "x", "y", "z"]
        .into_iter()
        .flat_map(|l| [l.to_owned(), format!("{l}.")])
        .find(|t| parse_unit(t) == Some(unit))
}

/// A tuplet entry: the ratio and, with a letter after it, the note value.
fn parse_tuplet(text: &str) -> Result<([u32; 2], Option<Fraction>), String> {
    let at = text
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(text.len());
    let unit = match text[at..].trim() {
        "" => None,
        u => Some(parse_unit(u).ok_or_else(|| {
            format!("“{u}” is not a note value (x, e, q and h are a 16th to a half)")
        })?),
    };
    let ratio = parse_ratio(text[..at].trim())
        .ok_or_else(|| format!("“{text}” is not a tuplet (try 3:2 or 5:4)"))?;
    Ok((ratio, unit))
}

/// A tempo entry.
#[derive(Debug, Clone, PartialEq)]
enum TempoEntry {
    /// `rit.` and `accel.`: a line over the selection, or text.
    Gradual { line: LineKind, text: String },
    /// Back to the tempo in force.
    ATempo(String),
    /// Back to the section's own tempo.
    Primo(String),
    /// Words, a metronome mark or both.
    Mark {
        text: Option<String>,
        metronome: Option<(Fraction, f64)>,
    },
}

/// What common tempo words mean in quarter notes a minute, for playing at
/// when no number is given.
const SPEEDS: [(&str, f64); 14] = [
    ("grave", 40.0),
    ("largo", 50.0),
    ("lento", 52.0),
    ("larghetto", 60.0),
    ("adagio", 70.0),
    ("andantino", 92.0),
    ("andante", 88.0),
    ("moderato", 108.0),
    ("allegretto", 116.0),
    ("allegro", 132.0),
    ("vivace", 156.0),
    ("vivo", 160.0),
    ("prestissimo", 200.0),
    ("presto", 180.0),
];

fn parse_tempo(text: &str) -> Result<TempoEntry, String> {
    let lower = text.to_lowercase();
    let bare = lower.trim_end_matches('.');
    if matches!(
        bare,
        "rit" | "ritard" | "ritardando" | "rall" | "rallentando"
    ) {
        return Ok(TempoEntry::Gradual {
            line: LineKind::Rit,
            text: abbreviated(text, bare),
        });
    }
    if matches!(bare, "accel" | "accelerando" | "string" | "stringendo") {
        return Ok(TempoEntry::Gradual {
            line: LineKind::Accel,
            text: abbreviated(text, bare),
        });
    }
    if bare == "a tempo" {
        return Ok(TempoEntry::ATempo(text.to_owned()));
    }
    if matches!(bare, "tempo i" | "tempo 1" | "tempo primo") {
        return Ok(TempoEntry::Primo(text.to_owned()));
    }
    let Some((before, bpm)) = text.split_once('=') else {
        return Ok(TempoEntry::Mark {
            text: Some(text.to_owned()),
            metronome: None,
        });
    };
    let bpm = bpm.trim().trim_end_matches(')').trim();
    let bpm: f64 = bpm
        .parse()
        .ok()
        .filter(|b| (1.0..=1000.0).contains(b))
        .ok_or_else(|| format!("“{bpm}” is not a number of beats a minute"))?;
    let before = before.trim();
    let (words, unit) = match before.rsplit_once([' ', '(']) {
        Some((w, u)) => (w.trim().trim_end_matches('('), u),
        None => ("", before),
    };
    let unit = parse_unit(unit)
        .ok_or_else(|| format!("“{unit}” is not a beat (q is a quarter, e. a dotted eighth)"))?;
    let words = words.trim();
    Ok(TempoEntry::Mark {
        text: (!words.is_empty()).then(|| words.to_owned()),
        metronome: Some((unit, bpm)),
    })
}

/// `rit` is written `rit.`; whole words stay as they are.
fn abbreviated(text: &str, bare: &str) -> String {
    if matches!(bare, "rit" | "ritard" | "rall" | "accel" | "string") && !text.ends_with('.') {
        format!("{text}.")
    } else {
        text.to_owned()
    }
}

fn parse_clef(text: &str) -> Option<Clef> {
    let t = text.to_lowercase();
    Some(match t.trim_end_matches(" clef") {
        "treble" | "g" | "g2" => Clef::Treble,
        "treble8va" | "treble 8va" | "g8va" | "g 8va" => Clef::Treble8va,
        "treble8vb" | "treble 8vb" | "g8vb" | "g 8vb" | "vocal tenor" => Clef::Treble8vb,
        "bass" | "f" | "f4" => Clef::Bass,
        "bass8va" | "bass 8va" | "f8va" | "f 8va" => Clef::Bass8va,
        "bass8vb" | "bass 8vb" | "f8vb" | "f 8vb" => Clef::Bass8vb,
        "soprano" | "c1" => Clef::Soprano,
        "mezzosoprano" | "mezzo-soprano" | "mezzo soprano" | "mezzo" | "c2" => Clef::MezzoSoprano,
        "alto" | "c" | "c3" => Clef::Alto,
        "tenor" | "c4" => Clef::Tenor,
        "baritone" | "c5" => Clef::Baritone,
        "percussion" | "perc" | "neutral" | "unpitched" => Clef::Percussion,
        _ => return None,
    })
}

/// The entry that makes a clef.
fn clef_text(clef: Clef) -> &'static str {
    match clef {
        Clef::Treble | Clef::Other(_) => "treble",
        Clef::Treble8va => "treble8va",
        Clef::Treble8vb => "treble8vb",
        Clef::Bass => "bass",
        Clef::Bass8va => "bass8va",
        Clef::Bass8vb => "bass8vb",
        Clef::Soprano => "soprano",
        Clef::MezzoSoprano => "mezzo-soprano",
        Clef::Alto => "alto",
        Clef::Tenor => "tenor",
        Clef::Baritone => "baritone",
        Clef::Percussion | Clef::Tab => "percussion",
    }
}

/// The line type of an octave line.
fn ottava(text: &str) -> Option<LineKind> {
    match text.to_lowercase().as_str() {
        "8va" | "8" => Some(LineKind::Ottava8va),
        "8vb" | "8ba" | "-8" => Some(LineKind::Ottava8vb),
        "15ma" | "15" => Some(LineKind::Ottava15ma),
        "15mb" | "15ba" | "-15" => Some(LineKind::Ottava15mb),
        _ => None,
    }
}

/// A bars entry.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BarsEntry {
    Add(usize),
    Delete(usize),
    /// A bar of this length, whatever the meter.
    Irregular(Fraction),
    Barline(BarlineType),
}

/// The length of an irregular bar: `3q` is three quarters, `2/4` the same as a
/// bar of that meter.
fn parse_length(text: &str) -> Option<Fraction> {
    let length = if let Some((a, b)) = text.split_once('/') {
        let den: i64 = b.trim().parse().ok()?;
        (den > 0 && den <= 128 && den.count_ones() == 1)
            .then(|| Some(Fraction::new(a.trim().parse::<u8>().ok()?.into(), den)))??
    } else {
        let at = text.find(|c: char| !c.is_ascii_digit())?;
        let count: u8 = if at == 0 { 1 } else { text[..at].parse().ok()? };
        parse_unit(text[at..].trim())? * i64::from(count)
    };
    (length > Fraction::ZERO && length <= Fraction::new(16, 1)).then_some(length)
}

fn parse_bars(text: &str) -> Result<BarsEntry, String> {
    let line = match text.to_lowercase().as_str() {
        "|" | "single" => Some(BarlineType::Single),
        "||" | "double" => Some(BarlineType::Double),
        "|]" | "final" | "end" => Some(BarlineType::Final),
        "dashed" | "dash" => Some(BarlineType::Dashed),
        "dotted" | "dot" => Some(BarlineType::Dotted),
        "short" => Some(BarlineType::Short),
        "tick" => Some(BarlineType::Tick),
        "hidden" | "invisible" | "none" => Some(BarlineType::Hidden),
        _ => None,
    };
    if let Some(line) = line {
        return Ok(BarsEntry::Barline(line));
    }
    if text.contains(':') && text.contains('|') {
        return Err("Repeats are linked repeats: add one in the Arrangement panel".into());
    }
    let count = text.trim_end_matches("bars").trim_end_matches("bar").trim();
    if let Ok(n) = count.trim_start_matches('+').parse::<i32>() {
        return match n {
            1..=200 => Ok(BarsEntry::Add(n as usize)),
            -200..=-1 => Ok(BarsEntry::Delete(n.unsigned_abs() as usize)),
            _ => Err("Type between 1 and 200 bars".into()),
        };
    }
    if let Some(length) = parse_length(text.trim_start_matches('+')) {
        return Ok(BarsEntry::Irregular(length));
    }
    Err(format!("“{text}” is not a number of bars or a barline"))
}

/// A note tools entry.
#[derive(Debug, Clone, PartialEq)]
enum NoteTool {
    /// Letter steps to add: 3 above is `(3, true)`.
    Add(Vec<(u8, bool)>),
    /// Diatonic transposition, in the key.
    Steps(i32),
    /// Transposition by an exact interval.
    Interval(Transposition),
}

fn parse_note_tool(text: &str) -> Result<NoteTool, String> {
    let wrong = || format!("“{text}” is not an interval (try 3, -6, t3 or t-min6)");
    let lower = text.to_lowercase();
    let Some(by) = lower.strip_prefix('t') else {
        let mut add = Vec::new();
        for part in lower.split(',') {
            let part = part.trim();
            let (n, up) = match part.strip_prefix('-') {
                Some(n) => (n, false),
                None => (part.trim_start_matches('+'), true),
            };
            let n: u8 = n.parse().map_err(|_| wrong())?;
            if !(2..=15).contains(&n) {
                return Err(wrong());
            }
            add.push((n, up));
        }
        return Ok(NoteTool::Add(add));
    };
    let by = by.trim();
    let (by, sign) = match by.strip_prefix('-') {
        Some(b) => (b.trim(), -1),
        None => (by.trim_start_matches('+'), 1),
    };
    let split = by.find(|c: char| c.is_ascii_digit()).ok_or_else(wrong)?;
    let number: i32 = by[split..].parse().map_err(|_| wrong())?;
    if !(1..=15).contains(&number) {
        return Err(wrong());
    }
    let steps = number - 1;
    let quality = by[..split].trim();
    if quality.is_empty() {
        return Ok(NoteTool::Steps(sign * steps));
    }
    let perfect = matches!(steps % 7, 0 | 3 | 4);
    let base = [0, 2, 4, 5, 7, 9, 11][(steps % 7) as usize] + 12 * (steps / 7);
    let change = match (quality, perfect) {
        ("p" | "per" | "perf", true) | ("maj", false) => 0,
        ("min", false) => -1,
        ("aug", _) => 1,
        ("dim", true) => -1,
        ("dim", false) => -2,
        _ => return Err(wrong()),
    };
    Ok(NoteTool::Interval(Transposition {
        diatonic: sign * steps,
        chromatic: sign * (base + change),
    }))
}

// ---------------------------------------------------------------------------
// Writing

/// The notes a marking goes on: the first and last of a selection, on one
/// staff.
struct Span {
    from: String,
    to: String,
}

impl NoteInput {
    /// Writes a popover's entry. `local` (Alt+Return) writes to each selected
    /// staff only; otherwise the marking is for the whole instrument.
    ///
    /// An entry the popover can't read comes back as a message, and the
    /// score is unchanged.
    pub fn enter(
        &mut self,
        doc: &mut Document,
        popover: Popover,
        text: &str,
        local: bool,
    ) -> Result<Effect, String> {
        let text = text.trim();
        if text.is_empty() && popover != Popover::RehearsalMark {
            return Ok(Effect::State);
        }
        if self.waits_for_note(doc.score(), popover, text) {
            // Read it now, so a mistake shows while the field is open.
            self.check(popover, text)?;
            self.waiting_marks.push((popover, text.to_owned(), local));
            return Ok(Effect::Status(format!("“{text}” goes on the next note")));
        }
        self.on_gap_rest(doc, |input, doc| input.write(doc, popover, text, local))
    }

    /// In key maps whose markings go at the caret: true when there is no
    /// note at the caret yet.
    fn waits_for_note(&self, score: &Score, popover: Popover, text: &str) -> bool {
        self.active
            && self.prefs.profile.marks_at_caret()
            && popover.on_notes(text)
            && self.cursor.caret.is_some()
            && self.note_at_caret(score).is_none()
    }

    /// The note, not a rest, that starts at the caret.
    pub(super) fn note_at_caret(&self, score: &Score) -> Option<(String, String)> {
        let c = self.cursor.caret.as_ref()?;
        let e = score
            .sections
            .get(&c.loc.section)?
            .staves
            .get(&c.loc.staff)?
            .voices
            .get(c.loc.voice)?
            .iter()
            .find(|e| e.grace.is_none() && e.at == c.at && !e.notes.is_empty())?;
        Some((c.loc.section.clone(), e.id.clone()))
    }

    /// Reads an entry without writing it.
    fn check(&self, popover: Popover, text: &str) -> Result<(), String> {
        match popover {
            Popover::Dynamics => {
                if let Dynamic::Hairpin { to: Some(to), .. } = parse_dynamics(text)? {
                    return Err(format!(
                        "During input, start the hairpin with < or >, and type {to} where it ends"
                    ));
                }
                Ok(())
            }
            Popover::Ornaments if parse_note_ornament(&text.to_lowercase()).is_some() => Ok(()),
            Popover::Ornaments => ornament(text).map(|_| ()),
            Popover::Fingerings => parse_fingering(text).map(|_| ()),
            Popover::Tremolos => parse_tremolo(text).map(|_| ()),
            Popover::Holds => hold(text).map(|_| ()),
            _ => Ok(()),
        }
    }

    /// Writes the markings that waited for the note just typed, as part of
    /// typing it.
    pub(super) fn write_waiting(&mut self, doc: &mut Document) -> Result<(), EditError> {
        for (popover, text, local) in std::mem::take(&mut self.waiting_marks) {
            let mut commands = Commands::default();
            let written = self.marking(doc.score(), popover, &text, local, &mut commands);
            if written.is_err() {
                continue;
            }
            for c in commands.list {
                doc.apply_amend(c)?;
            }
            if commands.close {
                self.close_lines_where(doc, Line::is_hairpin)?;
            }
            if let Some(kind) = commands.open {
                self.open_line_amended(doc, kind)?;
            }
        }
        Ok(())
    }

    fn write(
        &mut self,
        doc: &mut Document,
        popover: Popover,
        text: &str,
        local: bool,
    ) -> Result<Effect, String> {
        let failed = |e: EditError| e.to_string();
        match popover {
            Popover::Tuplet => {
                let (ratio, unit) = parse_tuplet(text)?;
                return self.typed_tuplet(doc, ratio, unit).map_err(failed);
            }
            Popover::NoteTools => {
                let tool = parse_note_tool(text)?;
                return self.note_tool(doc, tool).map_err(failed);
            }
            Popover::Bars => {
                let entry = parse_bars(text)?;
                return self.bars_entry(doc, entry).map_err(failed);
            }
            _ => {}
        }
        let mut commands = Commands::default();
        self.marking(doc.score(), popover, text, local, &mut commands)?;
        let before = doc.revision();
        let out = doc
            .apply_all(popover.title(), commands.list)
            .map_err(failed)?;
        if commands.close {
            self.close_lines_where(doc, Line::is_hairpin)
                .map_err(failed)?;
        }
        if let Some(kind) = commands.open {
            if doc.revision() != before {
                self.open_line_amended(doc, kind).map_err(failed)?;
            } else {
                return self.start_line(doc, kind).map_err(failed);
            }
        }
        Ok(Effect::Edited(out.into_iter().last().unwrap_or_default()))
    }

    /// Starts a line on the note just typed, as part of the last undo step.
    fn open_line_amended(&mut self, doc: &mut Document, kind: LineKind) -> Result<(), EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(());
        };
        let out = doc.apply_amend(Command::AddLine {
            section: section.clone(),
            kind: kind.as_str().to_owned(),
            from: event.clone(),
            to: event,
        })?;
        if let Some(id) = out.id {
            self.open_lines.push((section, id));
        }
        Ok(())
    }

    /// The notes a marking goes on, one span for each staff it is written to.
    fn spans(&self, score: &Score, local: bool, whole: bool) -> Option<(String, Vec<Span>)> {
        let Some(r) = self.cursor.range.as_ref().filter(|_| !self.active) else {
            let at_caret = (self.active && self.prefs.profile.marks_at_caret())
                .then(|| self.note_at_caret(score))
                .flatten();
            let (section, event) = at_caret.or_else(|| self.cursor.selected.clone())?;
            if whole && !local {
                // Every staff of the instrument, where a note starts too.
                let (loc, at) = locate(score, &section, &event).ok()?;
                let s = score.sections.get(&section)?;
                let mut spans = vec![Span {
                    from: event.clone(),
                    to: event,
                }];
                for staff in instrument_staves(score, &loc.staff) {
                    if staff == loc.staff {
                        continue;
                    }
                    let other = s
                        .staves
                        .get(&staff)
                        .and_then(|c| c.voices.iter().flatten().find(|e| e.at == at));
                    if let Some(e) = other.filter(|e| e.grace.is_none()) {
                        spans.push(Span {
                            from: e.id.clone(),
                            to: e.id.clone(),
                        });
                    }
                }
                return Some((section, spans));
            }
            return Some((
                section,
                vec![Span {
                    from: event.clone(),
                    to: event,
                }],
            ));
        };
        let s = score.sections.get(&r.section)?;
        let mut done: Vec<String> = Vec::new();
        let mut spans = Vec::new();
        let mut staves = r.staves.clone();
        if whole && !local {
            // Every staff of the selected instruments.
            for staff in &r.staves {
                for other in instrument_staves(score, staff) {
                    if !staves.contains(&other) {
                        staves.push(other);
                    }
                }
            }
        }
        for staff in &staves {
            // One marking for a piano's two staves, unless asked for both.
            if !local && !whole && done.contains(staff) {
                continue;
            }
            let notes: Vec<&notare_model::Event> = s
                .staves
                .get(staff)
                .and_then(|c| {
                    c.voices.iter().find(|v| {
                        v.iter()
                            .any(|e| !e.notes.is_empty() && e.at >= r.from && e.at < r.to)
                    })
                })
                .into_iter()
                .flatten()
                .filter(|e| {
                    e.grace.is_none() && !e.notes.is_empty() && e.at >= r.from && e.at < r.to
                })
                .collect();
            let (Some(a), Some(b)) = (notes.first(), notes.last()) else {
                continue;
            };
            done.extend(instrument_staves(score, staff));
            spans.push(Span {
                from: a.id.clone(),
                to: b.id.clone(),
            });
        }
        Some((r.section.clone(), spans))
    }

    /// The commands that write a marking.
    fn marking(
        &self,
        score: &Score,
        popover: Popover,
        text: &str,
        local: bool,
        out: &mut Commands,
    ) -> Result<(), String> {
        const SELECT: &str = "Select a note or a bar first";
        let entry = match popover {
            Popover::Fingerings => Some(parse_fingering(text)?),
            Popover::Tremolos => Some(parse_tremolo(text)?),
            Popover::Ornaments => parse_note_ornament(&text.to_lowercase()),
            _ => None,
        };
        if let Some(entry) = entry {
            out.list.extend(self.entry_commands(score, &entry)?);
            return Ok(());
        }
        if popover == Popover::Cue {
            out.list.extend(self.cue_entry(score, text)?);
            return Ok(());
        }
        if popover.on_notes(text) {
            let (section, spans) = self
                .spans(score, local, popover == Popover::Holds)
                .ok_or(SELECT)?;
            if spans.is_empty() {
                return Err("The selection has no notes".into());
            }
            let s = score.sections.get(&section).ok_or(SELECT)?;
            for span in spans {
                self.mark_notes(s, &section, popover, text, span, out)?;
            }
            return Ok(());
        }
        let (loc, at) = self.position(score).ok_or(SELECT)?;
        let section = loc.section.clone();
        let s = score.sections.get(&section).ok_or(SELECT)?;
        let bar = edit::bar_at(s, at).0;
        match popover {
            Popover::Key => {
                // Typed as it is shown on this staff; stored at concert.
                let shown = parse_key(text)?;
                let fifths = match self.shown(score, &loc, bar).filter(|_| !shown.open) {
                    Some(t) => transpose::transposed_key(shown.fifths, t),
                    None => shown.fifths,
                };
                out.list.push(Command::SetKeyChange {
                    section,
                    at: bar,
                    key: Some(Key { fifths, ..shown }),
                });
            }
            Popover::Time => {
                let (time, pickup) = parse_time(text)?;
                if pickup.is_some() && !bar.is_zero() {
                    return Err("A pick-up goes before a section's first bar".into());
                }
                out.list.push(Command::SetTimeChange {
                    section: section.clone(),
                    at: bar,
                    time: Some(time),
                });
                if pickup.is_some() {
                    out.list.push(Command::SetPickup { section, pickup });
                }
            }
            Popover::Tempo => self.tempo_entry(score, s, &section, at, text, out)?,
            Popover::Clef => {
                let clef = parse_clef(text)
                    .ok_or_else(|| format!("“{text}” is not a clef (try treble or bass)"))?;
                let staves = match self.cursor.range.as_ref().filter(|_| !self.active) {
                    Some(r) => r.staves.clone(),
                    None => vec![loc.staff],
                };
                for staff in staves {
                    out.list.push(Command::SetClefChange {
                        section: section.clone(),
                        staff,
                        at,
                        clef: Some(clef),
                    });
                }
            }
            Popover::StaffText | Popover::SystemText => out.list.push(Command::AddTextAt {
                section,
                staff: (popover == Popover::StaffText).then_some(loc.staff),
                at,
                kind: TextType::Plain,
                text: text.to_owned(),
            }),
            Popover::RehearsalMark => {
                let text = if text.is_empty() {
                    next_mark(score)
                } else {
                    text.to_owned()
                };
                out.list.push(Command::SetRehearsalMark {
                    section,
                    at: bar,
                    text: Some(text),
                });
            }
            Popover::Chords => {
                let chord = edit::parse_chord(text)
                    .ok_or_else(|| format!("“{text}” is not a Chord Symbol (try C, Am7, F/A)"))?;
                out.list.push(Command::SetChordSymbol {
                    section,
                    at,
                    chord: Some(chord),
                });
            }
            Popover::Lyrics => return Err("Lyrics are typed note by note".into()),
            _ => unreachable!("handled above"),
        }
        Ok(())
    }

    /// Dynamics, techniques, ornaments, holds and octave lines on a span.
    fn mark_notes(
        &self,
        s: &Section,
        section: &str,
        popover: Popover,
        text: &str,
        span: Span,
        out: &mut Commands,
    ) -> Result<(), String> {
        let Span { from, to } = span;
        let section = section.to_owned();
        let add_text = |event: &str, kind: TextType, text: &str| Command::AddText {
            section: section.clone(),
            event: event.to_owned(),
            kind,
            text: text.to_owned(),
        };
        let line = |kind: LineKind, to: String| Command::AddLine {
            section: section.clone(),
            kind: kind.as_str().to_owned(),
            from: from.clone(),
            to,
        };
        // A dynamic takes the place of the one on the same note.
        let old_dynamic = |event: &str| {
            s.texts
                .iter()
                .filter(|t| {
                    t.text_type == TextType::Expression
                        && t.event.as_deref() == Some(event)
                        && is_dynamic(&t.text)
                })
                .map(|t| Command::RemoveText {
                    section: section.clone(),
                    id: t.id.clone(),
                })
                .collect::<Vec<_>>()
        };
        // Where a line over one note runs to.
        let next = || following_note(s, &to).unwrap_or_else(|| to.clone());
        let end = if from == to { next() } else { to.clone() };
        match popover {
            Popover::Dynamics => match parse_dynamics(text)? {
                Dynamic::Stop => out.close = true,
                Dynamic::Text(text) => {
                    if is_dynamic(&text) {
                        out.list.extend(old_dynamic(&from));
                        out.close = self.active;
                    }
                    out.list.push(add_text(&from, TextType::Expression, &text));
                }
                Dynamic::Hairpin {
                    kind,
                    from: a,
                    to: b,
                } => {
                    if self.active && b.is_some() {
                        return self.check(popover, text);
                    }
                    if let Some(a) = a {
                        out.list.extend(old_dynamic(&from));
                        out.list.push(add_text(&from, TextType::Expression, &a));
                    }
                    if self.active {
                        out.close = true;
                        out.open = Some(kind);
                        return Ok(());
                    }
                    if from == end {
                        return Err("Select the notes the hairpin covers".into());
                    }
                    out.list.push(line(kind, end.clone()));
                    if let Some(b) = b {
                        out.list.extend(old_dynamic(&end));
                        out.list.push(add_text(&end, TextType::Expression, &b));
                    }
                }
            },
            Popover::Techniques => out.list.push(add_text(&from, TextType::Technique, text)),
            Popover::Ornaments => match ornament(text)? {
                LineKind::Trill => out.list.push(line(LineKind::Trill, to)),
                kind => {
                    if from == end {
                        return Err("A glissando needs a note after it".into());
                    }
                    out.list.push(line(kind, end));
                }
            },
            Popover::Holds => {
                let mark = hold(text)?;
                let has = edit::find_event(s, &from).is_some_and(|(st, v, i)| {
                    s.staves[&st].voices[v][i].articulations.contains(&mark)
                });
                if !has {
                    out.list.push(Command::ToggleArticulation {
                        section: section.clone(),
                        event: from.clone(),
                        articulation: mark,
                    });
                }
            }
            Popover::Clef => {
                let kind = ottava(text).expect("checked");
                if self.active {
                    out.open = Some(kind);
                } else {
                    out.list.push(line(kind, to));
                }
            }
            _ => unreachable!("not on notes"),
        }
        Ok(())
    }

    fn tempo_entry(
        &self,
        score: &Score,
        s: &Section,
        section: &str,
        at: Fraction,
        text: &str,
        out: &mut Commands,
    ) -> Result<(), String> {
        // The tempo in force here, to keep its speed when only words change.
        let now = s
            .tempo_changes
            .iter()
            .filter(|c| c.at <= at)
            .max_by_key(|c| c.at)
            .map(|c| &c.tempo)
            .or(s.tempo.as_ref());
        let quarter = Fraction::new(1, 4);
        let (unit, bpm) = now.map_or((quarter, 120.0), |t| (t.beat_unit, t.bpm));
        let feel = if text.to_lowercase().contains("swing") {
            Some(Feel::Swing)
        } else {
            now.and_then(|t| t.feel)
        };
        let mark = |text: Option<String>, unit: Fraction, bpm: f64, shown: bool| Tempo {
            text,
            beat_unit: unit,
            bpm,
            metronome: (!shown).then_some(false),
            feel,
            swing: now
                .filter(|_| feel == Some(Feel::Swing))
                .and_then(|t| t.swing.clone()),
            offset: None,
            extra: Default::default(),
        };
        let tempo = match parse_tempo(text)? {
            TempoEntry::Gradual { line, text } => {
                let first = self
                    .spans(score, false, false)
                    .filter(|_| self.cursor.range.is_some() && !self.active)
                    .and_then(|(_, spans)| spans.into_iter().next())
                    .filter(|x| x.from != x.to);
                out.list.push(match first {
                    Some(span) => Command::AddLine {
                        section: section.to_owned(),
                        kind: line.as_str().to_owned(),
                        from: span.from,
                        to: span.to,
                    },
                    None => Command::AddTextAt {
                        section: section.to_owned(),
                        staff: None,
                        at,
                        kind: TextType::Plain,
                        text,
                    },
                });
                return Ok(());
            }
            TempoEntry::ATempo(text) => mark(Some(text), unit, bpm, false),
            TempoEntry::Primo(text) => {
                let (unit, bpm) = s
                    .tempo
                    .as_ref()
                    .map_or((unit, bpm), |t| (t.beat_unit, t.bpm));
                mark(Some(text), unit, bpm, false)
            }
            TempoEntry::Mark {
                text,
                metronome: Some((unit, bpm)),
            } => mark(text, unit, bpm, true),
            TempoEntry::Mark {
                text,
                metronome: None,
            } => {
                let words = text.clone().unwrap_or_default().to_lowercase();
                let speed = SPEEDS
                    .iter()
                    .find(|(w, _)| words.split(|c: char| !c.is_alphabetic()).any(|x| x == *w));
                match speed {
                    Some((_, bpm)) => mark(text, quarter, *bpm, false),
                    None => mark(text, unit, bpm, false),
                }
            }
        };
        out.list.push(Command::SetTempoChange {
            section: section.to_owned(),
            at,
            tempo: Some(tempo),
        });
        Ok(())
    }

    fn bars_entry(&mut self, doc: &mut Document, entry: BarsEntry) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((loc, at)) = self.position(score) else {
            return Ok(Effect::Status("Select a note or a bar first".into()));
        };
        let s = score
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let (start, end) = edit::bar_at(s, at);
        let section = loc.section;
        let commands: Vec<Command> = match entry {
            BarsEntry::Add(n) if at >= bars::section_length(s) => (0..n)
                .map(|_| Command::AddBar {
                    section: section.clone(),
                    staff: loc.staff.clone(),
                })
                .collect(),
            BarsEntry::Add(n) => (0..n)
                .map(|_| Command::InsertBar {
                    section: section.clone(),
                    at: start,
                })
                .collect(),
            BarsEntry::Delete(n) => {
                let mut to = end;
                for _ in 1..n {
                    to = edit::bar_at(s, to).1;
                }
                self.cursor.clear_selection();
                vec![Command::DeleteBars {
                    section,
                    from: start,
                    to,
                }]
            }
            BarsEntry::Irregular(length) => {
                // At the caret's bar, or after the bar selected.
                let at = match self.cursor.range.as_ref().filter(|_| !self.active) {
                    _ if self.active => start,
                    Some(r) if edit::bar_at(s, r.to).0 == r.to => r.to,
                    Some(r) => edit::bar_at(s, r.to).1,
                    None => end,
                };
                vec![Command::InsertIrregularBar {
                    section,
                    staff: loc.staff.clone(),
                    at,
                    length,
                }]
            }
            BarsEntry::Barline(style) => {
                // The barline at the caret, or the one that ends the
                // selection's bar.
                let selected = self.cursor.range.as_ref().filter(|_| !self.active);
                let at = match selected {
                    Some(r) if edit::bar_at(s, r.to).0 == r.to => r.to,
                    Some(r) => edit::bar_at(s, r.to).1,
                    None if self.active && at == start && !at.is_zero() => at,
                    None => end,
                };
                vec![Command::SetBarline {
                    section,
                    at,
                    style: (style != BarlineType::Single).then_some(style),
                }]
            }
        };
        let out = doc.apply_all(Popover::Bars.title(), commands)?;
        if let BarsEntry::Delete(_) = entry
            && let Some(c) = &mut self.cursor.caret
        {
            c.at = start;
        }
        Ok(Effect::Edited(Outcome {
            event: None,
            ..out.into_iter().last().unwrap_or_default()
        }))
    }

    fn note_tool(&mut self, doc: &mut Document, tool: NoteTool) -> Result<Effect, EditError> {
        match tool {
            NoteTool::Add(intervals) => {
                let Some((section, events)) = self.chosen(doc.score()) else {
                    return Ok(Effect::Status("Select a note first".into()));
                };
                let score = doc.score();
                let mut commands = Vec::new();
                for event in events {
                    let e = event_ref(score, &section, &event)?;
                    let (Some(low), Some(high)) = (e.pitches().next(), e.pitches().next_back())
                    else {
                        continue;
                    };
                    let (loc, at) = locate(score, &section, &event)?;
                    let fifths = self.shown_key(score, &loc, at);
                    let pitches = intervals.iter().map(|(n, up)| {
                        let from = if *up { high } else { low };
                        let from = self.to_shown(score, &loc, at, from);
                        let steps = i32::from(*n) - 1;
                        let to = diatonic_shift(from, if *up { steps } else { -steps }, fifths);
                        self.to_stored(score, &loc, at, to)
                    });
                    commands.push(Command::AddPitches {
                        section: section.clone(),
                        events: self.pieces_of(score, &section, &event),
                        pitches: pitches.collect(),
                    });
                }
                if commands.is_empty() {
                    return Ok(Effect::Status("Intervals are added to a note".into()));
                }
                let out = doc.apply_all("Add note to chord", commands)?;
                Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
            }
            NoteTool::Steps(steps) => {
                self.edit_selected_pitches(doc, |p, fifths| diatonic_shift(p, steps, fifths))
            }
            NoteTool::Interval(by) => self.edit_selected_pitches(doc, |p, _| {
                let to = transpose::transpose_pitch(p, by);
                if to.alter.abs() > 2 { p } else { to }
            }),
        }
    }

    // ---- Opening a marking again ----

    /// The popover a marking opens in, and the text that made it.
    pub fn reopen(
        &self,
        score: &Score,
        section: &str,
        marking: &Marking,
    ) -> Option<(Popover, String)> {
        let s = score.sections.get(section)?;
        Some(match marking {
            Marking::Text(id) => {
                let t = s.texts.iter().find(|t| t.id == *id)?;
                (text_popover(t), t.text.clone())
            }
            Marking::Line(id) => {
                let l = s.lines.iter().find(|l| l.id == *id)?;
                line_text(l)?
            }
            Marking::Key(at) => {
                let staff = music_staves(score).into_iter().next()?;
                let loc = Loc {
                    section: section.to_owned(),
                    staff,
                    voice: 0,
                };
                let fifths = self.shown_key(score, &loc, *at);
                (Popover::Key, key_text(s.whole_key_at(*at), fifths)?)
            }
            Marking::Time(at) => {
                let pickup = s
                    .pickup
                    .filter(|_| at.is_zero())
                    .map_or(String::new(), |p| {
                        let beats = p.to_f64() * f64::from(s.time.beat_type);
                        format!(",{beats}")
                    });
                (Popover::Time, time_text(bars::time_at(s, *at)) + &pickup)
            }
            Marking::Tempo(at) => {
                let t = if at.is_zero() {
                    s.tempo.as_ref()?
                } else {
                    &s.tempo_changes.iter().find(|c| c.at == *at)?.tempo
                };
                let mut text = t.text.clone().unwrap_or_default();
                if t.metronome != Some(false)
                    && let Some(unit) = unit_text(t.beat_unit)
                {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text += &format!("{unit}={}", t.bpm);
                }
                (Popover::Tempo, text)
            }
            Marking::Clef(staff, at) => {
                let change = s
                    .staves
                    .get(staff)
                    .and_then(|c| c.clef_changes.iter().find(|c| c.at == *at))
                    .map(|c| c.clef);
                let clef = change.or_else(|| score.staff(staff).map(|(_, s)| s.clef))?;
                (Popover::Clef, clef_text(clef).to_owned())
            }
            Marking::RehearsalMark(at) => {
                let m = s.rehearsal_marks.iter().find(|m| m.at == *at)?;
                (Popover::RehearsalMark, m.text.clone())
            }
            Marking::Chord(at) => {
                let c = s.chord_symbols.iter().find(|c| c.at == *at)?;
                (Popover::Chords, edit::chord_text(c))
            }
            Marking::Instrument(..) => return None,
            Marking::Cue(..) => {
                let cue = super::cue_of(score, section, marking)?;
                (
                    Popover::Cue,
                    super::cues::cue_source_name(score, &cue.from)?,
                )
            }
        })
    }

    /// Writes a marking again after it was changed in its popover. No text
    /// removes it.
    pub fn rewrite(
        &mut self,
        doc: &mut Document,
        section: &str,
        marking: &Marking,
        text: &str,
    ) -> Result<Effect, String> {
        let text = text.trim();
        let section = section.to_owned();
        let score = doc.score();
        let s = score.sections.get(&section).ok_or("The section is gone")?;
        let mut commands = Commands::default();
        let remove = text.is_empty();
        // Where the marking is, as a place to write it again.
        let mut there = self.clone();
        there.active = false;
        there.cursor.deselect();
        let place = |there: &mut NoteInput, staff: Option<String>, at: Fraction| {
            if let Some(staff) = staff.or_else(|| music_staves(score).into_iter().next()) {
                there.cursor.caret = Some(Caret {
                    loc: Loc {
                        section: section.clone(),
                        staff,
                        voice: 0,
                    },
                    at,
                    pitch: None,
                });
            }
        };
        let popover = match marking {
            Marking::Text(id) => {
                let t = s.texts.iter().find(|t| t.id == *id).ok_or("It is gone")?;
                let kind = text_popover(t);
                // Words stay where they are; a dynamic may become a hairpin.
                let words = kind != Popover::Dynamics
                    || matches!(parse_dynamics(text), Ok(Dynamic::Text(_)));
                if !remove && words {
                    commands.list.push(Command::SetText {
                        section: section.clone(),
                        id: id.clone(),
                        text: text.to_owned(),
                    });
                } else {
                    commands.list.push(Command::RemoveText {
                        section: section.clone(),
                        id: id.clone(),
                    });
                    there.cursor.selected = t.event.clone().map(|e| (section.clone(), e));
                }
                (!remove && !words).then_some(kind)
            }
            Marking::Line(id) => {
                let l = s.lines.iter().find(|l| l.id == *id).ok_or("It is gone")?;
                let (kind, _) = line_text(l).ok_or("This line has no popover")?;
                commands.list.push(Command::RemoveLine {
                    section: section.clone(),
                    id: id.clone(),
                });
                // The notes it covered.
                if let (Ok((a, from)), Ok(e), Ok((_, to))) = (
                    locate(score, &section, &l.from),
                    event_ref(score, &section, &l.to),
                    locate(score, &section, &l.to),
                ) {
                    there.cursor.range = Some(Range {
                        section: section.clone(),
                        staves: vec![a.staff],
                        from,
                        to: to + e.dur,
                    });
                }
                (!remove).then_some(kind)
            }
            Marking::Key(at) => {
                place(&mut there, None, *at);
                if remove {
                    commands.list.push(Command::SetKeyChange {
                        section: section.clone(),
                        at: *at,
                        key: None,
                    });
                }
                (!remove).then_some(Popover::Key)
            }
            Marking::Time(at) => {
                place(&mut there, None, *at);
                if remove {
                    commands.list.push(Command::SetTimeChange {
                        section: section.clone(),
                        at: *at,
                        time: None,
                    });
                }
                (!remove).then_some(Popover::Time)
            }
            Marking::Tempo(at) => {
                place(&mut there, None, *at);
                if remove {
                    commands.list.push(Command::SetTempoChange {
                        section: section.clone(),
                        at: *at,
                        tempo: None,
                    });
                }
                (!remove).then_some(Popover::Tempo)
            }
            Marking::Clef(staff, at) => {
                place(&mut there, Some(staff.clone()), *at);
                if remove {
                    commands.list.push(Command::SetClefChange {
                        section: section.clone(),
                        staff: staff.clone(),
                        at: *at,
                        clef: None,
                    });
                }
                (!remove).then_some(Popover::Clef)
            }
            Marking::RehearsalMark(at) => {
                commands.list.push(Command::SetRehearsalMark {
                    section: section.clone(),
                    at: *at,
                    text: Some(text.to_owned()),
                });
                None
            }
            Marking::Chord(at) => {
                place(&mut there, None, *at);
                if remove {
                    commands.list.push(Command::SetChordSymbol {
                        section: section.clone(),
                        at: *at,
                        chord: None,
                    });
                }
                (!remove).then_some(Popover::Chords)
            }
            Marking::Instrument(..) | Marking::Cue(..) => {
                there.rewrite_for_player(score, &section, marking, remove, &mut commands.list)?
            }
        };
        if let Some(popover) = popover {
            there.marking(score, popover, text, true, &mut commands)?;
        }
        let out = doc
            .apply_all("Change marking", commands.list)
            .map_err(|e| e.to_string())?;
        Ok(Effect::Edited(out.into_iter().last().unwrap_or_default()))
    }

    /// Takes away a marking for one player: a change of instrument or a cue.
    /// Selects where a cue is written again.
    fn rewrite_for_player(
        &mut self,
        score: &Score,
        section: &str,
        marking: &Marking,
        remove: bool,
        commands: &mut Vec<Command>,
    ) -> Result<Option<Popover>, String> {
        let section = section.to_owned();
        match marking {
            Marking::Instrument(staff, at) => {
                let Some((player, _)) = score.staff(staff).filter(|_| remove) else {
                    return Err("Choose the instrument from the list".into());
                };
                commands.push(Command::ChangeInstrument {
                    section,
                    player: player.id.clone(),
                    at: *at,
                    until: None,
                    to: None,
                });
                Ok(None)
            }
            Marking::Cue(staff, id) => {
                let cue = super::cue_of(score, &section, marking).ok_or("It is gone")?;
                commands.push(Command::RemoveCue {
                    section: section.clone(),
                    staff: staff.clone(),
                    id: id.clone(),
                });
                self.cursor.range = Some(Range {
                    section,
                    staves: vec![staff.clone()],
                    from: cue.at,
                    to: cue.at + cue.dur,
                });
                Ok((!remove).then_some(Popover::Cue))
            }
            _ => Ok(None),
        }
    }
}

/// What writing a marking takes.
#[derive(Default)]
struct Commands {
    list: Vec<Command>,
    /// End the hairpins being drawn.
    close: bool,
    /// Then start a line that grows with each note typed.
    open: Option<LineKind>,
}

/// The line type of an ornament entry.
fn ornament(text: &str) -> Result<LineKind, String> {
    let lower = text.to_lowercase();
    match lower.trim_end_matches('.') {
        "tr" | "trill" => return Ok(LineKind::Trill),
        "gliss" | "glissando" => return Ok(LineKind::Glissando),
        _ => {}
    }
    let word = lower.split_whitespace().next().unwrap_or_default();
    let known = [
        ("tr", "Trill intervals are"),
        ("mor", "Mordents are"),
        ("mordent", "Mordents are"),
        ("turn", "Turns are"),
    ];
    Err(known.iter().find(|(w, _)| *w == word).map_or_else(
        || format!("“{text}” is not an ornament (try tr, gliss or arp)"),
        |(_, what)| format!("{what} not supported"),
    ))
}

fn hold(text: &str) -> Result<Articulation, String> {
    Ok(match text.to_lowercase().as_str() {
        "fermata" | "ferm" | "fer" => Articulation::Fermata,
        "breath" | "breath mark" | "comma" | "," => Articulation::BreathMark,
        "caesura" | "caes" | "cae" | "//" => Articulation::Caesura,
        _ => {
            return Err(format!(
                "“{text}” is not a hold (try fermata, breath or caesura)"
            ));
        }
    })
}

/// The staves of the instrument a staff belongs to.
fn instrument_staves(score: &Score, staff: &str) -> Vec<String> {
    score
        .instruments
        .iter()
        .find(|i| i.staves.iter().any(|s| s.id == staff))
        .map(|i| i.staves.iter().map(|s| s.id.clone()).collect())
        .unwrap_or_default()
}

fn following_note(s: &Section, event: &str) -> Option<String> {
    let (staff, v, i) = edit::find_event(s, event)?;
    s.staves[&staff].voices[v][i + 1..]
        .iter()
        .find(|e| e.grace.is_none() && !e.notes.is_empty())
        .map(|e| e.id.clone())
}

/// The letter after the marks the score has.
pub fn next_mark(score: &Score) -> String {
    let n = score
        .sections
        .values()
        .map(|s| s.rehearsal_marks.len())
        .sum::<usize>();
    char::from(b'A' + (n % 26) as u8).to_string()
}

fn text_popover(t: &Text) -> Popover {
    match t.text_type {
        _ if t.system => Popover::SystemText,
        TextType::Expression => Popover::Dynamics,
        TextType::Technique => Popover::Techniques,
        TextType::Plain | TextType::Other(_) => Popover::StaffText,
    }
}

/// The popover a line opens in and the entry that makes it.
fn line_text(l: &Line) -> Option<(Popover, String)> {
    let (popover, text) = match l.kind() {
        Some(LineKind::Crescendo) => (Popover::Dynamics, "<"),
        Some(LineKind::Diminuendo) => (Popover::Dynamics, ">"),
        Some(LineKind::Trill) => (Popover::Ornaments, "tr"),
        Some(LineKind::Glissando) => (Popover::Ornaments, "gliss"),
        Some(LineKind::Rit) => (Popover::Tempo, "rit."),
        Some(LineKind::Accel) => (Popover::Tempo, "accel."),
        _ => (Popover::Clef, l.line_type.strip_prefix("ottava.")?),
    };
    Some((popover, text.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    #[test]
    fn keys_are_read() {
        let keys = [
            ("C", 0),
            ("Eb", -3),
            ("E♭", -3),
            ("f#", 3),
            ("c", -3),
            ("F# minor", 3),
            ("Bbm", -5),
            ("Db major", -5),
            ("3#", 3),
            ("2 flats", -2),
            ("0", 0),
            ("b", 2),
            ("bb", -5),
        ];
        for (text, fifths) in keys {
            assert_eq!(parse_key(text).map(|k| k.fifths), Ok(fifths), "{text}");
        }
        assert_eq!(parse_key("f#").unwrap().mode, Some(KeyMode::Minor));
        assert_eq!(parse_key("Eb").unwrap().mode, Some(KeyMode::Major));
        assert_eq!(parse_key("3#").unwrap().mode, None);
        assert!(parse_key("open").unwrap().open);
        for text in ["C", "Eb", "f#", "bb", "open"] {
            let key = parse_key(text).unwrap();
            assert_eq!(key_text(&key, key.fifths).as_deref(), Some(text));
        }
        for text in ["H", "8#", "g#maj", "Ebb"] {
            assert!(parse_key(text).is_err(), "{text}");
        }
    }

    #[test]
    fn meters_are_read() {
        let time = |beats, beat_type| TimeSignature::new(beats, beat_type);
        assert_eq!(parse_time("3/4"), Ok((time(3, 4), None)));
        for text in ["3/4", "C", "C|", "2+3/8", "2+2+3/8", "12/8"] {
            assert_eq!(time_text(parse_time(text).unwrap().0), text);
        }
        let grouped = parse_time("2+3/8").unwrap().0;
        assert_eq!((grouped.beats, grouped.beat_type), (5, 8));
        assert_eq!(grouped.groups.as_slice(), [2, 3]);
        assert_eq!(parse_time("4/4,1"), Ok((time(4, 4), Some(f(1, 4)))));
        assert_eq!(parse_time("4/4, 1.5"), Ok((time(4, 4), Some(f(3, 8)))));
        assert_eq!(parse_time("6/8,1"), Ok((time(6, 8), Some(f(1, 8)))));
        for text in ["3", "3/5", "0/4", "2+/8", "2+0/8", "4/4,4", "x"] {
            assert!(parse_time(text).is_err(), "{text}");
        }
    }

    #[test]
    fn tempos_are_read() {
        let mark = |text: Option<&str>, metronome| TempoEntry::Mark {
            text: text.map(str::to_owned),
            metronome,
        };
        assert_eq!(parse_tempo("q=120"), Ok(mark(None, Some((f(1, 4), 120.0)))));
        assert_eq!(
            parse_tempo("Allegro molto (q. = 88)"),
            Ok(mark(Some("Allegro molto"), Some((f(3, 8), 88.0))))
        );
        assert_eq!(parse_tempo("Allegro"), Ok(mark(Some("Allegro"), None)));
        assert_eq!(
            parse_tempo("rit"),
            Ok(TempoEntry::Gradual {
                line: LineKind::Rit,
                text: "rit.".into()
            })
        );
        assert!(parse_tempo("q=fast").is_err());
        assert!(parse_tempo("k=100").is_err());
    }

    #[test]
    fn dynamics_are_read() {
        assert_eq!(parse_dynamics("mf"), Ok(Dynamic::Text("mf".into())));
        assert_eq!(parse_dynamics("dolce"), Ok(Dynamic::Text("dolce".into())));
        assert_eq!(parse_dynamics("cresc"), Ok(Dynamic::Text("cresc.".into())));
        assert_eq!(
            parse_dynamics("mp<f"),
            Ok(Dynamic::Hairpin {
                kind: LineKind::Crescendo,
                from: Some("mp".into()),
                to: Some("f".into())
            })
        );
        assert!(parse_dynamics("p<f>p").is_err());
        assert!(parse_dynamics("dolce<f").is_err());
    }

    #[test]
    fn bars_tuplets_and_intervals_are_read() {
        assert_eq!(parse_bars("2"), Ok(BarsEntry::Add(2)));
        assert_eq!(parse_bars("+2"), Ok(BarsEntry::Add(2)));
        assert_eq!(parse_bars("-3"), Ok(BarsEntry::Delete(3)));
        assert_eq!(
            parse_bars("||"),
            Ok(BarsEntry::Barline(BarlineType::Double))
        );
        assert_eq!(parse_bars("2q"), Ok(BarsEntry::Irregular(f(1, 2))));
        assert_eq!(parse_bars("+3e"), Ok(BarsEntry::Irregular(f(3, 8))));
        assert_eq!(parse_bars("q."), Ok(BarsEntry::Irregular(f(3, 8))));
        assert_eq!(parse_bars("5/8"), Ok(BarsEntry::Irregular(f(5, 8))));
        for text in ["0q", "3/5", "0", "|:", "many"] {
            assert!(parse_bars(text).is_err(), "{text}");
        }
        assert_eq!(parse_tuplet("3:2"), Ok(([3, 2], None)));
        assert_eq!(parse_tuplet("5:4x"), Ok(([5, 4], Some(f(1, 16)))));
        assert_eq!(parse_tuplet("3:2 q."), Ok(([3, 2], Some(f(3, 8)))));
        assert!(parse_tuplet("3:2k").is_err());
        assert_eq!(parse_note_tool("3"), Ok(NoteTool::Add(vec![(3, true)])));
        assert_eq!(
            parse_note_tool("3,-6"),
            Ok(NoteTool::Add(vec![(3, true), (6, false)]))
        );
        assert_eq!(parse_note_tool("t-3"), Ok(NoteTool::Steps(-2)));
        assert_eq!(
            parse_note_tool("t-min6"),
            Ok(NoteTool::Interval(Transposition {
                diatonic: -5,
                chromatic: -8
            }))
        );
        assert!(parse_note_tool("tmaj5").is_err());
    }

    #[test]
    fn every_choice_is_an_entry_its_popover_reads() {
        for popover in Popover::ALL {
            for (text, name) in popover.choices() {
                let read = match popover {
                    Popover::Clef => parse_clef(&text).is_some() || ottava(&text).is_some(),
                    Popover::Key => parse_key(&text).is_ok(),
                    Popover::Time => parse_time(&text).is_ok(),
                    Popover::Tempo => parse_tempo(&text).is_ok(),
                    Popover::Bars => parse_bars(&text).is_ok(),
                    Popover::Ornaments => {
                        ornament(&text).is_ok() || parse_note_ornament(&text).is_some()
                    }
                    Popover::Tremolos => parse_tremolo(&text).is_ok(),
                    Popover::Holds => hold(&text).is_ok(),
                    Popover::Dynamics => parse_dynamics(&text).is_ok(),
                    _ => false,
                };
                assert!(read, "{popover:?}: {name}");
            }
        }
    }
}
