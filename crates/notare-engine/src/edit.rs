//! Editing commands with undo and redo.
//!
//! Every way of editing (the key maps, the mouse, the panels) goes through
//! [`Command`], applied to a [`Document`]. A command either changes the score
//! and is recorded for undo, or fails with an [`EditError`] and changes
//! nothing.
//!
//! To add a command: add it to [`Command`] and its label (`command.rs`), write
//! its function in the file for its area, and call that from [`apply`]. The
//! test in `tests/commands.rs` then asks for an example of it.
//!
//! | File | What is in it |
//! | --- | --- |
//! | `command.rs`, `document.rs` | The commands, and undo and redo |
//! | `score.rs`, `sections.rs`, `endings.rs` | Instruments, views, sections and the arrangement |
//! | `instruments.rs` | A player who changes instrument |
//! | `notes.rs`, `time.rs` | Notes and rests, and moving them in time |
//! | `fretted.rs` | Frets, tunings and tab staves |
//! | `stretches.rs`, `passage.rs` | Bars and passages |
//! | `markings.rs`, `chords.rs` | Everything written around the notes |
//! | `place.rs`, `lookup.rs`, `tidy.rs` | What the commands share |

use notare_model::{Fraction, Score};

mod chords;
mod command;
mod cues;
mod diagrams;
mod document;
mod drums;
mod endings;
mod fretted;
mod instruments;
mod lookup;
mod markings;
mod notes;
mod passage;
mod place;
mod score;
mod sections;
mod stretches;
#[cfg(test)]
mod tests;
mod tidy;
mod time;

pub use chords::{chord_text, parse_chord};
pub use command::{
    Command, EntryMode, InfoField, InsertScope, Loc, LyricTarget, NoteChange, Passage,
};
pub use document::{Document, UNDO_LIMIT};
pub use drums::{DRUM_POSITIONS, drums_in_use};
pub(crate) use fretted::tuning_in;
pub use fretted::{TabView, fret_pitch, tuning_of};
pub use instruments::can_change;
pub use lookup::{find_event, section_label, slug};
pub use passage::tie_below;
pub use place::{bar_at, bar_starts, fill_last_bar, is_plain, tied_chain};
pub use sections::empty_section;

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

/// Applies a command to a score directly, without undo.
pub fn apply(score: &mut Score, command: Command) -> Result<Outcome, EditError> {
    let outcome = run(score, command)?;
    tidy::tidy(score);
    Ok(outcome)
}

