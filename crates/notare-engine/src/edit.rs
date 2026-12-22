//! Editing commands with undo and redo.
//!
//! Every way of editing (Sibelius and Finale key maps, the mouse, the panels)
//! goes through [`Command`], applied to a [`Document`]. A command either
//! changes the score and is recorded for undo, or fails with an [`EditError`]
//! and changes nothing.
//!
//! Undo keeps a copy of the score from before each command. Scores are small
//! (a few hundred kilobytes at most), so this is cheap and can never get out
//! of step with the commands.

use notare_model::{
    AccidentalDisplay, ArrangementEntry, Articulation, Barline, BarlineType, BeamMode, ChordSymbol,
    Clef, ClefChange, Event, Fraction, Grace, Instrument, Key, KeyChange, Line, Lyric, Note, Pitch,
    RehearsalMark, Score, Section, StaffContent, StemDirection, Syllabic, Tempo, TempoChange, Text,
    TextType, TimeChange, TimeSignature, Tuplet, View,
};

use crate::bars;
use crate::transpose;

mod passage;
mod time;

/// How many commands undo remembers.
pub const UNDO_LIMIT: usize = 500;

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
        /// Name.
        name: String,
        /// Arrangement index to insert after; `None` appends.
        after: Option<usize>,
    },
    /// Renames a section.
    RenameSection {
        /// Section id.
        section: String,
        /// New name.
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
        /// Sharps (+) or flats (-).
        fifths: i8,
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
        /// The new key, or `None` to remove the change at `at`.
        fifths: Option<i8>,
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
    /// Adds a grace note before an event.
    AddGrace {
        /// Section id.
        section: String,
        /// The event it leads into.
        event: String,
        /// Pitch.
        pitch: Pitch,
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
            AddGrace { .. } => "Grace note",
            SetChordSymbol { .. } => "Chord Symbol",
            SetLyric { .. } => "Lyric",
            SetRehearsalMark { .. } => "Rehearsal Mark",
            AddText { .. } => "Text",
            RemoveText { .. } => "Delete text",
            AddLine { .. } => "Line",
            RemoveLine { .. } => "Delete line",
            SetLineEnd { .. } => "Line",
            SetClefChange { .. } => "Clef",
            AddBar { .. } | InsertBar { .. } => "Add bar",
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

/// Why a command could not be applied. The score is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// No section with this id.
    #[error("no section {0:?}")]
    NoSection(String),
    /// No event with this id in the section.
    #[error("no event {0:?}")]
    NoEvent(String),
    /// No staff with this id.
    #[error("no staff {0:?}")]
    NoStaff(String),
    /// No instrument, view, line or text with this id.
    #[error("nothing with id {0:?}")]
    NotFound(String),
    /// An arrangement index out of range.
    #[error("no arrangement entry {0}")]
    NoEntry(usize),
    /// A value the score cannot hold.
    #[error("{0}")]
    Invalid(&'static str),
}

/// What a command created, so the editor can select it or move the caret.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// A new or changed event: (section id, event id).
    pub event: Option<(String, String)>,
    /// A new section id.
    pub section: Option<String>,
    /// A new arrangement index.
    pub entry: Option<usize>,
    /// A new id of another kind (instrument, view, text, line).
    pub id: Option<String>,
    /// For music: where the next note goes (the end of the new event).
    pub next_at: Option<Fraction>,
}

struct Step {
    label: &'static str,
    before: Score,
}

/// A rest stored for the time one key or button runs.
pub(crate) struct HeldRest {
    /// Its id while it is stored.
    pub event: String,
    before: Score,
    held: Score,
    revision: u64,
}

/// A score being edited, with undo and redo.
pub struct Document {
    score: Score,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Bumped on every change, undo and redo, so views know when to re-lay out.
    revision: u64,
    saved_revision: u64,
    /// Lets a section end in a short bar. Off by default: an edit that leaves
    /// a section's last bar short fills the rest of the bar with rests.
    pub short_last_bars: bool,
    /// Force Duration, off by default: a typed note is split and tied the
    /// standard way for the meter. On, it is written exactly as typed, split
    /// only at barlines.
    pub force_duration: bool,
}

impl Document {
    /// Starts editing a score.
    pub fn new(score: Score) -> Self {
        Document {
            score,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            saved_revision: 0,
            short_last_bars: false,
            force_duration: false,
        }
    }

    /// Stores a rest that so far only fills a gap, without an undo step, until
    /// [`Document::release_rest`].
    pub(crate) fn hold_rest(&mut self, section: &str, id: &str) -> Option<HeldRest> {
        let s = self.score.sections.get(section)?;
        let (staff, at, dur) = crate::input::gap_rest(s, id)?;
        let event = format!("e{}", next_event_number(s));
        let before = self.score.clone();
        let content = self
            .score
            .sections
            .get_mut(section)?
            .staves
            .entry(staff)
            .or_default();
        ensure_voice(content, 0);
        insert_sorted(&mut content.voices[0], rest_event(event.clone(), at, dur));
        Some(HeldRest {
            event,
            before,
            held: self.score.clone(),
            revision: self.revision,
        })
    }

    /// Ends [`Document::hold_rest`]. The rest stays if the score was changed
    /// meanwhile, as part of that change's undo step; otherwise it goes.
    /// Returns whether the score changed.
    pub(crate) fn release_rest(&mut self, rest: HeldRest) -> bool {
        if self.revision == rest.revision {
            self.score = rest.before;
            return false;
        }
        if let Some(i) = self.undo.iter().rposition(|s| s.before == rest.held) {
            if self.undo.len() == i + 1 && self.score == rest.before {
                // Deleting the rest leaves the gap as it was.
                self.undo.pop();
                self.revision = rest.revision;
                return false;
            }
            self.undo[i].before = rest.before;
        }
        true
    }

    /// The current score.
    pub fn score(&self) -> &Score {
        &self.score
    }

    /// Changes on every edit, undo and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// True when there are changes since the last [`Document::mark_saved`].
    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// Records that the score was saved.
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    /// Applies a command. On success it can be undone; a command that changes
    /// nothing is not recorded.
    pub fn apply(&mut self, command: Command) -> Result<Outcome, EditError> {
        let label = command.label();
        let mut next = self.score.clone();
        let outcome = self.run(&mut next, command)?;
        self.finish(&mut next);
        if next != self.score {
            let before = std::mem::replace(&mut self.score, next);
            self.undo.push(Step { label, before });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        Ok(outcome)
    }

    /// Applies several commands as one undo step. If any fails, none apply.
    pub fn apply_all(
        &mut self,
        label: &'static str,
        commands: impl IntoIterator<Item = Command>,
    ) -> Result<Vec<Outcome>, EditError> {
        let mut next = self.score.clone();
        let outcomes = commands
            .into_iter()
            .map(|c| self.run(&mut next, c))
            .collect::<Result<Vec<_>, _>>()?;
        self.finish(&mut next);
        if next != self.score {
            let before = std::mem::replace(&mut self.score, next);
            self.undo.push(Step { label, before });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        Ok(outcomes)
    }

    /// The label of the command Undo would revert.
    pub fn undo_label(&self) -> Option<&'static str> {
        self.undo.last().map(|s| s.label)
    }

    /// The label of the command Redo would apply again.
    pub fn redo_label(&self) -> Option<&'static str> {
        self.redo.last().map(|s| s.label)
    }

    /// Applies a command as part of the last undo step, so one Undo reverts
    /// both (a line growing with each note typed). With no step to join it
    /// is recorded on its own.
    pub fn apply_amend(&mut self, command: Command) -> Result<Outcome, EditError> {
        if self.undo.is_empty() {
            return self.apply(command);
        }
        let mut next = self.score.clone();
        let outcome = self.run(&mut next, command)?;
        self.finish(&mut next);
        if next != self.score {
            self.score = next;
            self.redo.clear();
            self.revision += 1;
        }
        Ok(outcome)
    }

    /// Applies one command, and with Force Duration off writes its notes the
    /// standard way for the meter.
    fn run(&self, next: &mut Score, command: Command) -> Result<Outcome, EditError> {
        use Command::*;
        let section = match &command {
            PlaceEvent { loc, .. } | InsertEvent { loc, .. } => Some(loc.section.clone()),
            SetDuration { section, .. } | MoveInTime { section, .. } | Lengthen { section, .. } => {
                Some(section.clone())
            }
            _ => None,
        }
        .filter(|_| !self.force_duration);
        let old = section
            .as_ref()
            .and_then(|id| next.sections.get(id))
            .cloned();
        let outcome = apply(next, command)?;
        if let Some(s) = section.and_then(|id| next.sections.get_mut(&id)) {
            time::split_for_meter(s, old.as_ref());
        }
        Ok(outcome)
    }

    /// Fills short last bars in the sections an edit changed, unless
    /// [`Document::short_last_bars`] allows them.
    fn finish(&self, next: &mut Score) {
        if self.short_last_bars {
            return;
        }
        for (id, section) in &mut next.sections {
            if self.score.sections.get(id) != Some(section) {
                fill_last_bar(section);
            }
        }
    }

    /// The labels of every step Undo can revert, newest first.
    pub fn undo_labels(&self) -> Vec<&'static str> {
        self.undo.iter().rev().map(|s| s.label).collect()
    }

    /// The labels of every step Redo can apply again, next first.
    pub fn redo_labels(&self) -> Vec<&'static str> {
        self.redo.iter().rev().map(|s| s.label).collect()
    }

    /// Undoes `count` steps (the undo history list). Returns how many were
    /// undone.
    pub fn undo_many(&mut self, count: usize) -> usize {
        (0..count).take_while(|_| self.undo().is_some()).count()
    }

    /// Redoes `count` steps. Returns how many were redone.
    pub fn redo_many(&mut self, count: usize) -> usize {
        (0..count).take_while(|_| self.redo().is_some()).count()
    }

    /// Reverts the last command. Returns its label.
    pub fn undo(&mut self) -> Option<&'static str> {
        let step = self.undo.pop()?;
        let after = std::mem::replace(&mut self.score, step.before);
        self.redo.push(Step {
            label: step.label,
            before: after,
        });
        self.revision += 1;
        Some(step.label)
    }

    /// Applies the last undone command again. Returns its label.
    pub fn redo(&mut self) -> Option<&'static str> {
        let step = self.redo.pop()?;
        let before = std::mem::replace(&mut self.score, step.before);
        self.undo.push(Step {
            label: step.label,
            before,
        });
        self.revision += 1;
        Some(step.label)
    }
}

