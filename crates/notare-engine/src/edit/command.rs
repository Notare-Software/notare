//! The commands themselves: every edit the score can take, and the names
//! Undo shows for them.

use indexmap::IndexMap;
use notare_model::{
    AccidentalDisplay, ArpeggioKind, Articulation, BarlineType, BeamMode, ChordSymbol, Clef, Drum,
    Fraction, Grace, Instrument, Key, Note, Notehead, Pitch, Placement, Section, StemDirection,
    Syllabic, Tempo, TextType, TimeSignature, TremoloKind, Tuning,
};

use super::fretted::TabView;
use crate::diagrams::Shape;

/// Where in a section a command works: a staff and a voice (0 to 3).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Loc {
    /// Section id.
    pub section: String,
    /// Staff id.
    pub staff: String,
    /// Voice, from 0.
    pub voice: usize,
}

/// Overwrite replaces the music under a new note; Insert pushes later music
/// to the right and the section grows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EntryMode {
    /// Replace what is there (the default, as in Sibelius and Finale).
    #[default]
    Overwrite,
    /// Make room by moving everything after the new note to the right.
    Insert,
}

/// What Insert mode pushes along.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InsertScope {
    /// The voice being typed in.
    Voice,
    /// Every voice of the staff.
    Staff,
    /// The whole section, with its chord symbols, key changes and so on.
    #[default]
    All,
}

/// Where a lyric is stored: on the section itself, or as the lyrics of one
/// linked repeat in the arrangement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricTarget {
    /// The section's own lyric line.
    Section(String),
    /// The lyrics override of an arrangement entry (verse 2, 3 and on).
    Entry(String),
}

/// Score information fields that the editor can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum InfoField {
    Title,
    Subtitle,
    Composer,
    Arranger,
    Lyricist,
    Copyright,
    Dedication,
}

/// What [`Command::SetNote`] changes on one note of a chord, or on all of
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteChange {
    /// The shape of the notehead; `None` for the usual one.
    Head(Option<Notehead>),
    /// The notehead in brackets, or not.
    Ghost(bool),
    /// The fingering; `None` or empty removes it.
    Fingering(Option<String>),
    /// Tied to the next note, or not.
    Tie(bool),
    /// A tie that leads to no note, or none.
    LetRing(bool),
    /// The side the tie curves to; `None` is automatic.
    TieSide(Option<Placement>),
    /// The string to play it on, from 1 for the highest; `None` leaves the
    /// choice to the layout.
    String(Option<u8>),
}

