//! Score types, matching `schema/v1/score.schema.json`.
//!
//! Every struct keeps fields it does not know in `extra`, so a file written by a
//! newer Notare keeps its data when an older one saves it.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    AccidentalDisplay, ArpeggioKind, Articulation, BarlineType, BeamMode, BracketType, Clef, Feel,
    Fraction, Grace, Kept, KeyMode, Notehead, StaffType, TextType, TimeSymbol, TremoloKind,
    TupletBracket, TupletNumber,
};

/// Unknown fields kept on load and written back on save.
pub type Extra = Map<String, Value>;

fn whole_as_integer<S: serde::Serializer>(value: &f64, s: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        s.serialize_i64(*value as i64)
    } else {
        s.serialize_f64(*value)
    }
}

fn is_empty_map(m: &Extra) -> bool {
    m.is_empty()
}

/// The whole document: metadata, instruments, sections, arrangement and views.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    /// Always `"notare"`.
    pub format: String,
    /// Version of the file format this score was written in.
    pub schema_version: u32,
    /// Oldest reader version that can still display this file read-only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_reader_version: Option<u32>,
    /// The app that wrote the file, for example `"Notare Editor 0.3.0"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    /// Score Info: title, composer and so on.
    #[serde(default)]
    pub info: ScoreInfo,
    /// Instruments in score order, top to bottom.
    #[serde(default)]
    pub instruments: Vec<Instrument>,
    /// Sections by id. Sections not referenced by the arrangement sit on the Shelf.
    #[serde(default)]
    pub sections: IndexMap<String, Section>,
    /// The ordered list of section entries that makes the full song.
    #[serde(default)]
    pub arrangement: Vec<ArrangementEntry>,
    /// Saved sets of instruments to show together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<View>,
    /// Brackets and braces joining instruments. Instruments with several staves
    /// always get a brace, so only groups of instruments are listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brackets: Vec<Bracket>,
    /// Fret positions for the chords of the song. A Chord Symbol uses the
    /// first one of its name, unless it names another.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord_diagrams: Vec<ChordDiagram>,
    /// Third-party data, keyed by reverse domain name (`com.example.tool`).
    #[serde(default, skip_serializing_if = "is_empty_map")]
    pub extensions: Extra,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Score Info. Stored as data and shown by the viewer in its info panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct ScoreInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arranger: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyricist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copyright: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedication: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opus: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organ_registration: Option<String>,
    /// CCLI song number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ccli: Option<String>,
    /// Custom fields such as `ccli`.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub custom: IndexMap<String, String>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A player's part definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instrument {
    /// Stable id.
    pub id: String,
    /// Instrument type, for example `"trumpet.bflat"`.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    /// Display name.
    pub name: String,
    /// Abbreviated name, for example `"Tpt."`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    /// Written pitch relative to sounding pitch; absent for concert-pitch instruments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transposition: Option<Kept<Transposition>>,
    /// Staves top to bottom.
    pub staves: Vec<Staff>,
    /// Whether this instrument shows the section's chord track.
    #[serde(default)]
    pub show_chord_symbols: bool,
    /// Playback settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback: Option<Playback>,
    /// Whether the Chord Symbols this instrument shows come with their Chord
    /// Diagrams.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_chord_diagrams: bool,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// An interval used for transposing instruments. A B-flat trumpet sounds a
/// major second lower than written: `{ diatonic: -1, chromatic: -2 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transposition {
    /// Steps between letter names.
    pub diatonic: i32,
    /// Half steps.
    pub chromatic: i32,
}