/// Applies a command to a score directly, without undo.
pub fn apply(score: &mut Score, command: Command) -> Result<Outcome, EditError> {
    use Command::*;
    let mut out = Outcome::default();
    match command {
        SetInfo { field, value } => {
            let value = value.filter(|v| !v.trim().is_empty());
            let info = &mut score.info;
            *match field {
                InfoField::Title => &mut info.title,
                InfoField::Subtitle => &mut info.subtitle,
                InfoField::Composer => &mut info.composer,
                InfoField::Arranger => &mut info.arranger,
                InfoField::Lyricist => &mut info.lyricist,
                InfoField::Copyright => &mut info.copyright,
                InfoField::Dedication => &mut info.dedication,
            } = value;
        }
        AddInstrument { mut instrument } => {
            let base = if instrument.id.is_empty() {
                format!("i-{}", slug(&instrument.name))
            } else {
                instrument.id.clone()
            };
            instrument.id = unique_id(score, &base, &[]);
            let mut taken = vec![instrument.id.clone()];
            for (n, staff) in instrument.staves.iter_mut().enumerate() {
                let base = format!("s-{}{}", slug(&instrument.name), staff_suffix(n));
                staff.id = unique_id(score, &base, &taken);
                taken.push(staff.id.clone());
            }
            out.id = Some(instrument.id.clone());
            // Sections with no music yet (a blank score's first section) get
            // their four empty bars on the new instrument's first staff.
            if let Some(staff) = instrument.staves.first().map(|s| s.id.clone()) {
                for section in score.sections.values_mut() {
                    let empty = section
                        .staves
                        .values()
                        .all(|c| c.voices.iter().all(Vec::is_empty));
                    if empty {
                        pad_bars(section, &staff, NEW_SECTION_BARS);
                    }
                }
            }
            score.instruments.push(instrument);
        }
        RemoveInstrument { id } => {
            let index = score
                .instruments
                .iter()
                .position(|i| i.id == id)
                .ok_or_else(|| EditError::NotFound(id.clone()))?;
            let inst = score.instruments.remove(index);
            for staff in &inst.staves {
                for section in score.sections.values_mut() {
                    if let Some(content) = section.staves.shift_remove(&staff.id) {
                        let gone: Vec<String> = content
                            .voices
                            .iter()
                            .flatten()
                            .map(|e| e.id.clone())
                            .collect();
                        forget_events(section, &gone);
                    }
                    section
                        .texts
                        .retain(|t| t.staff.as_deref() != Some(&staff.id));
                }
            }
            for section in score.sections.values_mut() {
                section.hidden_instruments.retain(|i| *i != id);
            }
            for view in &mut score.views {
                view.instruments.retain(|i| *i != id);
            }
            for bracket in &mut score.brackets {
                bracket.instruments.retain(|i| *i != id);
            }
            score.brackets.retain(|b| !b.instruments.is_empty());
        }
        MoveInstrument { from, to } => {
            let n = score.instruments.len();
            if from >= n || to >= n {
                return Err(EditError::Invalid("no such instrument position"));
            }
            let inst = score.instruments.remove(from);
            score.instruments.insert(to, inst);
        }
        RenameInstrument {
            id,
            name,
            short_name,
        } => {
            let inst = score
                .instruments
                .iter_mut()
                .find(|i| i.id == id)
                .ok_or_else(|| EditError::NotFound(id.clone()))?;
            inst.name = name;
            inst.short_name = short_name.filter(|s| !s.is_empty());
        }

        AddSection { name, after } => {
            let index = match after {
                Some(i) if i < score.arrangement.len() => i + 1,
                Some(i) => return Err(EditError::NoEntry(i)),
                None => score.arrangement.len(),
            };
            let template = index
                .checked_sub(1)
                .and_then(|i| score.arrangement.get(i))
                .and_then(|e| score.sections.get(&e.section_id));
            let mut section = empty_section(&name, template);
            if let Some(staff) = score.instruments.iter().flat_map(|i| &i.staves).next() {
                pad_bars(&mut section, &staff.id, NEW_SECTION_BARS);
            }
            let id = unique_section_id(score, &name);
            score.sections.insert(id.clone(), section);
            let entry = new_entry(score, &id);
            score.arrangement.insert(index, entry);
            out.section = Some(id);
            out.entry = Some(index);
        }
        RenameSection { section, name } => {
            if name.trim().is_empty() {
                return Err(EditError::Invalid("a section needs a name"));
            }
            section_mut(score, &section)?.name = name;
        }
        SetPickup { section, pickup } => {
            let pickup = pickup.filter(|p| !p.is_zero());
            if pickup.is_some_and(|p| p < Fraction::ZERO) {
                return Err(EditError::Invalid("a pick-up cannot be negative"));
            }
            let s = section_mut(score, &section)?;
            if pickup.is_some_and(|p| p >= s.time.bar_length()) {
                return Err(EditError::Invalid("a pick-up must be shorter than a bar"));
            }
            let staff = rests_only(s);
            s.pickup = pickup;
            // A section with no notes yet keeps its empty bars after the
            // pick-up.
            if let Some((staff, bars)) = staff {
                s.staves.values_mut().for_each(|c| c.voices.clear());
                pad_bars(s, &staff, bars);
            }
        }
        SetKey { section, fifths } => {
            check_fifths(fifths)?;
            section_mut(score, &section)?.key = Key {
                fifths,
                ..Default::default()
            };
        }
        SetTime { section, time } => {
            check_time(time)?;
            section_mut(score, &section)?.time = time;
        }
        SetTempo { section, tempo } => {
            if tempo
                .as_ref()
                .is_some_and(|t| t.bpm.is_nan() || t.bpm <= 0.0)
            {
                return Err(EditError::Invalid("tempo must be positive"));
            }
            section_mut(score, &section)?.tempo = tempo;
        }
        SetKeyChange {
            section,
            at,
            fifths,
        } => {
            let s = section_mut(score, &section)?;
            s.key_changes.retain(|c| c.at != at);
            if let Some(fifths) = fifths {
                check_fifths(fifths)?;
                if at <= Fraction::ZERO {
                    s.key = Key {
                        fifths,
                        ..Default::default()
                    };
                } else {
                    s.key_changes.push(KeyChange {
                        at,
                        key: Key {
                            fifths,
                            ..Default::default()
                        },
                        extra: Default::default(),
                    });
                    s.key_changes.sort_by_key(|c| c.at);
                }
            }
        }
        SetTimeChange { section, at, time } => {
            let s = section_mut(score, &section)?;
            s.time_changes.retain(|c| c.at != at);
            if let Some(time) = time {
                check_time(time)?;
                if at <= Fraction::ZERO {
                    s.time = time;
                } else {
                    s.time_changes.push(TimeChange {
                        at,
                        time,
                        extra: Default::default(),
                    });
                    s.time_changes.sort_by_key(|c| c.at);
                }
            }
        }
        TransposeSection {
            section,
            semitones,
            flip,
        } => {
            transpose::transpose_section(section_mut(score, &section)?, semitones, flip);
        }
        SetHiddenInstruments {
            section,
            instruments,
        } => {
            section_mut(score, &section)?.hidden_instruments = instruments;
        }
        MoveEntry { from, to } => {
            let n = score.arrangement.len();
            if from >= n {
                return Err(EditError::NoEntry(from));
            }
            if to >= n {
                return Err(EditError::NoEntry(to));
            }
            let entry = score.arrangement.remove(from);
            score.arrangement.insert(to, entry);
            out.entry = Some(to);
        }
        RemoveEntry { index } => {
            if index >= score.arrangement.len() {
                return Err(EditError::NoEntry(index));
            }
            let entry = score.arrangement.remove(index);
            if !score
                .arrangement
                .iter()
                .any(|e| e.section_id == entry.section_id)
            {
                score.sections.shift_remove(&entry.section_id);
                for section in score.sections.values_mut() {
                    if section.ending_of.as_deref() == Some(&entry.section_id) {
                        section.ending_of = None;
                        section.ending_number = None;
                    }
                }
            }
        }
        LinkedRepeat { index } => {
            let source = score
                .arrangement
                .get(index)
                .ok_or(EditError::NoEntry(index))?
                .section_id
                .clone();
            let entry = new_entry(score, &source);
            score.arrangement.insert(index + 1, entry);
            out.entry = Some(index + 1);
            out.section = Some(source);
        }
        Duplicate { index } => {
            let entry = score
                .arrangement
                .get(index)
                .ok_or(EditError::NoEntry(index))?
                .clone();
            let mut section = score.sections[&entry.section_id].clone();
            if let Some(lyrics) = entry.lyrics {
                section.lyrics = lyrics;
            }
            // An ending's copy is the next ending of the same section.
            if let Some(base) = section.ending_of.clone() {
                let added = add_ending(score, &base)?;
                let id = added.section.clone().expect("an ending");
                let new = section_mut(score, &id)?;
                section.name = std::mem::take(&mut new.name);
                section.ending_number = new.ending_number;
                *new = section;
                return Ok(added);
            }
            let endings = endings_of(score, &entry.section_id);
            section.name = copy_name(score, &section.name);
            let id = unique_section_id(score, &section.name);
            score.sections.insert(id.clone(), section);
            // A section with endings is copied with them, after its last
            // ending.
            let at = score
                .arrangement
                .iter()
                .rposition(|e| endings.contains(&e.section_id))
                .map_or(index + 1, |i| i + 1);
            let new = new_entry(score, &id);
            score.arrangement.insert(at, new);
            for ending in &endings {
                let content = score.sections[ending].clone();
                let added = add_ending(score, &id)?;
                let new_id = added.section.expect("an ending");
                let new = section_mut(score, &new_id)?;
                let mut content = content;
                content.name = std::mem::take(&mut new.name);
                content.ending_of = Some(id.clone());
                content.ending_number = new.ending_number;
                *new = content;
            }
            out.section = Some(id);
            out.entry = Some(at);
        }
        MakeIndependent { index } => {
            let entry = score
                .arrangement
                .get(index)
                .ok_or(EditError::NoEntry(index))?
                .clone();
            let mut section = score
                .sections
                .get(&entry.section_id)
                .ok_or_else(|| EditError::NoSection(entry.section_id.clone()))?
                .clone();
            if let Some(lyrics) = entry.lyrics {
                section.lyrics = lyrics;
            }
            section.name = copy_name(score, &section.name);
            let id = unique_section_id(score, &section.name);
            score.sections.insert(id.clone(), section);
            let e = &mut score.arrangement[index];
            e.section_id = id.clone();
            e.lyrics = None;
            out.section = Some(id);
            out.entry = Some(index);
        }
        AddAlternateEnding { section } => {
            let first = add_ending(score, &section)?;
            if endings_of(score, &section).len() < 2 {
                add_ending(score, &section)?;
            }
            out = first;
        }
        DeleteEnding {
            section,
            merge_last,
        } => {
            out = delete_ending(score, &section, merge_last)?;
        }
        EndingsFromBars {
            section,
            from,
            count,
        } => {
            if count < 2 {
                return Err(EditError::Invalid("make at least two endings"));
            }
            let base = score
                .sections
                .get(&section)
                .ok_or_else(|| EditError::NoSection(section.clone()))?
                .clone();
            if base.ending_of.is_some() {
                return Err(EditError::Invalid("an ending cannot have its own endings"));
            }
            if score
                .sections
                .values()
                .any(|s| s.ending_of.as_deref() == Some(&section))
            {
                return Err(EditError::Invalid("this section already has endings"));
            }
            let end = bars::section_length(&base);
            if from <= Fraction::ZERO || from >= end {
                return Err(EditError::Invalid(
                    "select the last bars, leaving at least one bar before them",
                ));
            }
            let staves: Vec<String> = score
                .instruments
                .iter()
                .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
                .filter(|id| base.staves.contains_key(id))
                .collect();
            let passage = Passage {
                section: section.clone(),
                staves: staves.clone(),
                voice: None,
                from,
                to: end,
            };
            let mut first = None;
            for _ in 0..count {
                let added = add_ending(score, &section)?;
                let id = added.section.expect("an ending");
                if !staves.is_empty() {
                    passage::copy(score, &base, &passage, &id, &staves, Fraction::ZERO)?;
                }
                let ending = section_mut(score, &id)?;
                for c in base
                    .chord_symbols
                    .iter()
                    .filter(|c| c.at >= from && c.at < end)
                {
                    let mut c = c.clone();
                    c.at = c.at - from;
                    ending.chord_symbols.push(c);
                }
                first.get_or_insert((id, added.entry));
            }
            let s = section_mut(score, &section)?;
            passage::delete_bars(s, &section, from, end);
            if let Some((id, entry)) = first {
                out.section = Some(id);
                out.entry = entry;
            }
        }

        AddView { name, instruments } => {
            let id = unique_id(score, &format!("v-{}", slug(&name)), &[]);
            score.views.push(View {
                id: id.clone(),
                name,
                instruments: in_score_order(score, instruments),
                extra: Default::default(),
            });
            out.id = Some(id);
        }
        RenameView { id, name } => {
            view_mut(score, &id)?.name = name;
        }
        SetViewInstruments { id, instruments } => {
            let instruments = in_score_order(score, instruments);
            view_mut(score, &id)?.instruments = instruments;
        }
        RemoveView { id } => {
            let before = score.views.len();
            score.views.retain(|v| v.id != id);
            if score.views.len() == before {
                return Err(EditError::NotFound(id));
            }
        }

        PlaceEvent {
            loc,
            at,
            dur,
            pitches,
            mode,
        } => {
            check_staff(score, &loc.staff)?;
            if loc.voice > 3 {
                return Err(EditError::Invalid("there are four voices"));
            }
            if dur <= Fraction::ZERO || at < Fraction::ZERO {
                return Err(EditError::Invalid("a note needs a positive duration"));
            }
            let section = section_mut(score, &loc.section)?;
            if mode == EntryMode::Insert {
                shift_after(section, at, dur);
            }
            let (id, end) = place(section, &loc, at, dur, pitches);
            out.event = Some((loc.section.clone(), id));
            out.next_at = Some(end);
        }
        InsertEvent {
            loc,
            at,
            dur,
            pitches,
            scope,
            until,
        } => {
            check_staff(score, &loc.staff)?;
            if loc.voice > 3 {
                return Err(EditError::Invalid("there are four voices"));
            }
            if dur <= Fraction::ZERO || at < Fraction::ZERO {
                return Err(EditError::Invalid("a note needs a positive duration"));
            }
            let section = section_mut(score, &loc.section)?;
            let until = until.filter(|u| *u > at);
            if scope == InsertScope::All && until.is_none() {
                shift_after(section, at, dur);
            } else {
                let locs: Vec<Loc> = passage::voices(section)
                    .into_iter()
                    .flat_map(|(staff, n)| (0..n).map(move |v| (staff.clone(), v)))
                    .filter(|(staff, v)| match scope {
                        InsertScope::Voice => *staff == loc.staff && *v == loc.voice,
                        InsertScope::Staff => *staff == loc.staff,
                        InsertScope::All => true,
                    })
                    .map(|(staff, voice)| Loc {
                        section: loc.section.clone(),
                        staff,
                        voice,
                    })
                    .collect();
                time::open_gap(section, &locs, at, dur, until)?;
            }
            let (id, end) = place(section, &loc, at, dur, pitches);
            out.event = Some((loc.section.clone(), id));
            out.next_at = Some(end);
        }
        PlaceTuplet {
            loc,
            at,
            unit,
            ratio,
        } => {
            check_staff(score, &loc.staff)?;
            if ratio[0] < 2 || ratio[1] < 1 || unit <= Fraction::ZERO {
                return Err(EditError::Invalid("not a tuplet"));
            }
            let section = section_mut(score, &loc.section)?;
            let actual = i64::from(ratio[0]);
            let normal = i64::from(ratio[1]);
            let each = Fraction::new(unit.num() * normal, unit.den() * actual);
            let span = unit * normal;
            clear_range(section, &loc, at, at + span);
            let mut ids = Vec::new();
            let content = section.staves.entry(loc.staff.clone()).or_default();
            ensure_voice(content, loc.voice);
            let base = next_event_number(section);
            for k in 0..actual {
                let id = format!("e{}", base + k as u64);
                ids.push(id.clone());
                let content = section.staves.get_mut(&loc.staff).expect("just made");
                insert_sorted(
                    &mut content.voices[loc.voice],
                    rest_event(id, at + each * k, each),
                );
            }
            let content = section.staves.get_mut(&loc.staff).expect("just made");
            let tid = unique_in(
                content.tuplets.iter().map(|t| t.id.as_str()),
                "tu",
                content.tuplets.len() + 1,
            );
            content.tuplets.push(Tuplet {
                id: tid.clone(),
                from: ids[0].clone(),
                to: ids[ids.len() - 1].clone(),
                ratio,
                bracket: None,
                number: None,
                extra: Default::default(),
            });
            out.event = Some((loc.section.clone(), ids[0].clone()));
            out.id = Some(tid);
            out.next_at = Some(at);
        }
        AddPitch {
            section,
            event,
            pitch,
        } => {
            let ev = event_mut(score, &section, &event)?;
            if !ev.notes.iter().any(|n| n.pitch == pitch) {
                ev.notes.push(note(pitch));
                ev.notes.sort_by_key(|n| n.pitch.midi());
            }
            out.event = Some((section, event));
        }
        SetPitch {
            section,
            event,
            note,
            pitch,
        } => {
            let ev = event_mut(score, &section, &event)?;
            let n = ev
                .notes
                .get_mut(note)
                .ok_or(EditError::Invalid("no such note in the chord"))?;
            n.pitch = pitch;
            n.accidental = None;
            ev.notes.sort_by_key(|n| n.pitch.midi());
            ev.notes.dedup_by_key(|n| n.pitch);
            out.event = Some((section, event));
        }
        SetPitches {
            section,
            event,
            pitches,
        } => {
            let ev = event_mut(score, &section, &event)?;
            if pitches.len() != ev.notes.len() {
                return Err(EditError::Invalid("one pitch per note"));
            }
            for (n, pitch) in ev.notes.iter_mut().zip(pitches) {
                if n.pitch != pitch {
                    n.pitch = pitch;
                    n.accidental = None;
                }
            }
            ev.notes.sort_by_key(|n| n.pitch.midi());
            ev.notes.dedup_by_key(|n| n.pitch);
            out.event = Some((section, event));
        }
        SetAccidental {
            section,
            event,
            note,
            display,
        } => {
            let ev = event_mut(score, &section, &event)?;
            let n = ev
                .notes
                .get_mut(note)
                .ok_or(EditError::Invalid("no such note in the chord"))?;
            n.accidental = display;
            out.event = Some((section, event));
        }
        RemovePitch {
            section,
            event,
            note,
        } => {
            let ev = event_mut(score, &section, &event)?;
            if note >= ev.notes.len() {
                return Err(EditError::Invalid("no such note in the chord"));
            }
            ev.notes.remove(note);
            out.event = Some((section, event));
        }
        DeleteEvent { section, event } => {
            let s = section_mut(score, &section)?;
            let (staff, voice, index) =
                find_event(s, &event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
            let content = s.staves.get_mut(&staff).expect("found");
            let in_tuplet = tuplet_of(content, voice, &event).is_some();
            let ev = &mut content.voices[voice][index];
            if in_tuplet && ev.grace.is_none() {
                ev.notes.clear();
                ev.articulations.clear();
            } else {
                content.voices[voice].remove(index);
                forget_events(s, std::slice::from_ref(&event));
            }
        }
        SetDuration {
            section,
            event,
            dur,
        } => {
            if dur <= Fraction::ZERO {
                return Err(EditError::Invalid("a note needs a positive duration"));
            }
            let s = section_mut(score, &section)?;
            let (staff, voice, index) =
                find_event(s, &event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
            let content = &s.staves[&staff];
            let ev = &content.voices[voice][index];
            if ev.grace.is_some() {
                let ev = &mut s.staves.get_mut(&staff).expect("found").voices[voice][index];
                ev.dur = dur;
            } else {
                let at = ev.at;
                let pitches: Vec<Pitch> = ev.notes.iter().map(|n| n.pitch).collect();
                let loc = Loc {
                    section: section.clone(),
                    staff,
                    voice,
                };
                let marks = Attached::of(s, &loc, index);
                let (id, end) = place(s, &loc, at, dur, pitches);
                marks.restore(s, &loc, &id, end);
                out.event = Some((section, id));
                out.next_at = Some(end);
            }
        }
        ToggleTie { section, event } => {
            let ev = event_mut(score, &section, &event)?;
            if ev.notes.is_empty() {
                return Err(EditError::Invalid("a rest cannot be tied"));
            }
            let tie = !ev.notes.iter().all(|n| n.tie);
            for n in &mut ev.notes {
                n.tie = tie;
            }
        }
        ToggleArticulation {
            section,
            event,
            articulation,
        } => {
            let ev = event_mut(score, &section, &event)?;
            if let Some(i) = ev.articulations.iter().position(|a| *a == articulation) {
                ev.articulations.remove(i);
            } else {
                ev.articulations.push(articulation);
            }
        }
        AddGrace {
            section,
            event,
            pitch,
            dur,
            kind,
        } => {
            let s = section_mut(score, &section)?;
            let (staff, voice, index) =
                find_event(s, &event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
            let id = format!("e{}", next_event_number(s));
            let content = s.staves.get_mut(&staff).expect("found");
            let at = content.voices[voice][index].at;
            let mut grace = rest_event(id.clone(), at, dur);
            grace.notes.push(note(pitch));
            grace.grace = Some(kind);
            content.voices[voice].insert(index, grace);
            out.event = Some((section, id));
        }
        SetChordSymbol { section, at, chord } => {
            let s = section_mut(score, &section)?;
            s.chord_symbols.retain(|c| c.at != at);
            if let Some(mut chord) = chord {
                chord.at = at;
                s.chord_symbols.push(chord);
                s.chord_symbols.sort_by_key(|c| c.at);
            }
        }
        SetLyric {
            target,
            event,
            text,
            syllabic,
            extend,
        } => {
            let text = text.filter(|t| !t.trim().is_empty());
            let lyrics = match &target {
                LyricTarget::Section(id) => {
                    let s = section_mut(score, id)?;
                    if find_event(s, &event).is_none() {
                        return Err(EditError::NoEvent(event));
                    }
                    &mut s.lyrics
                }
                LyricTarget::Entry(id) => {
                    let index = score
                        .arrangement
                        .iter()
                        .position(|e| e.id == *id)
                        .ok_or_else(|| EditError::NotFound(id.clone()))?;
                    let section_id = score.arrangement[index].section_id.clone();
                    let source = score
                        .sections
                        .get(&section_id)
                        .ok_or(EditError::NoSection(section_id))?;
                    if find_event(source, &event).is_none() {
                        return Err(EditError::NoEvent(event));
                    }
                    // The first lyric typed on a linked repeat starts its own
                    // lyric line rather than editing the source's.
                    score.arrangement[index].lyrics.get_or_insert_with(Vec::new)
                }
            };
            lyrics.retain(|l| l.event != event);
            if let Some(text) = text {
                lyrics.push(Lyric {
                    event: event.clone(),
                    text,
                    syllabic,
                    extend,
                    offset: None,
                    extra: Default::default(),
                });
            }
            sort_lyrics(score, &target);
        }
        SetRehearsalMark { section, at, text } => {
            let s = section_mut(score, &section)?;
            let old = s.rehearsal_marks.iter().position(|m| m.at == at);
            match (old, text.filter(|t| !t.trim().is_empty())) {
                (Some(i), Some(text)) => s.rehearsal_marks[i].text = text,
                (Some(i), None) => {
                    s.rehearsal_marks.remove(i);
                }
                (None, Some(text)) => {
                    let id = unique_in(
                        s.rehearsal_marks.iter().map(|m| m.id.as_str()),
                        "rm",
                        s.rehearsal_marks.len() + 1,
                    );
                    s.rehearsal_marks.push(RehearsalMark {
                        id: id.clone(),
                        at,
                        text,
                        offset: None,
                        extra: Default::default(),
                    });
                    s.rehearsal_marks.sort_by_key(|m| m.at);
                    out.id = Some(id);
                }
                (None, None) => {}
            }
        }
        AddText {
            section,
            event,
            kind,
            text,
        } => {
            if text.trim().is_empty() {
                return Err(EditError::Invalid("text is empty"));
            }
            let s = section_mut(score, &section)?;
            if find_event(s, &event).is_none() {
                return Err(EditError::NoEvent(event));
            }
            let id = unique_in(
                s.texts.iter().map(|t| t.id.as_str()),
                "t",
                s.texts.len() + 1,
            );
            s.texts.push(Text {
                id: id.clone(),
                text_type: kind,
                text,
                event: Some(event),
                staff: None,
                at: None,
                system: false,
                placement: None,
                offset: None,
                extra: Default::default(),
            });
            out.id = Some(id);
        }
        RemoveText { section, id } => {
            let s = section_mut(score, &section)?;
            let before = s.texts.len();
            s.texts.retain(|t| t.id != id);
            if s.texts.len() == before {
                return Err(EditError::NotFound(id));
            }
        }
        AddLine {
            section,
            kind,
            from,
            to,
        } => {
            let s = section_mut(score, &section)?;
            for e in [&from, &to] {
                if find_event(s, e).is_none() {
                    return Err(EditError::NoEvent(e.clone()));
                }
            }
            let id = unique_in(
                s.lines.iter().map(|l| l.id.as_str()),
                "l",
                s.lines.len() + 1,
            );
            s.lines.push(Line {
                id: id.clone(),
                line_type: kind,
                from,
                to,
                niente: false,
                placement: None,
                offset: None,
                extra: Default::default(),
            });
            out.id = Some(id);
        }
        RemoveLine { section, id } => {
            let s = section_mut(score, &section)?;
            let before = s.lines.len();
            s.lines.retain(|l| l.id != id);
            if s.lines.len() == before {
                return Err(EditError::NotFound(id));
            }
        }
        SetLineEnd { section, id, to } => {
            let s = section_mut(score, &section)?;
            if find_event(s, &to).is_none() {
                return Err(EditError::NoEvent(to));
            }
            let line = s
                .lines
                .iter_mut()
                .find(|l| l.id == id)
                .ok_or_else(|| EditError::NotFound(id.clone()))?;
            line.to = to;
            out.id = Some(id);
        }
        SetClefChange {
            section,
            staff,
            at,
            clef,
        } => {
            check_staff(score, &staff)?;
            if at < Fraction::ZERO {
                return Err(EditError::Invalid(
                    "a clef change cannot come before the section",
                ));
            }
            let s = section_mut(score, &section)?;
            let content = s.staves.entry(staff).or_default();
            content.clef_changes.retain(|c| c.at != at);
            if let Some(clef) = clef {
                content.clef_changes.push(ClefChange {
                    at,
                    clef,
                    extra: Default::default(),
                });
                content.clef_changes.sort_by_key(|c| c.at);
            }
        }
        AddBar { section, staff } => {
            check_staff(score, &staff)?;
            let s = section_mut(score, &section)?;
            let at = passage::next_bar_start(s);
            let len = bars::time_at(s, at).bar_length();
            let loc = Loc {
                section: section.clone(),
                staff,
                voice: 0,
            };
            let (id, end) = place(s, &loc, at, len, Vec::new());
            out.event = Some((section, id));
            out.next_at = Some(end);
        }
        InsertBar { section, at } => {
            let s = section_mut(score, &section)?;
            // Notes never cross a bar start, so nothing needs cutting.
            let len = bars::time_at(s, at).bar_length();
            shift_after(s, at, len);
            out.next_at = Some(at);
        }
        DeleteBars { section, from, to } => {
            if to <= from {
                return Err(EditError::Invalid("nothing to delete"));
            }
            let s = section_mut(score, &section)?;
            passage::delete_bars(s, &section, from, to);
            out.next_at = Some(from);
        }
        Flip {
            section,
            events,
            lines,
        } => {
            passage::flip(score, &section, &events, &lines)?;
        }
        SetStem {
            section,
            events,
            stem,
        } => {
            for id in &events {
                event_mut(score, &section, id)?.stem = stem;
            }
        }
        SetBeam {
            section,
            events,
            beam,
        } => {
            for id in &events {
                event_mut(score, &section, id)?.beam = beam;
            }
        }
        SwapVoices {
            section,
            staff,
            from,
            to,
        } => {
            check_staff(score, &staff)?;
            let s = section_mut(score, &section)?;
            passage::swap_voices(s, &staff, from, to);
        }
        MoveToStaff {
            section,
            events,
            staff,
        } => {
            check_staff(score, &staff)?;
            let s = section_mut(score, &section)?;
            passage::move_to_staff(s, &section, &events, &staff)?;
            out.event = events.first().map(|e| (section.clone(), e.clone()));
        }
        CopyPassage {
            passage,
            to_section,
            to_staves,
            at,
        } => {
            if passage.to <= passage.from {
                return Err(EditError::Invalid("nothing to copy"));
            }
            if passage.staves.len() != to_staves.len() {
                return Err(EditError::Invalid("one target staff per staff copied"));
            }
            for staff in passage.staves.iter().chain(&to_staves) {
                check_staff(score, staff)?;
            }
            let source = section_mut(score, &passage.section)?.clone();
            let first = passage::copy(score, &source, &passage, &to_section, &to_staves, at)?;
            out.event = first.map(|id| (to_section.clone(), id));
            out.next_at = Some(at + (passage.to - passage.from));
        }
        PastePassage {
            source,
            passage,
            to_section,
            to_staves,
            at,
        } => {
            if passage.to <= passage.from {
                return Err(EditError::Invalid("nothing to paste"));
            }
            if passage.staves.len() != to_staves.len() {
                return Err(EditError::Invalid("one target staff per staff copied"));
            }
            for staff in &to_staves {
                check_staff(score, staff)?;
            }
            let first = passage::copy(score, &source, &passage, &to_section, &to_staves, at)?;
            out.event = first.map(|id| (to_section.clone(), id));
            out.next_at = Some(at + (passage.to - passage.from));
        }
        ClearPassage { passage } => {
            if passage.to <= passage.from {
                return Err(EditError::Invalid("nothing to delete"));
            }
            for staff in &passage.staves {
                check_staff(score, staff)?;
            }
            passage::clear(section_mut(score, &passage.section)?, &passage);
            out.next_at = Some(passage.from);
        }
        AddPitches {
            section,
            events,
            pitches,
        } => {
            for event in &events {
                let ev = event_mut(score, &section, event)?;
                let tie = !ev.notes.is_empty() && ev.notes.iter().all(|n| n.tie);
                for p in &pitches {
                    if !ev.notes.iter().any(|n| n.pitch == *p) {
                        ev.notes.push(Note { tie, ..note(*p) });
                    }
                }
                ev.notes.sort_by_key(|n| n.pitch.midi());
            }
            out.event = events.into_iter().next().map(|e| (section, e));
        }
        MoveInTime {
            section,
            events,
            by,
        } => {
            time::move_by(section_mut(score, &section)?, &section, &events, by)?;
        }
        Lengthen {
            section,
            events,
            times,
            plus,
        } => {
            time::set_lengths(section_mut(score, &section)?, &section, &events, |d| {
                Fraction::new(d.num() * times.num(), d.den() * times.den()) + plus
            })?;
        }
        Split {
            section,
            events,
            at,
            grid,
        } => {
            if grid <= Fraction::ZERO {
                return Err(EditError::Invalid("the grid must be positive"));
            }
            let s = section_mut(score, &section)?;
            let bars = s.clone();
            let any = time::split(s, &section, &events, |from, to| match at {
                Some(at) => vec![at],
                None => {
                    let mut cuts = Vec::new();
                    let mut x = bar_at(&bars, from).0;
                    while x < to {
                        cuts.push(x);
                        x = (x + grid).min(bar_at(&bars, x).1);
                    }
                    cuts
                }
            })?;
            if !any {
                return Err(EditError::Invalid(
                    "these notes are no longer than the grid; Alt+[ makes it finer",
                ));
            }
        }
        SetSlash {
            section,
            events,
            slash,
        } => {
            for id in &events {
                event_mut(score, &section, id)?.slash = slash;
            }
        }
        SetTempoChange { section, at, tempo } => {
            if tempo
                .as_ref()
                .is_some_and(|t| t.bpm.is_nan() || t.bpm <= 0.0)
            {
                return Err(EditError::Invalid("tempo must be positive"));
            }
            let s = section_mut(score, &section)?;
            if at <= Fraction::ZERO {
                s.tempo = tempo;
            } else {
                s.tempo_changes.retain(|c| c.at != at);
                if let Some(tempo) = tempo {
                    s.tempo_changes.push(TempoChange { at, tempo });
                    s.tempo_changes.sort_by_key(|c| c.at);
                }
            }
        }
        SetBarline { section, at, style } => {
            let s = section_mut(score, &section)?;
            s.barlines.retain(|b| b.at != at);
            if let Some(barline_type) = style {
                s.barlines.push(Barline {
                    at,
                    barline_type,
                    extra: Default::default(),
                });
                s.barlines.sort_by_key(|b| b.at);
            }
        }
        AddTextAt {
            section,
            staff,
            at,
            kind,
            text,
        } => {
            if text.trim().is_empty() {
                return Err(EditError::Invalid("text is empty"));
            }
            if let Some(staff) = &staff {
                check_staff(score, staff)?;
            }
            let s = section_mut(score, &section)?;
            let id = unique_in(
                s.texts.iter().map(|t| t.id.as_str()),
                "t",
                s.texts.len() + 1,
            );
            s.texts.push(Text {
                id: id.clone(),
                text_type: kind,
                text,
                event: None,
                system: staff.is_none(),
                staff,
                at: Some(at),
                placement: None,
                offset: None,
                extra: Default::default(),
            });
            out.id = Some(id);
        }
        SetText { section, id, text } => {
            if text.trim().is_empty() {
                return Err(EditError::Invalid("text is empty"));
            }
            section_mut(score, &section)?
                .texts
                .iter_mut()
                .find(|t| t.id == id)
                .ok_or_else(|| EditError::NotFound(id.clone()))?
                .text = text;
            out.id = Some(id);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Music helpers

/// The plain note values, longest first: breve to 128th, each also dotted.
const PLAIN: [(i64, i64); 18] = [
    (3, 1),
    (2, 1),
    (3, 2),
    (1, 1),
    (3, 4),
    (1, 2),
    (3, 8),
    (1, 4),
    (3, 16),
    (1, 8),
    (3, 32),
    (1, 16),
    (3, 64),
    (1, 32),
    (3, 128),
    (1, 64),
    (3, 256),
    (1, 128),
];

/// True when a duration can be written as one note (plain or dotted).
pub fn is_plain(dur: Fraction) -> bool {
    PLAIN.iter().any(|&(n, d)| Fraction::new(n, d) == dur)
}

/// True for a double-dotted note value (7/4 of a plain value).
fn is_double_dotted(dur: Fraction) -> bool {
    let base = Fraction::new(dur.num() * 4, dur.den() * 7);
    let power_of_two = |n: i64| n > 0 && n & (n - 1) == 0;
    (base.num() == 1 && power_of_two(base.den())) || base == Fraction::new(2, 1)
}

/// Splits a length into plain values, longest first.
fn plain_values(mut len: Fraction) -> Vec<Fraction> {
    let mut out = Vec::new();
    while len > Fraction::ZERO {
        let Some(v) = PLAIN
            .iter()
            .map(|&(n, d)| Fraction::new(n, d))
            .find(|v| *v <= len)
        else {
            // Shorter than a 128th: keep the remainder as it is.
            out.push(len);
            break;
        };
        out.push(v);
        len = len - v;
    }
    out
}

/// Bar starts of a section from 0 up to at least `upto`, continuing with full
/// bars past the end of the music.
pub fn bar_starts(section: &Section, upto: Fraction) -> Vec<Fraction> {
    let bars = bars::section_bars(section);
    let mut starts: Vec<Fraction> = bars.iter().map(|b| b.start).collect();
    let (mut at, time) = bars
        .last()
        .map(|b| (b.start + b.time.bar_length().max(b.length), b.time))
        .unwrap_or((Fraction::ZERO, section.time));
    // A short last bar is only short because the music ends there; past it
    // the bar is full.
    if let Some(last) = bars.last()
        && last.pickup
    {
        at = last.end();
    }
    while at <= upto {
        starts.push(at);
        at = at + time.bar_length();
    }
    starts.dedup();
    starts
}

/// The bar containing `at`: (start, end).
pub fn bar_at(section: &Section, at: Fraction) -> (Fraction, Fraction) {
    let starts = bar_starts(section, at + section.time.bar_length() * 2);
    let i = starts.iter().rposition(|s| *s <= at).unwrap_or(0);
    let start = starts[i];
    let end = starts
        .get(i + 1)
        .copied()
        .unwrap_or(start + bars::time_at(section, start).bar_length());
    (start, end)
}

fn note(pitch: Pitch) -> Note {
    Note {
        pitch,
        tie: false,
        accidental: None,
        extra: Default::default(),
    }
}

fn rest_event(id: String, at: Fraction, dur: Fraction) -> Event {
    Event {
        id,
        at,
        dur,
        notes: Vec::new(),
        stem: None,
        beam: None,
        articulations: Vec::new(),
        slash: false,
        grace: None,
        extra: Default::default(),
    }
}

fn ensure_voice(content: &mut StaffContent, voice: usize) {
    while content.voices.len() <= voice {
        content.voices.push(Vec::new());
    }
}

/// Inserts an event keeping the voice in order (grace notes before the event
/// at the same position).
fn insert_sorted(voice: &mut Vec<Event>, event: Event) {
    let i = voice
        .iter()
        .position(|e| e.at > event.at || (e.at == event.at && e.grace.is_none()))
        .unwrap_or(voice.len());
    voice.insert(i, event);
}

/// Adds one alternate ending after a section's last ending (with a linked
/// repeat of the section before it), or right after the section.
fn add_ending(score: &mut Score, section: &str) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let section = section.to_owned();
    let base = score
        .sections
        .get(&section)
        .ok_or_else(|| EditError::NoSection(section.clone()))?
        .clone();
    if base.ending_of.is_some() {
        return Err(EditError::Invalid("an ending cannot have its own endings"));
    }
    let endings: Vec<String> = score
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(&section))
        .map(|(id, _)| id.clone())
        .collect();
    let number = endings.len() as u32 + 1;
    let mut ending = empty_section(&format!("Ending {number}"), Some(&base));
    ending.pickup = None;
    ending.tempo = None;
    ending.ending_of = Some(section.clone());
    ending.ending_number = Some(number);
    let id = unique_section_id(score, &format!("{} end{number}", base.name));
    score.sections.insert(id.clone(), ending);
    let last_ending = score
        .arrangement
        .iter()
        .rposition(|e| endings.contains(&e.section_id));
    let index = match last_ending {
        Some(i) => {
            let repeat = new_entry(score, &section);
            score.arrangement.insert(i + 1, repeat);
            i + 2
        }
        None => {
            let first = score
                .arrangement
                .iter()
                .position(|e| e.section_id == section);
            first.map_or(score.arrangement.len(), |i| i + 1)
        }
    };
    let entry = new_entry(score, &id);
    score.arrangement.insert(index, entry);
    out.section = Some(id);
    out.entry = Some(index);
    Ok(out)
}

/// Deletes an ending: its section, its entry, and the linked repeat of the
/// shared section that led into it; then renumbers the rest. A last
/// remaining ending is merged into the shared section or deleted.
fn delete_ending(score: &mut Score, ending: &str, merge_last: bool) -> Result<Outcome, EditError> {
    let base = score
        .sections
        .get(ending)
        .ok_or_else(|| EditError::NoSection(ending.to_owned()))?
        .ending_of
        .clone()
        .ok_or(EditError::Invalid("not an alternate ending"))?;
    remove_ending_entries(score, &base, ending);
    score.sections.shift_remove(ending);
    let rest = endings_of(score, &base);
    for (n, id) in rest.iter().enumerate() {
        let s = score.sections.get_mut(id).expect("listed");
        let number = n as u32 + 1;
        if s.ending_number
            .is_some_and(|old| s.name == format!("Ending {old}"))
        {
            s.name = format!("Ending {number}");
        }
        s.ending_number = Some(number);
    }
    let mut out = Outcome::default();
    if let [last] = rest.as_slice() {
        if merge_last {
            merge_ending(score, &base, last)?;
        } else {
            remove_ending_entries(score, &base, last);
            score.sections.shift_remove(last);
        }
    }
    out.section = Some(base.clone());
    out.entry = score.arrangement.iter().position(|e| e.section_id == base);
    Ok(out)
}

/// Removes an ending's entries and, for each, the linked repeat of the
/// shared section that led into it (the one before it, or for the first
/// ending, the one after it).
fn remove_ending_entries(score: &mut Score, base: &str, ending: &str) {
    let is_ending = |score: &Score, i: usize| {
        score
            .arrangement
            .get(i)
            .and_then(|e| score.sections.get(&e.section_id))
            .is_some_and(|s| s.ending_of.as_deref() == Some(base))
    };
    let is_base = |score: &Score, i: usize| {
        score
            .arrangement
            .get(i)
            .is_some_and(|e| e.section_id == base)
    };
    while let Some(i) = score
        .arrangement
        .iter()
        .position(|e| e.section_id == ending)
    {
        score.arrangement.remove(i);
        if i >= 2 && is_base(score, i - 1) && is_ending(score, i - 2) {
            score.arrangement.remove(i - 1);
        } else if is_base(score, i) && is_ending(score, i + 1) {
            score.arrangement.remove(i);
        }
    }
}

/// Moves a last ending's music onto the end of its shared section and
/// deletes the ending.
fn merge_ending(score: &mut Score, base: &str, ending: &str) -> Result<(), EditError> {
    let source = score.sections[ending].clone();
    let len = bars::section_length(&source);
    let at = passage::next_bar_start(&score.sections[base]);
    let staves: Vec<String> = score
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .filter(|id| source.staves.contains_key(id))
        .collect();
    if !staves.is_empty() {
        let passage = Passage {
            section: ending.to_owned(),
            staves: staves.clone(),
            voice: None,
            from: Fraction::ZERO,
            to: len,
        };
        passage::copy(score, &source, &passage, base, &staves, at)?;
    }
    let target = section_mut(score, base)?;
    for c in &source.chord_symbols {
        let mut c = c.clone();
        c.at = c.at + at;
        target.chord_symbols.push(c);
    }
    remove_ending_entries(score, base, ending);
    score.sections.shift_remove(ending);
    Ok(())
}

/// A section's alternate endings, first to last.
fn endings_of(score: &Score, section: &str) -> Vec<String> {
    let mut endings: Vec<(u32, String)> = score
        .sections
        .iter()
        .filter(|(_, s)| s.ending_of.as_deref() == Some(section))
        .map(|(id, s)| (s.ending_number.unwrap_or(0), id.clone()))
        .collect();
    endings.sort();
    endings.into_iter().map(|(_, id)| id).collect()
}

/// How many empty bars a new section starts with.
pub const NEW_SECTION_BARS: usize = 4;

/// Fills the rest of a section's last bar with rests when the music stops
/// part way through it. The rests go on the staff whose music ends last.
pub fn fill_last_bar(section: &mut Section) {
    let Some(last) = bars::section_bars(section).last().copied() else {
        return;
    };
    if last.pickup || !last.is_short() {
        return;
    }
    let from = last.end();
    let to = last.start + last.time.bar_length();
    let Some(staff) = section
        .staves
        .iter()
        .filter(|(_, c)| {
            c.voices
                .iter()
                .flatten()
                .any(|e| e.grace.is_none() && e.at + e.dur == from)
        })
        .map(|(id, _)| id.clone())
        .next()
    else {
        return;
    };
    let rests = pieces(section, from, to - from);
    let base = next_event_number(section);
    let content = section.staves.get_mut(&staff).expect("found");
    ensure_voice(content, 0);
    for (k, (at, dur)) in rests.into_iter().enumerate() {
        insert_sorted(
            &mut content.voices[0],
            rest_event(format!("e{}", base + k as u64), at, dur),
        );
    }
}

/// Gives a section with no music `bars` empty bars after its pick-up, with a
/// bar rest in the last one.
fn pad_bars(section: &mut Section, staff: &str, bars: usize) {
    if bars < 2 {
        return;
    }
    let bar = section.time.bar_length();
    let at = section.pickup.unwrap_or(Fraction::ZERO) + bar * (bars as i64 - 1);
    let id = format!("e{}", next_event_number(section));
    let content = section.staves.entry(staff.to_owned()).or_default();
    ensure_voice(content, 0);
    insert_sorted(&mut content.voices[0], rest_event(id, at, bar));
}

/// For a section that holds only rests, the staff that holds them and how
/// many bars they fill after the pick-up.
fn rests_only(section: &Section) -> Option<(String, usize)> {
    let mut events = section
        .staves
        .iter()
        .flat_map(|(id, c)| c.voices.iter().flatten().map(move |e| (id, e)));
    if events.clone().next().is_none() || events.clone().any(|(_, e)| !e.notes.is_empty()) {
        return None;
    }
    if !section.lyrics.is_empty() || !section.lines.is_empty() {
        return None;
    }
    let (staff, _) = events.clone().next()?;
    let staff = staff.clone();
    let end = events
        .by_ref()
        .map(|(_, e)| e.at + e.dur)
        .max()
        .unwrap_or(Fraction::ZERO);
    let start = section.pickup.unwrap_or(Fraction::ZERO);
    let bar = section.time.bar_length();
    let mut bars = 1;
    while start + bar * bars < end {
        bars += 1;
    }
    Some((staff, bars as usize))
}

/// The next free event number in a section (`e<n>`).
fn next_event_number(section: &Section) -> u64 {
    section
        .staves
        .values()
        .flat_map(|c| c.voices.iter().flatten())
        .filter_map(|e| e.id.strip_prefix('e')?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
        + 1
}

/// The events tied together with the one at `index` of a voice, as indexes.
pub fn tied_chain(voice: &[Event], index: usize) -> std::ops::RangeInclusive<usize> {
    let (first, last) = time::chain(voice, index);
    first..=last
}

/// Finds an event: (staff id, voice, index).
pub fn find_event(section: &Section, id: &str) -> Option<(String, usize, usize)> {
    for (staff, content) in &section.staves {
        for (v, voice) in content.voices.iter().enumerate() {
            if let Some(i) = voice.iter().position(|e| e.id == id) {
                return Some((staff.clone(), v, i));
            }
        }
    }
    None
}

fn tuplet_of<'a>(content: &'a StaffContent, voice: usize, id: &str) -> Option<&'a Tuplet> {
    let events = content.voices.get(voice)?;
    let index = events.iter().position(|e| e.id == id)?;
    content.tuplets.iter().find(|t| {
        let from = events.iter().position(|e| e.id == t.from);
        let to = events.iter().position(|e| e.id == t.to);
        matches!((from, to), (Some(f), Some(t)) if f <= index && index <= t)
    })
}

/// Removes references to deleted events: lyrics, texts, lines, tuplets.
fn forget_events(section: &mut Section, gone: &[String]) {
    let gone = |id: &str| gone.iter().any(|g| g == id);
    section.lyrics.retain(|l| !gone(&l.event));
    section
        .texts
        .retain(|t| !t.event.as_deref().is_some_and(&gone));
    section.lines.retain(|l| !gone(&l.from) && !gone(&l.to));
    for content in section.staves.values_mut() {
        content.tuplets.retain(|t| !gone(&t.from) && !gone(&t.to));
    }
}

/// Clears `[from, to)` in one voice: events inside are removed, events that
/// start before and run into it are shortened, and tuplets it touches are
/// removed whole. Returns the ids removed.
fn clear_range(section: &mut Section, loc: &Loc, from: Fraction, to: Fraction) -> Vec<String> {
    let Some(content) = section.staves.get_mut(&loc.staff) else {
        return Vec::new();
    };
    let Some(events) = content.voices.get(loc.voice) else {
        return Vec::new();
    };
    // Tuplets that overlap the range go whole.
    let mut doomed: Vec<String> = Vec::new();
    for t in &content.tuplets {
        let (Some(a), Some(b)) = (
            events.iter().position(|e| e.id == t.from),
            events.iter().position(|e| e.id == t.to),
        ) else {
            continue;
        };
        let start = events[a].at;
        let end = events[b].at + events[b].dur;
        if start < to && end > from {
            doomed.extend(events[a..=b].iter().map(|e| e.id.clone()));
        }
    }
    let events = &mut content.voices[loc.voice];
    let mut trimmed = Vec::new();
    for e in events.iter_mut() {
        if doomed.contains(&e.id) {
            continue;
        }
        if e.grace.is_some() {
            if e.at >= from && e.at < to {
                doomed.push(e.id.clone());
            }
            continue;
        }
        let end = e.at + e.dur;
        if e.at >= from && e.at < to {
            doomed.push(e.id.clone());
        } else if e.at < from && end > from {
            // Runs into the range: shorten it to end at `from`.
            trimmed.push((e.id.clone(), e.at, from - e.at));
        }
    }
    events.retain(|e| !doomed.contains(&e.id));
    forget_events(section, &doomed);
    // A shortened note becomes a chain of tied plain values.
    for (id, at, len) in trimmed {
        rewrite_as_tied(section, loc, &id, at, len);
    }
    doomed
}

/// Rewrites event `id` to last `len` from `at`, as plain values tied
/// together and split at barlines.
fn rewrite_as_tied(section: &mut Section, loc: &Loc, id: &str, at: Fraction, len: Fraction) {
    let pieces = pieces(section, at, len);
    let mut next = next_event_number(section);
    let content = section.staves.get_mut(&loc.staff).expect("staff exists");
    let voice = &mut content.voices[loc.voice];
    let Some(i) = voice.iter().position(|e| e.id == id) else {
        return;
    };
    let original = voice.remove(i);
    let rest = original.notes.is_empty();
    let last_tie: Vec<bool> = original.notes.iter().map(|n| n.tie).collect();
    for (k, (p_at, p_dur)) in pieces.iter().enumerate() {
        // Rests left over are dropped: voice 1 fills its gaps with rests.
        if rest && k > 0 {
            break;
        }
        let mut e = original.clone();
        if k > 0 {
            e.id = format!("e{next}");
            next += 1;
            e.articulations.clear();
        }
        e.at = *p_at;
        e.dur = *p_dur;
        let last = k + 1 == pieces.len();
        for (n, note) in e.notes.iter_mut().enumerate() {
            note.tie = if last { last_tie[n] } else { true };
        }
        insert_sorted(voice, e);
    }
}

/// Splits `[at, at + len)` at barlines and into plain values.
fn pieces(section: &Section, at: Fraction, len: Fraction) -> Vec<(Fraction, Fraction)> {
    let end = at + len;
    let starts = bar_starts(section, end);
    let mut cuts: Vec<Fraction> = starts.into_iter().filter(|s| *s > at && *s < end).collect();
    cuts.push(end);
    let mut out = Vec::new();
    let mut cursor = at;
    for cut in cuts {
        for v in plain_values(cut - cursor) {
            out.push((cursor, v));
            cursor = cursor + v;
        }
    }
    out
}

/// Writes an event in overwrite mode. Returns its id and where it ends.
fn place(
    section: &mut Section,
    loc: &Loc,
    at: Fraction,
    dur: Fraction,
    pitches: Vec<Pitch>,
) -> (String, Fraction) {
    let end = at + dur;
    // Writing over an event of exactly this place and length keeps its id, so
    // lyrics, tuplets and lines stay attached (a note typed into a triplet).
    if let Some(content) = section.staves.get_mut(&loc.staff) {
        if let Some(voice) = content.voices.get_mut(loc.voice)
            && let Some(e) = voice
                .iter_mut()
                .find(|e| e.grace.is_none() && e.at == at && e.dur == dur)
        {
            set_pitches(e, pitches);
            return (e.id.clone(), end);
        }
        // Inside a tuplet, a note takes the place of the tuplet member that
        // starts there.
        let member = content.voices.get(loc.voice).and_then(|voice| {
            voice
                .iter()
                .find(|e| e.grace.is_none() && e.at == at)
                .filter(|e| tuplet_of(content, loc.voice, &e.id).is_some())
                .map(|e| (e.id.clone(), e.dur))
        });
        if let Some((id, member_dur)) = member {
            let voice = &mut content.voices[loc.voice];
            let e = voice.iter_mut().find(|e| e.id == id).expect("found");
            set_pitches(e, pitches);
            return (id, at + member_dur);
        }
    }
    clear_range(section, loc, at, end);
    let mut pieces = pieces(section, at, dur);
    // A double-dotted value typed inside one bar is written as typed.
    if is_double_dotted(dur) && bar_at(section, at).1 >= end {
        pieces = vec![(at, dur)];
    }
    let base = next_event_number(section);
    let content = section.staves.entry(loc.staff.clone()).or_default();
    ensure_voice(content, loc.voice);
    let voice = &mut content.voices[loc.voice];
    let mut first = None;
    let n = pieces.len();
    for (k, (p_at, p_dur)) in pieces.into_iter().enumerate() {
        let id = format!("e{}", base + k as u64);
        let mut e = rest_event(id.clone(), p_at, p_dur);
        set_pitches(&mut e, pitches.clone());
        if k + 1 < n {
            for note in &mut e.notes {
                note.tie = true;
            }
        }
        if pitches.is_empty() && k > 0 {
            // A long rest is written once; the layout fills the remainder.
            if loc.voice == 0 {
                break;
            }
        }
        insert_sorted(voice, e);
        first.get_or_insert(id);
    }
    (first.expect("at least one piece"), end)
}

/// What hangs on an event whose duration changes: [`place`] writes a new
/// event over it, and these carry its marks across.
struct Attached {
    event: Event,
    graces: Vec<Event>,
    lyrics: Vec<notare_model::Lyric>,
    texts: Vec<Text>,
    lines: Vec<Line>,
}

impl Attached {
    fn of(section: &Section, loc: &Loc, index: usize) -> Self {
        let voice = &section.staves[&loc.staff].voices[loc.voice];
        let event = voice[index].clone();
        let on = |id: &str| id == event.id;
        Attached {
            graces: voice[..index]
                .iter()
                .filter(|e| e.grace.is_some() && e.at == event.at)
                .cloned()
                .collect(),
            lyrics: section
                .lyrics
                .iter()
                .filter(|l| on(&l.event))
                .cloned()
                .collect(),
            texts: section
                .texts
                .iter()
                .filter(|t| t.event.as_deref().is_some_and(on))
                .cloned()
                .collect(),
            lines: section
                .lines
                .iter()
                .filter(|l| on(&l.from) || on(&l.to))
                .cloned()
                .collect(),
            event,
        }
    }

    /// Puts back what [`place`] dropped, on event `id`, which ends at `end`.
    fn restore(self, section: &mut Section, loc: &Loc, id: &str, end: Fraction) {
        let mut next = next_event_number(section);
        let voice = &mut section
            .staves
            .get_mut(&loc.staff)
            .expect("just written")
            .voices[loc.voice];
        // The last tied piece keeps the ties into the note after it.
        if let Some(last) = voice
            .iter_mut()
            .find(|e| e.grace.is_none() && e.at + e.dur == end)
        {
            for n in &mut last.notes {
                n.tie |= self.event.notes.iter().any(|o| o.tie && o.pitch == n.pitch);
            }
        }
        let Some(i) = voice.iter().position(|e| e.id == id) else {
            return;
        };
        let e = &mut voice[i];
        e.articulations = self.event.articulations;
        e.stem = self.event.stem;
        e.beam = self.event.beam;
        for n in &mut e.notes {
            if let Some(o) = self.event.notes.iter().find(|o| o.pitch == n.pitch) {
                n.accidental = o.accidental;
            }
        }
        let kept = |id: &str| voice.iter().any(|e| e.id == id);
        if !self.graces.iter().any(|g| kept(&g.id)) {
            for mut g in self.graces.into_iter().rev() {
                g.id = format!("e{next}");
                next += 1;
                voice.insert(i, g);
            }
        }
        let all: Vec<String> = section
            .staves
            .values()
            .flat_map(|c| c.voices.iter().flatten().map(|e| e.id.clone()))
            .collect();
        let old = &self.event.id;
        for mut l in self.lyrics {
            l.event = id.to_owned();
            if !section.lyrics.contains(&l) {
                section.lyrics.push(l);
            }
        }
        for mut t in self.texts {
            t.event = Some(id.to_owned());
            if !section.texts.iter().any(|x| x.id == t.id) {
                section.texts.push(t);
            }
        }
        for mut l in self.lines {
            for end in [&mut l.from, &mut l.to] {
                if end == old {
                    *end = id.to_owned();
                }
            }
            if all.contains(&l.from)
                && all.contains(&l.to)
                && !section.lines.iter().any(|x| x.id == l.id)
            {
                section.lines.push(l);
            }
        }
    }
}

fn set_pitches(e: &mut Event, mut pitches: Vec<Pitch>) {
    pitches.sort_by_key(|p| p.midi());
    pitches.dedup();
    e.notes = pitches.into_iter().map(note).collect();
    if e.notes.is_empty() {
        e.articulations.clear();
    }
}

/// Insert mode: moves everything at or after `at` to the right by `by`.
fn shift_after(section: &mut Section, at: Fraction, by: Fraction) {
    let shift = |x: &mut Fraction| {
        if *x >= at {
            *x = *x + by;
        }
    };
    for content in section.staves.values_mut() {
        for e in content.voices.iter_mut().flatten() {
            shift(&mut e.at);
        }
        for c in &mut content.clef_changes {
            shift(&mut c.at);
        }
    }
    for c in &mut section.chord_symbols {
        shift(&mut c.at);
    }
    for c in &mut section.key_changes {
        shift(&mut c.at);
    }
    for c in &mut section.time_changes {
        shift(&mut c.at);
    }
    for c in &mut section.tempo_changes {
        shift(&mut c.at);
    }
    for c in &mut section.barlines {
        shift(&mut c.at);
    }
    for c in &mut section.rehearsal_marks {
        shift(&mut c.at);
    }
    for t in &mut section.texts {
        if let Some(a) = &mut t.at {
            shift(a);
        }
    }
}

fn sort_lyrics(score: &mut Score, target: &LyricTarget) {
    let (section_id, lyrics) = match target {
        LyricTarget::Section(id) => {
            let s = score.sections.get_mut(id).expect("checked");
            let lyrics = std::mem::take(&mut s.lyrics);
            (id.clone(), lyrics)
        }
        LyricTarget::Entry(id) => {
            let e = score
                .arrangement
                .iter_mut()
                .find(|e| e.id == *id)
                .expect("checked");
            (e.section_id.clone(), e.lyrics.take().unwrap_or_default())
        }
    };
    let section = &score.sections[&section_id];
    let mut keyed: Vec<_> = lyrics
        .into_iter()
        .map(|l| {
            let key = find_event(section, &l.event)
                .map(|(staff, v, i)| {
                    let order = section.staves.get_index_of(&staff).unwrap_or(0);
                    (order, v, section.staves[&staff].voices[v][i].at)
                })
                .unwrap_or((usize::MAX, 0, Fraction::ZERO));
            (key, l)
        })
        .collect();
    keyed.sort_by_key(|a| a.0);
    let lyrics: Vec<Lyric> = keyed.into_iter().map(|(_, l)| l).collect();
    match target {
        LyricTarget::Section(id) => score.sections.get_mut(id).expect("checked").lyrics = lyrics,
        LyricTarget::Entry(id) => {
            score
                .arrangement
                .iter_mut()
                .find(|e| e.id == *id)
                .expect("checked")
                .lyrics = Some(lyrics);
        }
    }
}

// ---------------------------------------------------------------------------
// Lookups and ids

fn section_mut<'a>(score: &'a mut Score, id: &str) -> Result<&'a mut Section, EditError> {
    score
        .sections
        .get_mut(id)
        .ok_or_else(|| EditError::NoSection(id.to_owned()))
}

fn view_mut<'a>(score: &'a mut Score, id: &str) -> Result<&'a mut View, EditError> {
    score
        .views
        .iter_mut()
        .find(|v| v.id == id)
        .ok_or_else(|| EditError::NotFound(id.to_owned()))
}