#[expect(clippy::too_many_lines, reason = "one line per command")]
fn run(score: &mut Score, command: Command) -> Result<Outcome, EditError> {
    use Command::*;
    match command {
        SetInfo { field, value } => score::set_info(score, field, value),
        AddInstrument { instrument } => score::add_instrument(score, instrument),
        RemoveInstrument { id } => score::remove_instrument(score, id),
        MoveInstrument { from, to } => score::move_instrument(score, from, to),
        ChangeInstrument {
            section,
            player,
            at,
            until,
            to,
        } => instruments::change_instrument(score, section, player, at, until, to),
        RenameInstrument {
            id,
            name,
            short_name,
        } => score::rename_instrument(score, id, name, short_name),
        AddSection { name, after } => sections::add_section(score, name, after),
        RenameSection { section, name } => sections::rename_section(score, section, name),
        SetPickup { section, pickup } => sections::set_pickup(score, section, pickup),
        SetKey { section, key } => sections::set_key(score, section, key),
        SetTime { section, time } => sections::set_time(score, section, time),
        SetTempo { section, tempo } => sections::set_tempo(score, section, tempo),
        SetKeyChange { section, at, key } => markings::set_key_change(score, section, at, key),
        SetTimeChange { section, at, time } => markings::set_time_change(score, section, at, time),
        TransposeSection {
            section,
            semitones,
            flip,
        } => sections::transpose_section(score, section, semitones, flip),
        SetHiddenInstruments {
            section,
            instruments,
        } => sections::set_hidden_instruments(score, section, instruments),
        MoveEntry { from, to } => sections::move_entry(score, from, to),
        RemoveEntry { index } => sections::remove_entry(score, index),
        LinkedRepeat { index } => sections::linked_repeat(score, index),
        Duplicate { index } => sections::duplicate(score, index),
        MakeIndependent { index } => sections::make_independent(score, index),
        AddAlternateEnding { section } => endings::add_alternate_ending(score, section),
        DeleteEnding {
            section,
            merge_last,
        } => endings::delete_ending(score, &section, merge_last),
        EndingsFromBars {
            section,
            from,
            count,
        } => endings::endings_from_bars(score, section, from, count),
        AddView { name, instruments } => score::add_view(score, name, instruments),
        RenameView { id, name } => score::rename_view(score, id, name),
        SetViewInstruments { id, instruments } => {
            score::set_view_instruments(score, id, instruments)
        }
        RemoveView { id } => score::remove_view(score, id),
        PlaceEvent {
            loc,
            at,
            dur,
            pitches,
            mode,
        } => notes::place_event(score, loc, at, dur, pitches, mode),
        InsertEvent {
            loc,
            at,
            dur,
            pitches,
            scope,
            until,
        } => notes::insert_event(score, loc, at, dur, pitches, scope, until),
        PlaceTuplet {
            loc,
            at,
            unit,
            ratio,
        } => notes::place_tuplet(score, loc, at, unit, ratio),
        AddPitch {
            section,
            event,
            pitch,
        } => notes::add_pitch(score, section, event, pitch),
        SetPitch {
            section,
            event,
            note,
            pitch,
        } => notes::set_pitch(score, section, event, note, pitch),
        SetPitches {
            section,
            event,
            pitches,
        } => notes::set_pitches(score, section, event, pitches),
        SetAccidental {
            section,
            event,
            note,
            display,
        } => notes::set_accidental(score, section, event, note, display),
        RemovePitch {
            section,
            event,
            note,
        } => notes::remove_pitch(score, section, event, note),
        DeleteEvent { section, event } => notes::delete_event(score, section, event),
        SetDuration {
            section,
            event,
            dur,
        } => notes::set_duration(score, section, event, dur),
        ToggleTie { section, event } => notes::toggle_tie(score, section, event),
        ToggleArticulation {
            section,
            event,
            articulation,
        } => notes::toggle_articulation(score, section, event, articulation),
        SetNote {
            section,
            event,
            note,
            change,
        } => notes::set_note(score, section, event, note, change),
        SetFret {
            section,
            events,
            string,
            fret,
        } => fretted::set_fret(score, section, events, string, fret),
        SetTabView { instrument, view } => fretted::set_tab_view(score, &instrument, view),
        SetChordDiagrams { instrument, on } => diagrams::set_chord_diagrams(score, &instrument, on),
        SetChordDiagram {
            section,
            at,
            instrument,
            shape,
            everywhere,
        } => diagrams::set_chord_diagram(score, &section, at, &instrument, shape, everywhere),
        SetTuning { instrument, tuning } => fretted::set_tuning(score, &instrument, &tuning),
        SetTremolo {
            section,
            events,
            tremolo,
        } => notes::set_tremolo(score, section, events, tremolo),
        SetArpeggio {
            section,
            events,
            kind,
            to_staff,
        } => notes::set_arpeggio(score, section, events, kind, to_staff),
        PlaceDrums {
            loc,
            at,
            dur,
            drums,
            mode,
        } => drums::place_drums(score, loc, at, dur, &drums, mode),
        AddDrum {
            section,
            events,
            drum,
        } => drums::add_drum(score, section, events, &drum),
        SetDrum {
            section,
            event,
            note,
            drum,
        } => drums::set_drum(score, section, event, note, &drum),
        SetDrumMap { staff, drums } => drums::set_drum_map(score, &staff, drums),
        AddGrace {
            section,
            event,
            note,
            dur,
            kind,
        } => notes::add_grace(score, section, event, note, dur, kind),
        SetChordSymbol { section, at, chord } => {
            markings::set_chord_symbol(score, section, at, chord)
        }
        SetLyric {
            target,
            event,
            text,
            syllabic,
            extend,
        } => markings::set_lyric(score, target, event, text, syllabic, extend),
        SetRehearsalMark { section, at, text } => {
            markings::set_rehearsal_mark(score, section, at, text)
        }
        AddText {
            section,
            event,
            kind,
            text,
        } => markings::add_text(score, section, event, kind, text),
        RemoveText { section, id } => markings::remove_text(score, section, id),
        AddLine {
            section,
            kind,
            from,
            to,
        } => markings::add_line(score, section, kind, from, to),
        RemoveLine { section, id } => markings::remove_line(score, section, id),
        SetLineEnd { section, id, to } => markings::set_line_end(score, section, id, to),
        SetClefChange {
            section,
            staff,
            at,
            clef,
        } => markings::set_clef_change(score, section, staff, at, clef),
        AddCue {
            section,
            staff,
            from,
            at,
            dur,
        } => cues::add_cue(score, section, staff, from, at, dur),
        SetCueRange {
            section,
            staff,
            id,
            at,
            dur,
        } => cues::set_cue_range(score, section, staff, id, at, dur),
        RemoveCue { section, staff, id } => cues::remove_cue(score, section, staff, id),
        AddBar { section, staff } => stretches::add_bar(score, section, staff),
        InsertBar { section, at } => stretches::insert_bar(score, section, at),
        InsertIrregularBar {
            section,
            staff,
            at,
            length,
        } => stretches::insert_irregular_bar(score, section, staff, at, length),
        DeleteBars { section, from, to } => stretches::delete_bars(score, section, from, to),
        Flip {
            section,
            events,
            lines,
        } => stretches::flip(score, section, events, lines),
        SetStem {
            section,
            events,
            stem,
        } => notes::set_stem(score, section, events, stem),
        SetBeam {
            section,
            events,
            beam,
        } => notes::set_beam(score, section, events, beam),
        SwapVoices {
            section,
            staff,
            from,
            to,
        } => stretches::swap_voices(score, section, staff, from, to),
        MoveToStaff {
            section,
            events,
            staff,
        } => stretches::move_to_staff(score, section, events, staff),
        CopyPassage {
            passage,
            to_section,
            to_staves,
            at,
        } => stretches::copy_passage(score, passage, to_section, to_staves, at),
        PastePassage {
            source,
            passage,
            to_section,
            to_staves,
            at,
        } => stretches::paste_passage(score, source, passage, to_section, to_staves, at),
        ClearPassage { passage } => stretches::clear_passage(score, passage),
        AddPitches {
            section,
            events,
            pitches,
        } => notes::add_pitches(score, section, events, pitches),
        MoveInTime {
            section,
            events,
            by,
        } => notes::move_in_time(score, section, events, by),
        Lengthen {
            section,
            events,
            times,
            plus,
        } => notes::lengthen(score, section, events, times, plus),
        Split {
            section,
            events,
            at,
            grid,
        } => notes::split(score, section, events, at, grid),
        SetSlash {
            section,
            events,
            slash,
        } => notes::set_slash(score, section, events, slash),
        SetTempoChange { section, at, tempo } => {
            markings::set_tempo_change(score, section, at, tempo)
        }
        SetBarline { section, at, style } => markings::set_barline(score, section, at, style),
        AddTextAt {
            section,
            staff,
            at,
            kind,
            text,
        } => markings::add_text_at(score, section, staff, at, kind, text),
        SetText { section, id, text } => markings::set_text(score, section, id, text),
    }
}
