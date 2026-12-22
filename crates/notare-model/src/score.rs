//! Score types, matching `schema/v1/score.schema.json`.
//!
//! Every struct keeps fields it does not know in `extra`, so a file written by a
//! newer Notare keeps its data when an older one saves it.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Fraction;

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
    pub transposition: Option<Transposition>,
    /// Staves top to bottom.
    pub staves: Vec<Staff>,
    /// Whether this instrument shows the section's chord track.
    #[serde(default)]
    pub show_chord_symbols: bool,
    /// Playback settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback: Option<Playback>,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    /// General MIDI program number, 0 to 127.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<u8>,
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
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Staff type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum StaffType {
    #[default]
    Standard,
    Tab,
    Percussion,
}

/// Clef.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Clef {
    Treble,
    /// Treble clef an octave down (tenor voice, guitar).
    Treble8vb,
    Bass,
    Alto,
    Tenor,
    Percussion,
    Tab,
}

/// A named excerpt of the song with its own key, time signature and tempo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// Display name, for example `"Verse"`.
    pub name: String,
    /// Length of the pick-up bar, if the section does not start on beat 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pickup: Option<Fraction>,
    /// Key signature at the start of the section.
    pub key: Key,
    /// Time signature at the start of the section.
    pub time: TimeSignature,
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
    /// Unknown fields (for example a future `mode`).
    #[serde(flatten)]
    pub extra: Extra,
}

/// A time signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSignature {
    /// Top number.
    pub beats: u32,
    /// Bottom number.
    pub beat_type: u32,
}

impl TimeSignature {
    /// Length of one full bar in whole notes.
    pub fn bar_length(self) -> Fraction {
        Fraction::new(i64::from(self.beats), i64::from(self.beat_type))
    }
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
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Offset>,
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
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A note, chord or rest. An event with no notes is a rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Event {
    /// True if this event is a rest.
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }
}

/// One notehead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// Sounding (concert) pitch with its spelling.
    pub pitch: Pitch,
    /// Tied to the same pitch in the next event of the voice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tie: bool,
    /// Accidental display; `None` means automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accidental: Option<AccidentalDisplay>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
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
pub struct ChordSymbol {
    /// Position in the section.
    pub at: Fraction,
    /// Root, for example `"F"` or `"Bb"`.
    pub root: String,
    /// Quality, for example `"maj"`, `"min"`, `"dom7"`.
    pub quality: String,
    /// Extensions and alterations, for example `["9", "#11"]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// Slash bass, for example `"A"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bass: Option<String>,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Offset>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A spanner from one event to another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// For hairpins: start (cresc.) or end (dim.) at niente.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub niente: bool,
    /// Above or below the staff; `None` uses the default for the kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
    /// Nudge from the computed position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<Offset>,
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
    pub offset: Option<Offset>,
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

/// The shape joining a group of staves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum BracketType {
    Bracket,
    Brace,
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
    pub time: TimeSignature,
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

/// Straight or swing feel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Feel {
    Straight,
    Swing,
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

/// Barline styles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum BarlineType {
    #[default]
    Single,
    Double,
    Final,
    Dashed,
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
    pub offset: Option<Offset>,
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
    pub offset: Option<Offset>,
    /// Unknown fields.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The kind of a [`Text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum TextType {
    Expression,
    Technique,
    Plain,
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

/// Whether a tuplet shows a bracket.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TupletBracket {
    /// Only when the notes are not beamed together.
    #[default]
    Auto,
    /// Always.
    Show,
    /// Never.
    Hide,
}

/// The number shown on a tuplet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TupletNumber {
    /// `3`.
    #[default]
    Actual,
    /// `3:2`.
    Ratio,
    /// No number.
    None,
}

/// Stem direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum StemDirection {
    Up,
    Down,
}

/// Beam override, as on Sibelius Keypad layout 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BeamMode {
    /// Begin a new beam at this note.
    Start,
    /// Join the beam from the previous note.
    Middle,
    /// No beam.
    None,
}

/// A mark on an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Articulation {
    Staccato,
    Staccatissimo,
    Accent,
    Tenuto,
    Marcato,
    Fermata,
    BreathMark,
    Caesura,
}

/// The kind of a grace note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Grace {
    /// Slashed.
    Acciaccatura,
    /// Unslashed.
    Appoggiatura,
}

/// How a note's accidental is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccidentalDisplay {
    /// Follow the key signature and earlier notes in the bar.
    #[default]
    Auto,
    /// Always show it.
    Show,
    /// Never show it.
    Hide,
    /// Show it in parentheses.
    Courtesy,
}