fn event_mut<'a>(
    score: &'a mut Score,
    section: &str,
    event: &str,
) -> Result<&'a mut Event, EditError> {
    let s = section_mut(score, section)?;
    let (staff, v, i) = find_event(s, event).ok_or_else(|| EditError::NoEvent(event.into()))?;
    Ok(&mut s.staves.get_mut(&staff).expect("found").voices[v][i])
}

fn check_staff(score: &Score, staff: &str) -> Result<(), EditError> {
    if score
        .instruments
        .iter()
        .any(|i| i.staves.iter().any(|s| s.id == staff))
    {
        Ok(())
    } else {
        Err(EditError::NoStaff(staff.to_owned()))
    }
}

fn check_fifths(fifths: i8) -> Result<(), EditError> {
    if (-7..=7).contains(&fifths) {
        Ok(())
    } else {
        Err(EditError::Invalid("a key has at most 7 sharps or flats"))
    }
}

fn check_time(time: TimeSignature) -> Result<(), EditError> {
    if time.beats == 0
        || time.beats > 32
        || !time.beat_type.is_power_of_two()
        || time.beat_type > 64
    {
        Err(EditError::Invalid("not a time signature"))
    } else {
        Ok(())
    }
}

fn in_score_order(score: &Score, instruments: Vec<String>) -> Vec<String> {
    score
        .instruments
        .iter()
        .filter(|i| instruments.contains(&i.id))
        .map(|i| i.id.clone())
        .collect()
}