/// One editing action.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    // ---- Score ----
    /// Sets or clears a score information field.
    SetInfo {
        /// The field.
        field: InfoField,
        /// The new text; `None` or empty clears it.
        value: Option<String>,
    },
    /// Adds an instrument at the end. Its id and staff ids are made unique.
    AddInstrument {
        /// The instrument, usually from [`crate::templates::instrument`].
        instrument: Instrument,
    },
    /// Gives a player another instrument for part of a section, with its clef.
    ChangeInstrument {
        /// Section id.
        section: String,
        /// The id of the player's own instrument.
        player: String,
        /// Where they take the other one.
        at: Fraction,
        /// Where they take back what they had there, or `None` to stay on it
        /// until the next change or the end of the section.
        until: Option<Fraction>,
        /// The instrument, usually from [`crate::templates::instrument`], or
        /// `None` to remove the change at `at`.
        to: Option<Instrument>,
    },
    /// Removes an instrument and its music everywhere.
    RemoveInstrument {
        /// Instrument id.
        id: String,
    },
    /// Moves an instrument up or down the score.
    MoveInstrument {
        /// Current index.
        from: usize,
        /// New index.
        to: usize,
    },
    /// Renames an instrument.
    RenameInstrument {
        /// Instrument id.
        id: String,
        /// Full name.
        name: String,
        /// Short name for later lines.
        short_name: Option<String>,
    },

    // ---- Sections and arrangement ----
    /// Adds an empty section after an arrangement entry (or at the end), with
    /// the key, time and tempo of the section before it.
    AddSection {
        /// Name; empty for a section without one.
        name: String,
        /// Arrangement index to insert after; `None` appends.
        after: Option<usize>,
    },
    /// Renames a section.
    RenameSection {
        /// Section id.
        section: String,
        /// New name; empty leaves the section without one.
        name: String,
    },
    /// Sets or clears the pick-up length.
    SetPickup {
        /// Section id.
        section: String,
        /// Pick-up length; `None` or zero starts on beat 1.
        pickup: Option<Fraction>,
    },
    /// Sets the key signature at the start of a section.
    SetKey {
        /// Section id.
        section: String,
        /// The key, at concert pitch.
        key: Key,
    },
    /// Sets the time signature at the start of a section.
    SetTime {
        /// Section id.
        section: String,
        /// The time signature.
        time: TimeSignature,
    },
    /// Sets or clears the tempo at the start of a section.
    SetTempo {
        /// Section id.
        section: String,
        /// The tempo, or `None` to carry on from the section before.
        tempo: Option<Tempo>,
    },
    /// Adds, replaces or removes a key change inside a section.
    SetKeyChange {
        /// Section id.
        section: String,
        /// Position (after the start).
        at: Fraction,
        /// The new key at concert pitch, or `None` to remove the change at
        /// `at`.
        key: Option<Key>,
    },
    /// Adds, replaces or removes a time signature change inside a section.
    SetTimeChange {
        /// Section id.
        section: String,
        /// Position (after the start).
        at: Fraction,
        /// The new time, or `None` to remove the change at `at`.
        time: Option<TimeSignature>,
    },
    /// Moves every note of a section by half steps and respells its key and
    /// Chord Symbols.
    TransposeSection {
        /// Section id.
        section: String,
        /// Half steps up (+) or down (-).
        semitones: i32,
        /// Take the other enharmonic spelling.
        flip: bool,
    },
    /// Sets the instruments shrunk to a slim line in a section.
    SetHiddenInstruments {
        /// Section id.
        section: String,
        /// Instrument ids.
        instruments: Vec<String>,
    },
    /// Moves an arrangement entry.
    MoveEntry {
        /// Current index.
        from: usize,
        /// New index.
        to: usize,
    },
    /// Removes an arrangement entry. The section is deleted too when no
    /// other entry plays it.
    RemoveEntry {
        /// Arrangement index.
        index: usize,
    },
    /// Adds a linked repeat of an entry's section right after it.
    LinkedRepeat {
        /// Arrangement index.
        index: usize,
    },
    /// Copies an entry's section into a new section placed right after it.
    Duplicate {
        /// Arrangement index.
        index: usize,
    },
    /// Turns a linked repeat into its own section, keeping its lyrics.
    MakeIndependent {
        /// Arrangement index.
        index: usize,
    },
    /// Adds the next alternate ending of a section. Endings come at least
    /// two at a time, so a section without endings gets endings 1 and 2.
    AddAlternateEnding {
        /// The shared section.
        section: String,
    },
    /// Deletes an alternate ending and renumbers the rest. Endings come at
    /// least two at a time, so deleting one of two also settles the other:
    /// `merge_last` moves its music onto the end of the shared section,
    /// otherwise it is deleted too.
    DeleteEnding {
        /// The ending's section id.
        section: String,
        /// What happens to a last remaining ending.
        merge_last: bool,
    },
    /// Turns a section's last bars, from `from` to its end, into `count`
    /// alternate endings that each start with a copy of those bars.
    EndingsFromBars {
        /// The section.
        section: String,
        /// Where the endings start (a bar start).
        from: Fraction,
        /// How many endings, at least one.
        count: u32,
    },

    // ---- Views ----
    /// Adds a named view.
    AddView {
        /// Name.
        name: String,
        /// Instrument ids.
        instruments: Vec<String>,
    },
    /// Renames a view.
    RenameView {
        /// View id.
        id: String,
        /// New name.
        name: String,
    },
    /// Sets the instruments of a view.
    SetViewInstruments {
        /// View id.
        id: String,
        /// Instrument ids, in score order.
        instruments: Vec<String>,
    },
    /// Removes a view.
    RemoveView {
        /// View id.
        id: String,
    },

    // ---- Music ----
    /// Writes a note, chord or rest. Overwrite replaces what it covers; a note
    /// crossing a barline is split into tied notes.
    PlaceEvent {
        /// Staff and voice.
        loc: Loc,
        /// Position in the section.
        at: Fraction,
        /// Duration.
        dur: Fraction,
        /// Pitches; empty for a rest.
        pitches: Vec<Pitch>,
        /// Overwrite or Insert.
        mode: EntryMode,
    },
    /// Writes a note, chord or rest, pushing later music of `scope` along.
    /// Music pushed past `until` is cut off, and what follows it stays.
    InsertEvent {
        /// Where.
        loc: Loc,
        /// Position in the section.
        at: Fraction,
        /// Duration.
        dur: Fraction,
        /// Concert pitches; none writes a rest.
        pitches: Vec<Pitch>,
        /// What moves along.
        scope: InsertScope,
        /// Where the pushing stops.
        until: Option<Fraction>,
    },
    /// Fills a beat with a tuplet of rests, ready to be overwritten note by
    /// note. `ratio` is `[3, 2]` for a triplet.
    PlaceTuplet {
        /// Staff and voice.
        loc: Loc,
        /// Position in the section.
        at: Fraction,
        /// The written value of each note in the tuplet (an eighth for
        /// eighth-note triplets).
        unit: Fraction,
        /// Actual and normal counts.
        ratio: [u32; 2],
    },
    /// Adds a pitch to an existing event (a chord note). Turns a rest into a note.
    AddPitch {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// The pitch.
        pitch: Pitch,
    },
    /// Changes one note's pitch.
    SetPitch {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// Index of the note in the event.
        note: usize,
        /// The new pitch.
        pitch: Pitch,
    },
    /// Changes every note of an event at once (index for index), keeping ties.
    SetPitches {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// One pitch per note, in the event's note order.
        pitches: Vec<Pitch>,
    },
    /// Sets whether a note shows its accidental. The pitch stays.
    SetAccidental {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// Index of the note in the event.
        note: usize,
        /// `None` shows it only where it is needed.
        display: Option<AccidentalDisplay>,
    },
    /// Removes one note of a chord; removing the last note makes a rest.
    RemovePitch {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// Index of the note in the event.
        note: usize,
    },
    /// Deletes an event. In voice 1 the gap shows as rests; tuplet members
    /// become rests so the tuplet stays whole.
    DeleteEvent {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
    },
    /// Changes an event's duration, keeping its pitches (overwrites what the
    /// longer value covers).
    SetDuration {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// New duration.
        dur: Fraction,
    },
    /// Ties every note of an event to the next (or unties them all).
    ToggleTie {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
    },
    /// Adds or removes an articulation.
    ToggleArticulation {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// The articulation.
        articulation: Articulation,
    },
    /// Changes one note of an event, or every note of it.
    SetNote {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// Index of the note in the event; `None` for all its notes.
        note: Option<usize>,
        /// What changes.
        change: NoteChange,
    },
    /// Puts a finger on a string: changes the note there, or adds one to the
    /// chord.
    SetFret {
        /// Section id.
        section: String,
        /// Event ids: the pieces of a note split at a barline, for example.
        events: Vec<String>,
        /// The string, from 1 for the highest.
        string: u8,
        /// The fret, counted from the capo.
        fret: u8,
    },
    /// Shows a fretted instrument as notation, as tab or as both. The notes
    /// stay.
    SetTabView {
        /// Instrument id.
        instrument: String,
        /// The staves it gets.
        view: TabView,
    },
    /// Shows or hides Chord Diagrams on an instrument with strings. Showing
    /// them shows its Chord Symbols too.
    SetChordDiagrams {
        /// Instrument id.
        instrument: String,
        /// Whether they are shown.
        on: bool,
    },
    /// Chooses the Chord Diagram of a Chord Symbol.
    SetChordDiagram {
        /// Section id.
        section: String,
        /// Where the Chord Symbol is.
        at: Fraction,
        /// The instrument the shape is for.
        instrument: String,
        /// The shape, or `None` for the usual one.
        shape: Option<Shape>,
        /// For every Chord Symbol of this chord in the score, not only this
        /// one.
        everywhere: bool,
    },
    /// Changes the open strings and the capo of a fretted instrument. The
    /// notes keep their pitch.
    SetTuning {
        /// Instrument id.
        instrument: String,
        /// The tuning.
        tuning: Tuning,
    },
    /// Sets or removes the tremolo of events.
    SetTremolo {
        /// Section id.
        section: String,
        /// Event ids. For a tremolo between two notes, the first of the two.
        events: Vec<String>,
        /// The kind and the number of strokes (`None` for the usual three);
        /// `None` removes the tremolo.
        tremolo: Option<(TremoloKind, Option<u8>)>,
    },
    /// Sets or removes the arpeggio sign before chords.
    SetArpeggio {
        /// Section id.
        section: String,
        /// Event ids.
        events: Vec<String>,
        /// The kind of sign; `None` removes it.
        kind: Option<ArpeggioKind>,
        /// The last staff the sign runs down to, for chords on several staves
        /// of an instrument.
        to_staff: Option<String>,
    },
    /// Writes drums on a percussion staff, as [`Command::PlaceEvent`] does
    /// pitches.
    PlaceDrums {
        /// Staff and voice.
        loc: Loc,
        /// Position in the section.
        at: Fraction,
        /// Duration.
        dur: Fraction,
        /// The drums, by their ids in the staff's drum map.
        drums: Vec<String>,
        /// Overwrite or Insert.
        mode: EntryMode,
    },
    /// Adds a drum to notes, chords and rests: the pieces of one note.
    AddDrum {
        /// Section id.
        section: String,
        /// Event ids.
        events: Vec<String>,
        /// The drum.
        drum: String,
    },
    /// Changes one note to another drum.
    SetDrum {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// Index of the note in the event.
        note: usize,
        /// The drum.
        drum: String,
    },
    /// Replaces the drum map of a percussion staff. Drums that the music uses
    /// must stay in it.
    SetDrumMap {
        /// Staff id.
        staff: String,
        /// The drums by id, in the order they are listed.
        drums: IndexMap<String, Drum>,
    },
    /// Adds a grace note before an event.
    AddGrace {
        /// Section id.
        section: String,
        /// The event it leads into.
        event: String,
        /// The note: a pitch or a drum.
        note: Note,
        /// Written value (an eighth is usual).
        dur: Fraction,
        /// Slashed (acciaccatura) or not.
        kind: Grace,
    },
    /// Sets or removes the Chord Symbol at a position.
    SetChordSymbol {
        /// Section id.
        section: String,
        /// Position.
        at: Fraction,
        /// The symbol, or `None` to remove it. Its `at` is ignored.
        chord: Option<ChordSymbol>,
    },
    /// Sets or removes the lyric on an event.
    SetLyric {
        /// The section, or one linked repeat.
        target: LyricTarget,
        /// Event id.
        event: String,
        /// Syllable text; `None` or empty removes it.
        text: Option<String>,
        /// Where the syllable sits in its word.
        syllabic: Option<Syllabic>,
        /// Draw an extender line after it.
        extend: bool,
    },
    /// Sets or removes the Rehearsal Mark at a position.
    SetRehearsalMark {
        /// Section id.
        section: String,
        /// Position.
        at: Fraction,
        /// The text (`"A"`), or `None` to remove the mark.
        text: Option<String>,
    },
    /// Adds Expression, Technique or plain text on an event.
    AddText {
        /// Section id.
        section: String,
        /// Event id.
        event: String,
        /// Kind.
        kind: TextType,
        /// The words (`mf`, `pizz.`).
        text: String,
    },
    /// Removes a text item.
    RemoveText {
        /// Section id.
        section: String,
        /// Text id.
        id: String,
    },
    /// Adds a slur, hairpin or other line between two events.
    AddLine {
        /// Section id.
        section: String,
        /// Line type, as in the schema (`slur`, `crescendo`, `diminuendo`).
        kind: String,
        /// First event id.
        from: String,
        /// Last event id.
        to: String,
    },
    /// Removes a line.
    RemoveLine {
        /// Section id.
        section: String,
        /// Line id.
        id: String,
    },
    /// Shows the music of one staff to the player of another, as cue notes
    /// over their rests. One that meets a cue from the same staff makes that
    /// cue longer.
    AddCue {
        /// Section id.
        section: String,
        /// The staff of the player who reads the cue.
        staff: String,
        /// The staff the music is on.
        from: String,
        /// Where the cue starts.
        at: Fraction,
        /// How much of the music it shows.
        dur: Fraction,
    },
    /// Makes a cue show another stretch of the same staff.
    SetCueRange {
        /// Section id.
        section: String,
        /// The staff of the player who reads the cue.
        staff: String,
        /// Cue id.
        id: String,
        /// Where the cue starts.
        at: Fraction,
        /// How much of the music it shows.
        dur: Fraction,
    },
    /// Removes a cue.
    RemoveCue {
        /// Section id.
        section: String,
        /// The staff of the player who reads the cue.
        staff: String,
        /// Cue id.
        id: String,
    },
    /// Moves the end of a line to another event (a line growing as notes
    /// are typed).
    SetLineEnd {
        /// Section id.
        section: String,
        /// Line id.
        id: String,
        /// The new last event.
        to: String,
    },
    /// Adds, replaces or removes a clef change on a staff.
    SetClefChange {
        /// Section id.
        section: String,
        /// Staff id.
        staff: String,
        /// Position.
        at: Fraction,
        /// The clef, or `None` to remove the change at `at`.
        clef: Option<Clef>,
    },
    /// Adds an empty bar after the section's last bar.
    AddBar {
        /// Section id.
        section: String,
        /// The staff that holds the bar rest.
        staff: String,
    },
    /// Inserts an empty bar at a position, pushing later music to the right.
    InsertBar {
        /// Section id.
        section: String,
        /// Where the bar goes (a bar start).
        at: Fraction,
    },
    /// Inserts an empty bar of any length at a position, or adds it after the
    /// music when nothing starts there.
    InsertIrregularBar {
        /// Section id.
        section: String,
        /// The staff that holds the bar's rest after the last bar.
        staff: String,
        /// Where the bar goes (a bar start, or the end of the section).
        at: Fraction,
        /// How long it is.
        length: Fraction,
    },
    /// Deletes `[from, to)` on every staff and closes the gap.
    DeleteBars {
        /// Section id.
        section: String,
        /// Start.
        from: Fraction,
        /// End.
        to: Fraction,
    },
    /// Flips stems and the side lines are drawn on.
    Flip {
        /// Section id.
        section: String,
        /// Events whose stems flip.
        events: Vec<String>,
        /// Lines that move to the other side.
        lines: Vec<String>,
    },
    /// Sets or clears the stem direction of events; `None` is automatic.
    SetStem {
        /// Section id.
        section: String,
        /// Event ids.
        events: Vec<String>,
        /// The direction.
        stem: Option<StemDirection>,
    },
    /// Sets or clears the beam override of events; `None` beams by beat.
    SetBeam {
        /// Section id.
        section: String,
        /// Event ids.
        events: Vec<String>,
        /// The override.
        beam: Option<BeamMode>,
    },
    /// Swaps voices 1 and 2 on a staff between two positions.
    SwapVoices {
        /// Section id.
        section: String,
        /// Staff id.
        staff: String,
        /// Start.
        from: Fraction,
        /// End.
        to: Fraction,
    },
    /// Moves events to another staff, keeping their voice and position.
    MoveToStaff {
        /// Section id.
        section: String,
        /// Event ids.
        events: Vec<String>,
        /// The staff they move to.
        staff: String,
    },
    /// Copies a passage to another place, overwriting what is there.
    CopyPassage {
        /// What to copy.
        passage: Passage,
        /// Target section id.
        to_section: String,
        /// Target staves, one per staff of the passage, in the same order.
        to_staves: Vec<String>,
        /// Where the copy starts.
        at: Fraction,
    },
    /// Pastes a passage copied earlier: like [`Command::CopyPassage`], but
    /// the music comes from `source`, the section as it was when copied.
    PastePassage {
        /// The copied section.
        source: Box<Section>,
        /// What was copied from it.
        passage: Passage,
        /// Target section id.
        to_section: String,
        /// Target staves, one per staff of the passage, in the same order.
        to_staves: Vec<String>,
        /// Where the paste starts.
        at: Fraction,
    },
    /// Clears a passage, leaving rests (Delete on a bar selection).
    ClearPassage {
        /// What to clear.
        passage: Passage,
    },
    /// Adds pitches to notes and chords, tied on wherever the note they join
    /// is.
    AddPitches {
        /// The section.
        section: String,
        /// The notes: the pieces of a note split at a barline, for example.
        events: Vec<String>,
        /// Concert pitches.
        pitches: Vec<Pitch>,
    },
    /// Moves notes later in time, or earlier, over what is there. Notes tied
    /// together move as one, and a tuplet moves whole.
    MoveInTime {
        /// The section.
        section: String,
        /// The notes.
        events: Vec<String>,
        /// How far.
        by: Fraction,
    },
    /// Makes notes longer or shorter: `times` their length, then `plus`.
    Lengthen {
        /// The section.
        section: String,
        /// The notes.
        events: Vec<String>,
        /// Multiplies the length.
        times: Fraction,
        /// Adds to the length; negative shortens.
        plus: Fraction,
    },
    /// Cuts notes into separate notes, at a position or every `grid`.
    Split {
        /// The section.
        section: String,
        /// The notes.
        events: Vec<String>,
        /// Cut here, if given.
        at: Option<Fraction>,
        /// Otherwise cut at every multiple of this in the bar.
        grid: Fraction,
    },
    /// Draws notes as rhythm slashes, or as notes again.
    SetSlash {
        /// The section.
        section: String,
        /// The events.
        events: Vec<String>,
        /// Slashes or not.
        slash: bool,
    },
    /// Sets or removes a tempo mark at a position; at the start it is the
    /// section's tempo.
    SetTempoChange {
        /// The section.
        section: String,
        /// Position in the section.
        at: Fraction,
        /// The tempo; `None` removes the change.
        tempo: Option<Tempo>,
    },
    /// Sets the barline at a bar end; `None` goes back to the usual one.
    SetBarline {
        /// The section.
        section: String,
        /// The bar end.
        at: Fraction,
        /// The barline.
        style: Option<BarlineType>,
    },
    /// Adds text at a position, on a staff or for the whole system.
    AddTextAt {
        /// The section.
        section: String,
        /// The staff; `None` for system text.
        staff: Option<String>,
        /// Position in the section.
        at: Fraction,
        /// The kind of text.
        kind: TextType,
        /// The words.
        text: String,
    },
    /// Changes the words of a text.
    SetText {
        /// The section.
        section: String,
        /// The text's id.
        id: String,
        /// The new words.
        text: String,
    },
}