/// Playback settings for an instrument.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    /// General MIDI program number, 0 to 127.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<u8>,
    /// Loudness in percent, 0 to 100; absent for the usual loudness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<u8>,
    /// Place between left (-100) and right (100); absent for the middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan: Option<i8>,
    /// True when the instrument is silent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A five-line, tab or percussion line set belonging to an instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Staff {
    /// Stable id.
    pub id: String,
    /// Standard, tab or percussion.
    #[serde(default)]
    pub staff_type: StaffType,
    /// Starting clef.
    pub clef: Clef,
    /// Number of staff lines, when it is not the usual one: five, or a line
    /// for each string of a tab staff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u8>,
    /// The strings of a fretted instrument.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    /// The drums of a percussion staff, by the id its notes use.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub drums: IndexMap<String, Drum>,
    /// The staff of the same instrument whose music this one shows, such as
    /// the notation staff above a tab staff. This staff then holds no music of
    /// its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A named excerpt of the song with its own key, time signature and tempo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Display name, for example `"Verse"`. Empty for a section without a name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Length of the pick-up bar, if the section does not start on beat 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pickup: Option<Fraction>,
    /// Key signature at the start of the section.
    pub key: Key,
    /// Time signature at the start of the section.
    pub time: Kept<TimeSignature>,
    /// Tempo at the start of the section. Without one, the tempo carries on
    /// from the section before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tempo: Option<Tempo>,
    /// Key changes inside the section, for every staff.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_changes: Vec<KeyChange>,
    /// Time signature changes inside the section. Each starts a new bar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub time_changes: Vec<TimeChange>,
    /// Tempo text and metronome marks inside the section.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempo_changes: Vec<TempoChange>,
    /// Bars shorter or longer than the time signature says, which shows no
    /// change of time signature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub irregular_bars: Vec<IrregularBar>,
    /// Barline styles at bar ends. Bars themselves are computed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub barlines: Vec<Barline>,
    /// Rehearsal Marks: boxed letters or numbers above the top staff.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rehearsal_marks: Vec<RehearsalMark>,
    /// Expression, Technique and plain text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<Text>,
    /// Instrument ids shrunk to a slim line because they are unused here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_instruments: Vec<String>,
    /// Changes of instrument (a flute player picking up a piccolo).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instrument_changes: Vec<InstrumentChange>,
    /// Music per staff id.
    #[serde(default)]
    pub staves: IndexMap<String, StaffContent>,
    /// The chord track: Chord Symbols belong to the section, not a staff.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chord_symbols: Vec<ChordSymbol>,
    /// Spanners: slurs, hairpins, ottavas and so on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    /// Lyrics anchored to event ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lyrics: Vec<Lyric>,
    /// For an alternate ending: the shared section it ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending_of: Option<String>,
    /// For an alternate ending: 1 for the 1st ending, and so on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending_number: Option<u32>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A key signature, as a count of sharps (positive) or flats (negative).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// -7 to 7.
    pub fifths: i8,
    /// Major or minor, when it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<KeyMode>,
    /// An open key: no key signature, whatever the instrument or the
    /// transposition. `fifths` is then 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A time signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSignature {
    /// Top number. With `groups`, their sum.
    pub beats: u32,
    /// Bottom number.
    pub beat_type: u32,
    /// How the beats are grouped, as in 2+3/8. Empty for the usual grouping.
    #[serde(default, skip_serializing_if = "BeatGroups::is_empty")]
    pub groups: BeatGroups,
    /// Written as a sign instead of numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<TimeSymbol>,
}

impl TimeSignature {
    /// A time signature written with its two numbers.
    pub const fn new(beats: u32, beat_type: u32) -> TimeSignature {
        TimeSignature {
            beats,
            beat_type,
            groups: BeatGroups::NONE,
            symbol: None,
        }
    }

    /// True when the groups, if there are any, add up to the beats.
    pub fn has_whole_groups(&self) -> bool {
        let groups = self.groups.as_slice();
        groups.is_empty()
            || !groups.contains(&0)
                && groups.iter().map(|g| u32::from(*g)).sum::<u32>() == self.beats
    }

    /// Length of one full bar in whole notes.
    pub fn bar_length(self) -> Fraction {
        Fraction::new(i64::from(self.beats), i64::from(self.beat_type))
    }
}

/// The groups of a time signature such as 2+3/8: how many beats are in each.
/// Held in place, so a [`TimeSignature`] stays easy to copy.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<u8>", into = "Vec<u8>")]
pub struct BeatGroups {
    len: u8,
    beats: [u8; BeatGroups::MAX],
}

impl BeatGroups {
    /// The most groups a time signature may have.
    pub const MAX: usize = 16;
    /// The usual grouping.
    pub const NONE: BeatGroups = BeatGroups {
        len: 0,
        beats: [0; BeatGroups::MAX],
    };