/// Lower-case letters and digits joined by hyphens.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.is_empty() { "x".into() } else { out }
}

fn staff_suffix(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("-{}", n + 1)
    }
}

/// True when an id is used in the score's shared id space (instruments,
/// staves, views) or in `also`.
fn id_taken(score: &Score, id: &str, also: &[String]) -> bool {
    score
        .instruments
        .iter()
        .any(|i| i.id == id || i.staves.iter().any(|s| s.id == id))
        || score.views.iter().any(|v| v.id == id)
        || also.iter().any(|a| a == id)
}

fn unique_id(score: &Score, base: &str, also: &[String]) -> String {
    if !id_taken(score, base, also) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !id_taken(score, id, also))
        .expect("some id is free")
}

fn unique_in<'a>(
    taken: impl Iterator<Item = &'a str> + Clone,
    prefix: &str,
    start: usize,
) -> String {
    (start..)
        .map(|n| format!("{prefix}{n}"))
        .find(|id| !taken.clone().any(|t| t == id))
        .expect("some id is free")
}

fn unique_section_id(score: &Score, name: &str) -> String {
    let base = format!("sec-{}", slug(name));
    if !score.sections.contains_key(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !score.sections.contains_key(id))
        .expect("some id is free")
}

fn new_entry(score: &Score, section: &str) -> ArrangementEntry {
    let id = unique_in(
        score.arrangement.iter().map(|e| e.id.as_str()),
        "a",
        score.arrangement.len() + 1,
    );
    ArrangementEntry {
        id,
        section_id: section.to_owned(),
        lyrics: None,
        extra: Default::default(),
    }
}