/// A stretch of music on one or more staves of a section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    /// Section id.
    pub section: String,
    /// Staff ids, top to bottom.
    pub staves: Vec<String>,
    /// One voice, or every voice.
    pub voice: Option<usize>,
    /// Start.
    pub from: Fraction,
    /// End.
    pub to: Fraction,
}

impl Command {
    /// A short name for the Undo and Redo menu items.
    pub fn label(&self) -> &'static str {
        use Command::*;
        match self {
            SetInfo { .. } => "Edit score info",
            AddInstrument { .. } => "Add instrument",
            ChangeInstrument { .. } => "Change instrument",
            RemoveInstrument { .. } => "Remove instrument",
            MoveInstrument { .. } => "Move instrument",
            RenameInstrument { .. } => "Rename instrument",
            AddSection { .. } => "Add section",
            RenameSection { .. } => "Rename section",
            SetPickup { .. } => "Pick-up",
            SetKey { .. } | SetKeyChange { .. } => "Key signature",
            SetTime { .. } | SetTimeChange { .. } => "Time signature",
            SetTempo { .. } => "Tempo",
            TransposeSection { .. } => "Transpose section",
            SetHiddenInstruments { .. } => "Hide instruments",
            MoveEntry { .. } => "Reorder sections",
            RemoveEntry { .. } => "Delete section",
            LinkedRepeat { .. } => "Linked repeat",
            Duplicate { .. } => "Duplicate section",
            MakeIndependent { .. } => "Make independent",
            AddAlternateEnding { .. } => "Add alternate ending",
            DeleteEnding { .. } => "Delete alternate ending",
            EndingsFromBars { .. } => "Make alternate endings",
            AddView { .. } => "Add view",
            RenameView { .. } => "Rename view",
            SetViewInstruments { .. } => "Edit view",
            RemoveView { .. } => "Delete view",
            PlaceEvent { pitches, .. } | InsertEvent { pitches, .. } if pitches.is_empty() => {
                "Rest"
            }
            PlaceEvent { .. } | InsertEvent { .. } => "Note",
            PlaceTuplet { .. } => "Tuplet",
            AddPitch { .. } | AddPitches { .. } => "Add note to chord",
            SetPitch { .. } | SetPitches { .. } => "Change pitch",
            SetAccidental { .. } => "Accidental",
            RemovePitch { .. } => "Delete note",
            DeleteEvent { .. } => "Delete",
            SetDuration { .. } => "Change duration",
            ToggleTie { .. } => "Tie",
            ToggleArticulation { .. } => "Articulation",
            SetNote { change, .. } => match change {
                NoteChange::Head(_) | NoteChange::Ghost(_) => "Notehead",
                NoteChange::Fingering(_) => "Fingering",
                NoteChange::Tie(_) | NoteChange::TieSide(_) => "Tie",
                NoteChange::LetRing(_) => "Let ring",
                NoteChange::String(_) => "String",
            },
            PlaceDrums { .. } => "Drum",
            AddDrum { .. } => "Add drum",
            SetDrum { .. } => "Change drum",
            SetDrumMap { .. } => "Drum map",
            SetFret { .. } => "Fret",
            SetTabView { .. } => "Tab staff",
            SetTuning { .. } => "Tuning",
            SetChordDiagrams { .. } => "Chord Diagrams",
            SetChordDiagram { .. } => "Chord Diagram",
            SetTremolo { .. } => "Tremolo",
            SetArpeggio { .. } => "Arpeggio",
            AddGrace { .. } => "Grace note",
            SetChordSymbol { .. } => "Chord Symbol",
            SetLyric { .. } => "Lyric",
            SetRehearsalMark { .. } => "Rehearsal Mark",
            AddText { .. } => "Text",
            RemoveText { .. } => "Delete text",
            AddLine { .. } => "Line",
            RemoveLine { .. } => "Delete line",
            SetLineEnd { .. } => "Line",
            AddCue { .. } => "Add cue",
            SetCueRange { .. } => "Change cue",
            RemoveCue { .. } => "Delete cue",
            SetClefChange { .. } => "Clef",
            AddBar { .. } | InsertBar { .. } | InsertIrregularBar { .. } => "Add bar",
            DeleteBars { .. } => "Delete bars",
            Flip { .. } => "Flip",
            SetStem { .. } => "Stem",
            SetBeam { .. } => "Beam",
            SwapVoices { .. } => "Swap voices",
            MoveToStaff { .. } => "Move to staff",
            CopyPassage { .. } => "Copy",
            PastePassage { .. } => "Paste",
            ClearPassage { .. } => "Delete",
            MoveInTime { .. } => "Move notes",
            Lengthen { .. } => "Change duration",
            Split { .. } => "Split notes",
            SetSlash { .. } => "Slashes",
            SetTempoChange { .. } => "Tempo",
            SetBarline { .. } => "Barline",
            AddTextAt { .. } | SetText { .. } => "Text",
        }
    }
}