    /// The groups, or `None` when there are more than [`BeatGroups::MAX`].
    pub fn new(groups: &[u8]) -> Option<BeatGroups> {
        let mut beats = [0; BeatGroups::MAX];
        beats.get_mut(..groups.len())?.copy_from_slice(groups);
        Some(BeatGroups {
            len: groups.len() as u8,
            beats,
        })
    }

    /// The number of beats in each group, in order.
    pub fn as_slice(&self) -> &[u8] {
        &self.beats[..usize::from(self.len)]
    }

    /// True for the usual grouping.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl std::fmt::Debug for BeatGroups {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl TryFrom<Vec<u8>> for BeatGroups {
    type Error = String;
    fn try_from(groups: Vec<u8>) -> Result<Self, String> {
        BeatGroups::new(&groups)
            .ok_or_else(|| format!("a time signature has at most {} groups", BeatGroups::MAX))
    }
}

impl From<BeatGroups> for Vec<u8> {
    fn from(groups: BeatGroups) -> Self {
        groups.as_slice().to_vec()
    }
}

/// A bar that is shorter or longer than its time signature says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrregularBar {
    /// Where the bar starts.
    pub at: Fraction,
    /// How long it is.
    pub length: Fraction,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A player taking up another instrument, until the section ends or the next
/// change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentChange {
    /// Position in the section.
    pub at: Fraction,
    /// The instrument, by id, whose player changes.
    pub instrument: String,
    /// Type of the new instrument, for example `"piccolo"`.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    /// Name of the new instrument.
    pub name: String,
    /// Its abbreviated name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    /// Its transposition; absent for concert pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transposition: Option<Kept<Transposition>>,
    /// Its sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback: Option<Playback>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Tempo text with an optional metronome mark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tempo {
    /// Tempo text, for example `"Moderato"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The beat the metronome mark counts, for example `[1, 4]` for a quarter.
    pub beat_unit: Fraction,
    /// Beats per minute. Whole numbers are written without a decimal point.
    #[serde(serialize_with = "whole_as_integer")]
    pub bpm: f64,
    /// Whether to show the metronome mark after the text (default true). The
    /// bpm drives auto-scroll either way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metronome: Option<bool>,
    /// Straight or swing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feel: Option<Feel>,
    /// How the swing goes; absent for triplet eighths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swing: Option<Swing>,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Kept<Offset>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Which notes swing, and by how much.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Swing {
    /// The notes that swing: `[1, 8]` for eighths, `[1, 16]` for sixteenths.
    pub unit: Fraction,
    /// `[long, short]`: `[2, 1]` is a triplet feel.
    pub ratio: [u32; 2],
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The music on one staff of one section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffContent {
    /// Up to 4 voices, each a list of events in time order.
    pub voices: Vec<Vec<Event>>,
    /// Clef changes on this staff, anywhere in a bar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clef_changes: Vec<ClefChange>,
    /// Tuplets over events of one voice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tuplets: Vec<Tuplet>,
    /// Cue notes: music of another staff, shown small to this player.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<Cue>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Music of another staff shown small where this one rests, so its player
/// knows when to come in. It is only shown when this instrument is read on its
/// own, and it is not played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// Stable id.
    pub id: String,
    /// Position in the section.
    pub at: Fraction,
    /// How much of the music is shown.
    pub dur: Fraction,
    /// The staff the music is on.
    pub from: String,
    /// One voice of it, from 0; absent for every voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<u8>,
    /// What to write over it; absent for the short name of its instrument.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A note, chord or rest. An event with no notes is a rest.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Stable id.
    pub id: String,
    /// Start, from the beginning of the section. A pick-up starts at 0, so bar 1
    /// starts at the pick-up length.
    pub at: Fraction,
    /// Duration.
    pub dur: Fraction,
    /// Notes sounding together; empty for a rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// Stem direction override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stem: Option<StemDirection>,
    /// Beam override; `None` beams automatically by beat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beam: Option<BeamMode>,
    /// Articulations, fermatas, breath marks and caesuras.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub articulations: Vec<Articulation>,
    /// Drawn as a rhythm slash on the middle line; notes are ignored.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slash: bool,
    /// A grace note before the event at the same position. `dur` is then its
    /// written value, and it takes no time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grace: Option<Grace>,
    /// Tremolo strokes or a buzz roll.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tremolo: Option<Tremolo>,
    /// A sign to spread the notes of the chord.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arpeggio: Option<Arpeggio>,
    /// A small note that is not played: a cue whose music is on no staff of
    /// this score, as an import may bring.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cue: bool,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Event {
    /// True if this event is a rest.
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }

    /// The pitches of its notes, from low to high. Drums have none.
    pub fn pitches(&self) -> impl DoubleEndedIterator<Item = Pitch> + '_ {
        self.notes.iter().filter_map(Note::pitch)
    }

    /// Puts the notes in order, from low to high, and keeps one of each. Drums
    /// stay in the order they are in.
    pub fn sort_notes(&mut self) {
        self.notes.sort_by_key(|n| n.pitch().map(Pitch::midi));
        let mut i = 1;
        while i < self.notes.len() {
            let (before, note) = (&self.notes[..i], &self.notes[i]);
            if before.iter().any(|n| n.sounds_like(note)) {
                self.notes.remove(i);
            } else {
                i += 1;
            }
        }
    }
}