/// "Chorus" becomes "Chorus 2", "Chorus 2" becomes "Chorus 3", skipping names in use.
fn copy_name(score: &Score, name: &str) -> String {
    let stem = match name.rsplit_once(' ') {
        Some((stem, n)) if n.parse::<u32>().is_ok() => stem,
        _ => name,
    };
    (2..)
        .map(|n| format!("{stem} {n}"))
        .find(|candidate| !score.sections.values().any(|s| s.name == *candidate))
        .expect("some name is free")
}

/// An empty section with the key, time and tempo of `template`.
pub fn empty_section(name: &str, template: Option<&Section>) -> Section {
    let (key, time, tempo) = match template {
        Some(t) => {
            // The key and time in force at the end of the template.
            let key = t
                .key_changes
                .iter()
                .max_by_key(|c| c.at)
                .map_or(t.key.clone(), |c| c.key.clone());
            let time = t
                .time_changes
                .iter()
                .max_by_key(|c| c.at)
                .map_or(t.time, |c| c.time);
            (key, time, None)
        }
        None => (
            Key::default(),
            TimeSignature {
                beats: 4,
                beat_type: 4,
            },
            None,
        ),
    };
    Section {
        name: name.to_owned(),
        pickup: None,
        key,
        time,
        tempo,
        key_changes: Vec::new(),
        time_changes: Vec::new(),
        tempo_changes: Vec::new(),
        barlines: Vec::new(),
        rehearsal_marks: Vec::new(),
        texts: Vec::new(),
        hidden_instruments: Vec::new(),
        staves: Default::default(),
        chord_symbols: Vec::new(),
        lines: Vec::new(),
        lyrics: Vec::new(),
        ending_of: None,
        ending_number: None,
        extra: Default::default(),
    }
}