/// Tremolo on an event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tremolo {
    /// On one note, between two, or a buzz roll.
    pub kind: TremoloKind,
    /// Number of strokes, 1 to 5; absent for three. A buzz roll has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strokes: Option<u8>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// An arpeggio sign before a chord.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arpeggio {
    /// The kind of sign.
    pub kind: ArpeggioKind,
    /// The last staff the sign runs down to, when it spreads chords on several
    /// staves of the instrument.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_staff: Option<String>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// One notehead: a pitch, or a drum of a percussion staff.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Stable id, given only to a note that something points at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Sounding (concert) pitch with its spelling. Absent for a drum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<Kept<Pitch>>,
    /// The drum, by its id in the drum map of the staff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drum: Option<String>,
    /// Tied to the same pitch in the next event of the voice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tie: bool,
    /// A tie that leads to no note: let it ring.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub let_ring: bool,
    /// The side the tie curves to; `None` means automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie_side: Option<Placement>,
    /// Accidental display; `None` means automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accidental: Option<AccidentalDisplay>,
    /// The shape of the notehead; `None` for the usual one, or the one the
    /// drum map gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<Notehead>,
    /// The notehead is in brackets (a ghost note).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ghost: bool,
    /// Fingering, for example `"3"`, `"1-3"` or `"p"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingering: Option<String>,
    /// The string to play it on, from 1 for the highest. The fret follows from
    /// the pitch and the staff's tuning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string: Option<u8>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Note {
    /// A plain note of a pitch.
    pub fn new(pitch: Pitch) -> Note {
        Note {
            pitch: Some(pitch.into()),
            ..Default::default()
        }
    }

    /// The pitch, unless the note is a drum.
    pub fn pitch(&self) -> Option<Pitch> {
        self.pitch.as_ref().map(|p| p.value)
    }

    /// Gives the note another pitch. A drum has none and stays as it is.
    pub fn set_pitch(&mut self, pitch: Pitch) {
        if let Some(p) = &mut self.pitch {
            p.value = pitch;
        }
    }

    /// True when both notes are the same pitch or the same drum.
    pub fn sounds_like(&self, other: &Note) -> bool {
        self.pitch() == other.pitch() && self.drum == other.drum
    }
}

/// A spelled concert pitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pitch {
    /// Letter name.
    pub step: Step,
    /// Half steps from the natural: -2 to 2.
    #[serde(default)]
    pub alter: i8,
    /// Scientific octave number (middle C is C4).
    pub octave: i8,
}

impl Pitch {
    /// Diatonic steps above C0, used for vertical placement.
    pub fn diatonic_index(self) -> i32 {
        i32::from(self.octave) * 7 + self.step.index()
    }

    /// MIDI note number (middle C is 60).
    pub fn midi(self) -> i32 {
        (i32::from(self.octave) + 1) * 12 + self.step.semitones() + i32::from(self.alter)
    }
}

/// A letter name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum Step {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Step {
    /// 0 for C up to 6 for B.
    pub fn index(self) -> i32 {
        self as i32
    }

    /// Half steps above C.
    pub fn semitones(self) -> i32 {
        [0, 2, 4, 5, 7, 9, 11][self as usize]
    }
}

/// A Chord Symbol on the section's chord track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordSymbol {
    /// Position in the section.
    pub at: Fraction,
    /// No chord is played from here on (N.C.). The symbol then has no root and
    /// no quality.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_chord: bool,
    /// Root, for example `"F"` or `"Bb"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub root: String,
    /// Quality, for example `"maj"`, `"min"`, `"dom7"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub quality: String,
    /// Extensions and alterations, for example `["9", "#11"]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// Slash bass, for example `"A"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bass: Option<String>,
    /// The id of the Chord Diagram to show, when it is not the first one of
    /// this chord's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagram: Option<String>,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Kept<Offset>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A spanner from one event to another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Stable id.
    pub id: String,
    /// Kind of line, for example `"slur"`, `"hairpin.cresc"`, `"ottava.8va"`.
    /// Kept as text so that a reader skips kinds it does not draw;
    /// [`Line::kind`] gives the ones it knows.
    #[serde(rename = "type")]
    pub line_type: String,
    /// Start event id.
    pub from: String,
    /// End event id.
    pub to: String,
    /// The note of the start event it starts at, by its id, when that matters
    /// (a glissando from one note of a chord).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_note: Option<String>,
    /// The note of the end event it ends at, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_note: Option<String>,
    /// How long after the start of the start event it starts, when it starts
    /// partway through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_after: Option<Fraction>,
    /// How long after the start of the end event it ends, when it ends partway
    /// through it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_after: Option<Fraction>,
    /// The line comes from the section before: it starts at the section's
    /// left edge, and joins a line of its kind that goes on into this section.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_previous: bool,
    /// The line goes on into the next section.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub into_next: bool,
    /// For rit. and accel.: the tempo it arrives at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_tempo: Option<TargetTempo>,
    /// For hairpins: start (cresc.) or end (dim.) at niente.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub niente: bool,
    /// Above or below the staff; `None` uses the default for the kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Kept<Offset>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The tempo a rit. or accel. arrives at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetTempo {
    /// The beat it counts, for example `[1, 4]` for a quarter.
    pub beat_unit: Fraction,
    /// Beats per minute.
    #[serde(serialize_with = "whole_as_integer")]
    pub bpm: f64,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// One lyric syllable attached to an event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lyric {
    /// Event id the syllable sits under.
    pub event: String,
    /// The syllable.
    pub text: String,
    /// Where the syllable falls in its word, which decides hyphens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syllabic: Option<Syllabic>,
    /// Draw an extender line through the following notes (a melisma).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub extend: bool,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Kept<Offset>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Position of a syllable in its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Syllabic {
    Single,
    Begin,
    Middle,
    End,
}