// ---------------------------------------------------------------------------
// Chord Symbols

/// Reads a Chord Symbol as typed: `C`, `Am7`, `F/A`, `Bbmaj7`, `G7(b9)`,
/// `Dsus4`, `E°7`, `Cm7b5`. The root and the bass can be typed in lower case
/// (`gm`, `bb`, `c#m7/g#`). Returns `None` if the root is not a note name.
pub fn parse_chord(text: &str) -> Option<ChordSymbol> {
    let text = text.trim();
    let (main, bass) = match text.split_once('/') {
        Some((m, b)) => (m, Some(b.trim())),
        None => (text, None),
    };
    let (root, rest) = note_name(main)?;
    let bass = match bass {
        Some(b) => Some(note_name(b).filter(|(_, after)| after.is_empty())?.0),
        None => None,
    };
    // Qualities stored as the layout spells them (see notare-layout's smufl).
    const QUALITIES: [(&str, &str); 14] = [
        ("m7b5", "halfDim7"),
        ("ø7", "halfDim7"),
        ("ø", "halfDim7"),
        ("°7", "dim7"),
        ("dim7", "dim7"),
        ("dim", "dim"),
        ("°", "dim"),
        ("maj7", "maj7"),
        ("maj9", "maj9"),
        ("m7", "min7"),
        ("min7", "min7"),
        ("aug", "aug"),
        ("+", "aug"),
        ("7", "7"),
    ];
    let (quality, ext) = if let Some((q, stored)) = QUALITIES
        .iter()
        .find(|(q, _)| rest.starts_with(q))
        .filter(|(q, _)| !(*q == "m7" && rest.starts_with("maj")))
    {
        (stored.to_string(), &rest[q.len()..])
    } else if let Some(r) = rest.strip_prefix("min") {
        ("min".into(), r)
    } else if rest.starts_with('m') && !rest.starts_with("maj") {
        ("min".into(), &rest[1..])
    } else if let Some(r) = rest.strip_prefix("maj") {
        ("maj".into(), r)
    } else if rest.is_empty() {
        ("maj".into(), rest)
    } else {
        // `6`, `9`, `sus4`, `13`, `add9`: the number or word is the quality.
        let end = rest.find('(').unwrap_or(rest.len());
        (rest[..end].to_owned(), &rest[end..])
    };
    let extensions: Vec<String> = ext
        .trim_matches(|c| c == '(' || c == ')')
        .split([',', ' ', '(', ')'])
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some(ChordSymbol {
        at: Fraction::ZERO,
        root,
        quality,
        extensions,
        bass,
        offset: None,
        extra: Default::default(),
    })
}

/// Takes a note name off the start of a text: its letter, in either case, and
/// any flats and sharps. So `bb` is B flat, and `b` alone is B.
fn note_name(text: &str) -> Option<(String, &str)> {
    let letter = text.chars().next()?.to_ascii_uppercase();
    if !('A'..='G').contains(&letter) {
        return None;
    }
    let after = text[1..].trim_start_matches(['b', '#']);
    let accidentals = &text[1..text.len() - after.len()];
    Some((format!("{letter}{accidentals}"), after))
}

/// Writes a Chord Symbol back as text for editing (`Am7/G`).
pub fn chord_text(chord: &ChordSymbol) -> String {
    let quality = match chord.quality.as_str() {
        "maj" => "",
        "min" => "m",
        "min7" => "m7",
        "halfDim7" => "m7b5",
        "dim" => "dim",
        "dim7" => "dim7",
        other => other,
    };
    let mut out = format!("{}{}", chord.root, quality);
    if !chord.extensions.is_empty() {
        out.push('(');
        out.push_str(&chord.extensions.join(","));
        out.push(')');
    }
    if let Some(bass) = &chord.bass {
        out.push('/');
        out.push_str(bass);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use notare_model::Step;

    fn morning_song() -> Score {
        notare_model::load_str(include_str!("../../../fixtures/morning-song.notare.json"))
            .unwrap()
            .score
    }

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    fn p(step: Step, octave: i8) -> Pitch {
        Pitch {
            step,
            alter: 0,
            octave,
        }
    }

    fn voice<'a>(score: &'a Score, section: &str, staff: &str, v: usize) -> &'a [Event] {
        &score.sections[section].staves[staff].voices[v]
    }

    fn loc(section: &str, staff: &str) -> Loc {
        Loc {
            section: section.into(),
            staff: staff.into(),
            voice: 0,
        }
    }

    fn assert_valid(score: &Score) {
        let issues = notare_model::validate(score);
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn undo_and_redo_restore_the_score() {
        let original = morning_song();
        let mut doc = Document::new(original.clone());
        doc.apply(Command::RenameSection {
            section: "sec-verse".into(),
            name: "Verse 1".into(),
        })
        .unwrap();
        assert!(doc.is_dirty());
        assert_eq!(doc.undo_label(), Some("Rename section"));
        assert_eq!(doc.undo(), Some("Rename section"));
        assert_eq!(doc.score(), &original);
        doc.redo();
        assert_eq!(doc.score().sections["sec-verse"].name, "Verse 1");
        doc.mark_saved();
        assert!(!doc.is_dirty());
    }

    #[test]
    fn failed_commands_change_nothing() {
        let mut doc = Document::new(morning_song());
        let err = doc
            .apply(Command::SetKey {
                section: "sec-verse".into(),
                fifths: 9,
            })
            .unwrap_err();
        assert!(matches!(err, EditError::Invalid(_)));
        assert_eq!(doc.undo_label(), None);
        assert_eq!(doc.revision(), 0);
    }

    #[test]
    fn overwrite_replaces_and_splits_at_barlines() {
        let mut score = morning_song();
        // A half note on beat 4 of the first full bar (bar 1 runs 1/4..5/4).
        let out = apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc("sec-verse", "s-voice"),
                at: f(1, 1),
                dur: f(1, 2),
                pitches: vec![p(Step::C, 5)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        assert_eq!(out.next_at, Some(f(3, 2)));
        let v = voice(&score, "sec-verse", "s-voice", 0);
        let new: Vec<_> = v
            .iter()
            .filter(|e| e.at >= f(1, 1) && e.at < f(3, 2))
            .collect();
        assert_eq!(new.len(), 2, "{new:?}");
        assert_eq!(new[0].dur, f(1, 4));
        assert!(new[0].notes[0].tie);
        assert_eq!(new[1].at, f(5, 4));
        assert!(!new[1].notes[0].tie);
        // The triplet at 5/4 was overwritten whole, with its slur and lyrics.
        assert!(
            score.sections["sec-verse"].staves["s-voice"]
                .tuplets
                .is_empty()
        );
        assert!(score.sections["sec-verse"].lines.is_empty());
        assert!(!v.iter().any(|e| e.id == "e5"));
        assert_valid(&score);
    }

    #[test]
    fn overwrite_shortens_the_note_before() {
        let mut score = morning_song();
        // e2 is a half note at 1/4; write a quarter at 2/4.
        apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc("sec-verse", "s-voice"),
                at: f(1, 2),
                dur: f(1, 4),
                pitches: vec![p(Step::D, 5)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        let v = voice(&score, "sec-verse", "s-voice", 0);
        let e2 = v.iter().find(|e| e.id == "e2").unwrap();
        assert_eq!(e2.dur, f(1, 4));
        assert_valid(&score);
    }

    #[test]
    fn same_place_and_length_keeps_the_id_and_lyric() {
        let mut score = morning_song();
        let out = apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc("sec-verse", "s-voice"),
                at: f(1, 4),
                dur: f(1, 2),
                pitches: vec![p(Step::E, 4)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        assert_eq!(out.event.unwrap().1, "e2");
        assert!(
            score.sections["sec-verse"]
                .lyrics
                .iter()
                .any(|l| l.event == "e2")
        );
    }

    #[test]
    fn insert_pushes_later_music() {
        let mut score = morning_song();
        let before = voice(&score, "sec-verse", "s-voice", 0).len();
        apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc("sec-verse", "s-voice"),
                at: f(1, 4),
                dur: f(1, 4),
                pitches: vec![p(Step::A, 4)],
                mode: EntryMode::Insert,
            },
        )
        .unwrap();
        let v = voice(&score, "sec-verse", "s-voice", 0);
        assert_eq!(v.len(), before + 1);
        assert_eq!(v.iter().find(|e| e.id == "e2").unwrap().at, f(1, 2));
        let chords = &score.sections["sec-verse"].chord_symbols;
        assert_eq!(chords[0].at, f(1, 2));
        assert_valid(&score);
    }

    #[test]
    fn tuplets_fill_with_rests_then_take_notes() {
        let mut score = morning_song();
        let l = loc("sec-chorus", "s-voice");
        apply(
            &mut score,
            Command::PlaceTuplet {
                loc: l.clone(),
                at: f(0, 1),
                unit: f(1, 8),
                ratio: [3, 2],
            },
        )
        .unwrap();
        let out = apply(
            &mut score,
            Command::PlaceEvent {
                loc: l.clone(),
                at: f(1, 12),
                dur: f(1, 12),
                pitches: vec![p(Step::G, 4)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        assert_eq!(out.next_at, Some(f(1, 6)));
        let content = &score.sections["sec-chorus"].staves["s-voice"];
        assert_eq!(content.tuplets.len(), 1);
        assert_valid(&score);
    }

    #[test]
    fn voices_and_grace_notes() {
        let mut score = morning_song();
        let out = apply(
            &mut score,
            Command::PlaceEvent {
                loc: Loc {
                    voice: 1,
                    ..loc("sec-chorus", "s-voice")
                },
                at: Fraction::ZERO,
                dur: f(1, 2),
                pitches: vec![p(Step::C, 4)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        let (_, id) = out.event.unwrap();
        apply(
            &mut score,
            Command::AddGrace {
                section: "sec-chorus".into(),
                event: id.clone(),
                pitch: p(Step::D, 4),
                dur: f(1, 8),
                kind: Grace::Acciaccatura,
            },
        )
        .unwrap();
        let v = voice(&score, "sec-chorus", "s-voice", 1);
        assert_eq!(v.len(), 2);
        assert!(v[0].grace.is_some());
        assert_eq!(v[1].id, id);
        assert_valid(&score);
    }

    #[test]
    fn delete_in_voice_one_leaves_a_gap() {
        let mut score = morning_song();
        apply(
            &mut score,
            Command::DeleteEvent {
                section: "sec-verse".into(),
                event: "e3".into(),
            },
        )
        .unwrap();
        let s = &score.sections["sec-verse"];
        assert!(find_event(s, "e3").is_none());
        assert!(!s.lyrics.iter().any(|l| l.event == "e3"));
        // A tuplet member becomes a rest so the tuplet stays whole.
        apply(
            &mut score,
            Command::DeleteEvent {
                section: "sec-verse".into(),
                event: "e6".into(),
            },
        )
        .unwrap();
        let s = &score.sections["sec-verse"];
        let (staff, v, i) = find_event(s, "e6").unwrap();
        assert!(s.staves[&staff].voices[v][i].is_rest());
        assert_valid(&score);
    }

    #[test]
    fn sections_linked_repeats_and_endings() {
        let mut score = morning_song();
        let out = apply(
            &mut score,
            Command::AddSection {
                name: "Bridge".into(),
                after: Some(1),
            },
        )
        .unwrap();
        let id = out.section.unwrap();
        assert_eq!(score.arrangement[2].section_id, id);
        // The new section takes its key from the chorus before it.
        assert_eq!(
            score.sections[&id].key.fifths,
            score.sections["sec-chorus"].key.fifths
        );

        apply(&mut score, Command::LinkedRepeat { index: 2 }).unwrap();
        assert_eq!(score.arrangement[3].section_id, id);

        // Typing lyrics on the repeat makes its own lyric line.
        apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc(&id, "s-voice"),
                at: Fraction::ZERO,
                dur: f(1, 4),
                pitches: vec![p(Step::F, 4)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        let entry_id = score.arrangement[3].id.clone();
        apply(
            &mut score,
            Command::SetLyric {
                target: LyricTarget::Entry(entry_id),
                event: "e1".into(),
                text: Some("Two".into()),
                syllabic: None,
                extend: false,
            },
        )
        .unwrap();
        assert!(score.sections[&id].lyrics.is_empty());
        assert_eq!(score.arrangement[3].lyrics.as_ref().unwrap()[0].text, "Two");

        apply(&mut score, Command::MakeIndependent { index: 3 }).unwrap();
        let independent = &score.arrangement[3];
        assert_ne!(independent.section_id, id);
        assert!(independent.lyrics.is_none());
        assert_eq!(score.sections[&independent.section_id].name, "Bridge 2");
        assert_eq!(
            score.sections[&independent.section_id].lyrics[0].text,
            "Two"
        );

        // Endings come two at a time: Verse, Ending 1, Verse (linked),
        // Ending 2.
        let mut score = morning_song();
        score.arrangement.truncate(2);
        let out = apply(
            &mut score,
            Command::AddAlternateEnding {
                section: "sec-verse".into(),
            },
        )
        .unwrap();
        assert_eq!(out.section.as_deref(), Some("sec-verse-end1"));
        let ids: Vec<_> = score
            .arrangement
            .iter()
            .map(|e| e.section_id.as_str())
            .collect();
        assert_eq!(
            ids,
            [
                "sec-verse",
                "sec-verse-end1",
                "sec-verse",
                "sec-verse-end2",
                "sec-chorus"
            ]
        );
        assert_eq!(score.sections["sec-verse-end2"].ending_number, Some(2));
        assert_valid(&score);

        // Deleting the last entry of a section deletes the section.
        let n = score.arrangement.len();
        apply(&mut score, Command::RemoveEntry { index: n - 1 }).unwrap();
        assert!(!score.sections.contains_key("sec-chorus"));
        assert_valid(&score);
    }

    #[test]
    fn duplicate_and_transpose() {
        let mut score = morning_song();
        let out = apply(&mut score, Command::Duplicate { index: 1 }).unwrap();
        let id = out.section.unwrap();
        assert_eq!(score.sections[&id].name, "Chorus 2");
        apply(
            &mut score,
            Command::TransposeSection {
                section: id.clone(),
                semitones: 1,
                flip: false,
            },
        )
        .unwrap();
        assert_ne!(
            score.sections[&id].key.fifths,
            score.sections["sec-chorus"].key.fifths
        );
        assert_valid(&score);
    }

    #[test]
    fn views_and_instruments() {
        let mut score = morning_song();
        let trumpet = score.instruments[1].id.clone();
        let out = apply(
            &mut score,
            Command::AddView {
                name: "Horns".into(),
                instruments: vec![trumpet],
            },
        )
        .unwrap();
        let view = out.id.unwrap();
        assert!(score.views.iter().any(|v| v.id == view));
        let inst = crate::templates::instrument("Alto").unwrap();
        let out = apply(&mut score, Command::AddInstrument { instrument: inst }).unwrap();
        let alto = out.id.unwrap();
        assert_eq!(score.instruments.last().unwrap().id, alto);
        apply(&mut score, Command::RemoveInstrument { id: alto }).unwrap();
        assert_valid(&score);
    }

    #[test]
    fn chord_symbols_round_trip() {
        for text in [
            "C", "Am7", "F/A", "Bbmaj7", "G7(b9)", "Dsus4", "Cm7b5", "Ebdim7", "A6",
        ] {
            let chord = parse_chord(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(chord_text(&chord), text);
        }
        assert_eq!(parse_chord("Am7").unwrap().quality, "min7");
        assert_eq!(parse_chord("F/A").unwrap().bass.as_deref(), Some("A"));
        assert!(parse_chord("H7").is_none());
        for (typed, means) in [
            ("f", "F"),
            ("gm", "Gm"),
            ("b", "B"),
            ("bb", "Bb"),
            ("bm", "Bm"),
            ("bbm7", "Bbm7"),
            ("c#m7", "C#m7"),
            ("ebmaj7", "Ebmaj7"),
            ("dsus4", "Dsus4"),
            ("am7b5", "Am7b5"),
            ("g7(b9)", "G7(b9)"),
            ("f/a", "F/A"),
            ("eb/bb", "Eb/Bb"),
        ] {
            let chord = parse_chord(typed).unwrap_or_else(|| panic!("{typed}"));
            assert_eq!(chord, parse_chord(means).unwrap(), "{typed}");
            assert_eq!(chord_text(&chord), means);
        }
        for wrong in ["", "h", "/a", "c/", "c/h", "c/am", "é"] {
            assert!(parse_chord(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn plain_values_split() {
        assert_eq!(plain_values(f(5, 8)), vec![f(1, 2), f(1, 8)]);
        assert_eq!(plain_values(f(3, 4)), vec![f(3, 4)]);
        assert!(is_plain(f(3, 8)));
        assert!(!is_plain(f(5, 8)));
    }

    #[test]
    fn a_new_section_has_four_empty_bars() {
        let score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
        let id = &score.arrangement[0].section_id;
        let bars = bars::section_bars(&score.sections[id]);
        assert_eq!(bars.len(), NEW_SECTION_BARS);
        assert!(bars.iter().all(|b| !b.is_short()));
        assert_valid(&score);
    }

    #[test]
    fn a_pickup_keeps_four_empty_bars_after_it() {
        let score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
        let id = score.arrangement[0].section_id.clone();
        let mut doc = Document::new(score);
        doc.apply(Command::SetPickup {
            section: id.clone(),
            pickup: Some(f(1, 4)),
        })
        .unwrap();
        let bars = bars::section_bars(&doc.score().sections[&id]);
        assert_eq!(bars.len(), NEW_SECTION_BARS + 1);
        assert!(bars[0].pickup && bars[0].length == f(1, 4));
        assert!(bars[1..].iter().all(|b| !b.is_short()));
    }

    #[test]
    fn the_last_bar_stays_full_unless_short_bars_are_allowed() {
        let mut score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
        let id = score.arrangement[0].section_id.clone();
        score.sections.get_mut(&id).unwrap().staves.clear();
        let place = |id: &str| Command::PlaceEvent {
            loc: loc(id, "s-voice"),
            at: f(0, 1),
            dur: f(1, 4),
            pitches: vec![p(Step::C, 5)],
            mode: EntryMode::Overwrite,
        };
        let mut doc = Document::new(score.clone());
        doc.apply(place(&id)).unwrap();
        let s = &doc.score().sections[&id];
        let bars = bars::section_bars(s);
        assert_eq!(bars.len(), 1);
        assert!(!bars[0].is_short(), "beats 2 to 4 are rests");
        assert_eq!(voice(doc.score(), &id, "s-voice", 0)[1].dur, f(3, 4));
        doc.undo();
        assert!(doc.score().sections[&id].staves.is_empty());

        let mut doc = Document::new(score);
        doc.short_last_bars = true;
        doc.apply(place(&id)).unwrap();
        let bars = bars::section_bars(&doc.score().sections[&id]);
        assert!(bars[0].is_short());
    }

    #[test]
    fn a_blank_score_gets_four_bars_with_its_first_instrument() {
        use crate::templates::{Template, instrument, new_score};
        let mut score = new_score(Template::Blank, "T");
        let id = score.arrangement[0].section_id.clone();
        assert_eq!(bars::section_bars(&score.sections[&id]).len(), 1);
        apply(
            &mut score,
            Command::AddInstrument {
                instrument: instrument("Piano").unwrap(),
            },
        )
        .unwrap();
        assert_eq!(
            bars::section_bars(&score.sections[&id]).len(),
            NEW_SECTION_BARS
        );
        assert_valid(&score);
    }

    #[test]
    fn the_last_bars_become_alternate_endings() {
        let mut score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
        let id = score.arrangement[0].section_id.clone();
        // Four bars of whole notes.
        for bar in 0..4 {
            apply(
                &mut score,
                Command::PlaceEvent {
                    loc: loc(&id, "s-voice"),
                    at: f(bar, 1),
                    dur: f(1, 1),
                    pitches: vec![p(Step::C, 5)],
                    mode: EntryMode::Overwrite,
                },
            )
            .unwrap();
        }
        let out = apply(
            &mut score,
            Command::EndingsFromBars {
                section: id.clone(),
                from: f(3, 1),
                count: 2,
            },
        )
        .unwrap();
        assert_valid(&score);
        assert_eq!(bars::section_bars(&score.sections[&id]).len(), 3);
        let endings: Vec<_> = score
            .sections
            .iter()
            .filter(|(_, s)| s.ending_of.as_deref() == Some(id.as_str()))
            .collect();
        assert_eq!(endings.len(), 2);
        for (_, e) in &endings {
            let v = &e.staves["s-voice"].voices[0];
            assert_eq!(v.len(), 1);
            assert_eq!((v[0].at, v[0].dur, v[0].notes.len()), (f(0, 1), f(1, 1), 1));
        }
        let order: Vec<_> = score
            .arrangement
            .iter()
            .map(|e| score.sections[&e.section_id].ending_number)
            .collect();
        assert_eq!(order, [None, Some(1), None, Some(2)]);
        assert!(out.section.is_some());
        // Not twice, and never the whole section.
        assert!(
            apply(
                &mut score,
                Command::EndingsFromBars {
                    section: id.clone(),
                    from: f(2, 1),
                    count: 1,
                },
            )
            .is_err()
        );
    }

    #[test]
    fn duplicating_endings_and_sections_with_endings() {
        let mut score = crate::templates::new_score(crate::templates::Template::LeadSheet, "T");
        let id = score.arrangement[0].section_id.clone();
        for bar in 0..4 {
            apply(
                &mut score,
                Command::PlaceEvent {
                    loc: loc(&id, "s-voice"),
                    at: f(bar, 1),
                    dur: f(1, 1),
                    pitches: vec![p(Step::C, 5)],
                    mode: EntryMode::Overwrite,
                },
            )
            .unwrap();
        }
        apply(
            &mut score,
            Command::EndingsFromBars {
                section: id.clone(),
                from: f(3, 1),
                count: 2,
            },
        )
        .unwrap();
        let numbers = |score: &Score| -> Vec<(String, Option<u32>)> {
            score
                .arrangement
                .iter()
                .map(|e| {
                    let s = &score.sections[&e.section_id];
                    (
                        s.ending_of.clone().unwrap_or(e.section_id.clone()),
                        s.ending_number,
                    )
                })
                .collect()
        };
        // Duplicating Ending 1 adds Ending 3 to the same section.
        apply(&mut score, Command::Duplicate { index: 1 }).unwrap();
        assert_valid(&score);
        let order = numbers(&score);
        assert_eq!(order.len(), 6);
        assert!(order.iter().all(|(s, _)| *s == id));
        assert_eq!(order[5].1, Some(3));
        assert_eq!(endings_of(&score, &id).len(), 3);
        // Duplicating the section copies it with its three endings, after
        // the last one.
        let out = apply(&mut score, Command::Duplicate { index: 0 }).unwrap();
        assert_valid(&score);
        let copy = out.section.unwrap();
        assert_ne!(copy, id);
        assert_eq!(out.entry, Some(6));
        let endings = endings_of(&score, &copy);
        assert_eq!(endings.len(), 3);
        for e in &endings {
            assert_eq!(
                score.sections[e].staves["s-voice"].voices[0][0].notes.len(),
                1
            );
        }
        let order = numbers(&score);
        assert_eq!(order.len(), 12);
        assert!(order[6..].iter().all(|(s, _)| *s == copy));
    }

    #[test]
    fn endings_come_in_twos_and_go_in_twos() {
        let mut score = morning_song();
        score.arrangement.truncate(2);
        let add = |score: &mut Score| {
            apply(
                score,
                Command::AddAlternateEnding {
                    section: "sec-verse".into(),
                },
            )
            .unwrap()
        };
        add(&mut score);
        add(&mut score);
        assert_eq!(endings_of(&score, "sec-verse").len(), 3);
        let ids = |score: &Score| -> Vec<String> {
            score
                .arrangement
                .iter()
                .map(|e| e.section_id.clone())
                .collect()
        };
        // Deleting the middle ending renumbers the last one.
        apply(
            &mut score,
            Command::DeleteEnding {
                section: "sec-verse-end2".into(),
                merge_last: true,
            },
        )
        .unwrap();
        assert_eq!(
            ids(&score),
            [
                "sec-verse",
                "sec-verse-end1",
                "sec-verse",
                "sec-verse-end3",
                "sec-chorus"
            ]
        );
        assert_eq!(score.sections["sec-verse-end3"].ending_number, Some(2));
        assert_eq!(score.sections["sec-verse-end3"].name, "Ending 2");
        assert_valid(&score);
        // Put music in Ending 1, then delete Ending 2: Ending 1 merges onto
        // the end of the verse.
        let verse_end = passage::next_bar_start(&score.sections["sec-verse"]);
        apply(
            &mut score,
            Command::PlaceEvent {
                loc: loc("sec-verse-end1", "s-voice"),
                at: f(0, 1),
                dur: f(1, 1),
                pitches: vec![p(Step::G, 4)],
                mode: EntryMode::Overwrite,
            },
        )
        .unwrap();
        let mut merged = score.clone();
        apply(
            &mut merged,
            Command::DeleteEnding {
                section: "sec-verse-end3".into(),
                merge_last: true,
            },
        )
        .unwrap();
        assert_eq!(ids(&merged), ["sec-verse", "sec-chorus"]);
        assert!(endings_of(&merged, "sec-verse").is_empty());
        let last = voice(&merged, "sec-verse", "s-voice", 0).last().unwrap();
        assert_eq!((last.at, last.notes.len()), (verse_end, 1));
        assert_valid(&merged);
        // Or both go.
        apply(
            &mut score,
            Command::DeleteEnding {
                section: "sec-verse-end3".into(),
                merge_last: false,
            },
        )
        .unwrap();
        assert_eq!(ids(&score), ["sec-verse", "sec-chorus"]);
        assert!(endings_of(&score, "sec-verse").is_empty());
        assert_valid(&score);
    }
}