/// One entry of the arrangement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrangementEntry {
    /// Stable id, used as a jump target.
    pub id: String,
    /// The section this entry plays. Two entries with the same id are linked repeats.
    pub section_id: String,
    /// Lyrics that replace the section's lyrics for this entry (the only override).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<Vec<Lyric>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A saved set of instruments to show together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Instrument ids in the view.
    pub instruments: Vec<String>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Instruments joined by a bracket or brace at the left of each line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bracket {
    /// Bracket or brace.
    #[serde(rename = "type")]
    pub bracket_type: BracketType,
    /// Neighbouring instrument ids, top to bottom.
    pub instruments: Vec<String>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A small nudge from the computed position, in staff spaces (x right, y down).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Offset {
    /// Right.
    pub x: f64,
    /// Down.
    pub y: f64,
}

/// A key change inside a section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyChange {
    /// Position in the section.
    pub at: Fraction,
    /// The new key.
    pub key: Key,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A time signature change inside a section. It starts a new bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeChange {
    /// Position in the section.
    pub at: Fraction,
    /// The new time signature.
    pub time: Kept<TimeSignature>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A tempo change inside a section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempoChange {
    /// Position in the section.
    pub at: Fraction,
    /// The new tempo.
    #[serde(flatten)]
    pub tempo: Tempo,
}

/// A barline style at a bar end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Barline {
    /// Position in the section; a bar end.
    pub at: Fraction,
    /// The style.
    #[serde(rename = "type")]
    pub barline_type: BarlineType,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A Rehearsal Mark: a boxed letter or number above the top staff, and a jump target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RehearsalMark {
    /// Stable id.
    pub id: String,
    /// Position in the section.
    pub at: Fraction,
    /// The mark, for example `"A"`.
    pub text: String,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Kept<Offset>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Expression, Technique or plain text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    /// Stable id.
    pub id: String,
    /// Expression (below the staff), Technique (above) or plain.
    #[serde(rename = "type")]
    pub text_type: TextType,
    /// The words. Dynamic letters are drawn with the music font.
    pub text: String,
    /// The event it is attached to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// The staff, for text not attached to an event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff: Option<String>,
    /// The position, for text not attached to an event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Fraction>,
    /// System text: shown once above the top staff in every view.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub system: bool,
    /// Above or below the staff; `None` uses the default for the type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Kept<Offset>>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Above or below the staff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Placement {
    Above,
    Below,
}

/// A clef change on one staff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClefChange {
    /// Position in the section.
    pub at: Fraction,
    /// The new clef.
    pub clef: Clef,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Events of one voice played in another group's time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tuplet {
    /// Stable id.
    pub id: String,
    /// First event id.
    pub from: String,
    /// Last event id.
    pub to: String,
    /// `[actual, normal]`: a triplet is `[3, 2]`.
    pub ratio: [u32; 2],
    /// Whether to draw a bracket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bracket: Option<TupletBracket>,
    /// What number to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<TupletNumber>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Stem direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum StemDirection {
    Up,
    Down,
    /// No stem.
    None,
}

/// The strings of a fretted instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    /// The sounding pitch of each open string, from string 1, the highest.
    pub strings: Vec<Kept<Pitch>>,
    /// The fret the capo is on. Frets are counted from it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub capo: u8,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl Tuning {
    /// The fret that gives a pitch on a string (from 1, the highest), counted
    /// from the capo. `None` when the string cannot play it.
    pub fn fret(&self, string: u8, pitch: Pitch) -> Option<u8> {
        let open = self.strings.get(usize::from(string).checked_sub(1)?)?;
        u8::try_from(pitch.midi() - open.midi() - i32::from(self.capo)).ok()
    }
}

/// One drum of a drum map: how it is written and how it sounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Drum {
    /// Name, for example `"Snare"`.
    pub name: String,
    /// Where it is written, in half spaces above the bottom line: 0 is that
    /// line, 1 the space above it.
    pub position: i8,
    /// The shape of its notehead; absent for the usual one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<Notehead>,
    /// The way its stem points; absent for automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stem: Option<StemDirection>,
    /// The General MIDI drum note it plays, 0 to 127.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi: Option<u8>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Fret positions for a chord.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordDiagram {
    /// Stable id.
    pub id: String,
    /// The chord it is for, as in a [`ChordSymbol`].
    pub root: String,
    /// The chord's quality.
    pub quality: String,
    /// The chord's extensions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// The chord's slash bass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bass: Option<String>,
    /// The fret on each string, from string 1, the highest: 0 is the open
    /// string, and `None` a string that is not played.
    pub frets: Vec<Option<u8>>,
    /// The finger on each string, when they are shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fingers: Vec<Option<String>>,
    /// Fingers laid across several strings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub barres: Vec<Barre>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

impl ChordDiagram {
    /// True when the diagram is for the chord of a symbol.
    pub fn is_for(&self, chord: &ChordSymbol) -> bool {
        !chord.no_chord
            && self.root == chord.root
            && self.quality == chord.quality
            && self.extensions == chord.extensions
            && self.bass == chord.bass
    }
}

impl Score {
    /// The Chord Diagram of a Chord Symbol: the one it names, or else the
    /// first one for its chord.
    pub fn chord_diagram(&self, chord: &ChordSymbol) -> Option<&ChordDiagram> {
        let named = chord
            .diagram
            .as_ref()
            .and_then(|id| self.chord_diagrams.iter().find(|d| d.id == *id));
        named.or_else(|| self.chord_diagrams.iter().find(|d| d.is_for(chord)))
    }
}

/// One finger across several strings of a Chord Diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Barre {
    /// The fret.
    pub fret: u8,
    /// The first string, from 1 for the highest.
    pub from: u8,
    /// The last string.
    pub to: u8,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}
