//! What buttons, menus and the Command palette ask note input to do, without
//! going through any key map's keys.

use notare_model::{Articulation, Fraction, Grace};

use super::*;

/// Something note input can do, whatever key map is in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Choose a duration: the next note's during input, else the selected
    /// note's.
    Duration(Fraction),
    /// Dot or undot.
    Dot,
    /// Double-dot or undo it.
    DoubleDot,
    /// A rest.
    Rest,
    /// A rest filling the bar.
    BarRest,
    /// An accidental: -1 flat, 0 natural, 1 sharp.
    Accidental(i8),
    /// Move the selected notes up or down by half steps.
    HalfSteps(i8),
    /// Spell the selected notes another way.
    Respell,
    /// Tie to the next note.
    Tie,
    /// A grace note.
    Grace(Grace),
    /// A tuplet of this ratio.
    Tuplet([u32; 2]),
    /// Turn sticky tuplets on or off.
    StickyTuplets,
    /// Add or remove an articulation.
    Articulation(Articulation),
    /// Turn a tremolo, arpeggio sign, notehead or other mark on or off.
    Mark(NoteMark),
    /// Put the ties of the selected notes on the other side.
    FlipTies,
    /// Let ties curve the usual way again.
    AutomaticTies,
    /// Open a popover.
    Popover(Popover),
    /// Force Duration on or off.
    ForceDuration,
    /// Re-input pitches (Lock duration) on or off.
    ReinputPitches,
    /// Dorico: letters stack into chords, or not.
    ChordMode,
    /// Dorico: pitches are typed before their duration, or after it.
    PitchFirst,
    /// Start a line of this type, such as `slur`.
    Line(LineKind),
    /// Offer a list to pick from.
    Gallery(Gallery),
    /// Repeat the selection after itself.
    Repeat,
    /// Flip stems and lines.
    Flip,
    /// Swap voices 1 and 2.
    SwapVoices,
    /// Move the selection to the staff above.
    StaffUp,
    /// Move the selection to the staff below.
    StaffDown,
    /// Play the selected note on a higher string.
    StringUp,
    /// Play the selected note on a lower string.
    StringDown,
    /// Add a bar at the end of the section.
    AddBar,
    /// Insert a bar before the selected one.
    InsertBar,
    /// Delete the bars the selection covers.
    DeleteBars,
    /// Show a Keypad layout.
    PadLayout(PadLayout),
    /// Show the next Keypad layout.
    NextPadLayout,
}

impl NoteInput {
    /// Runs an action. Where the key maps differ (whether a dot is for the
    /// next note or the last one, for example), it does what the chosen key
    /// map's own key does.
    pub fn run(&mut self, doc: &mut Document, action: Action) -> Effect {
        // A button pressed after Finale's articulation key is not its letter.
        self.articulation_key = None;
        self.on_gap_rest(doc, |input, doc| input.try_run(doc, action))
            .unwrap_or_else(|e| Effect::Status(e.to_string()))
    }

    fn try_run(&mut self, doc: &mut Document, action: Action) -> Result<Effect, EditError> {
        let next = self.prefs.profile.marks_next_note();
        let latches = self.active && self.prefs.profile.latches();
        match action {
            Action::Duration(dur) => self.keypad_duration(doc, dur),
            Action::Dot if next => self.toggle_dot(doc),
            Action::Dot => self.dot(doc),
            Action::DoubleDot => self.double_dot(doc),
            Action::Rest if latches => {
                self.dorico.rest_mode = !self.dorico.rest_mode;
                Ok(Effect::State)
            }
            Action::Rest => self.type_rest(doc),
            Action::BarRest => self.bar_rest(doc),
            Action::Accidental(alter) => self.keypad_accidental(doc, alter),
            Action::HalfSteps(by) => self.chromatic(doc, by),
            Action::Respell => self.edit_selected_pitches(doc, |p, _| respell(p)),
            Action::Tie => self.tie(doc),
            Action::Grace(kind) if next => self.toggle_grace(doc, kind),
            Action::Grace(kind) => self.grace_before(doc, kind),
            Action::Tuplet(ratio) if latches => self.typed_tuplet(doc, ratio, None),
            Action::Tuplet(ratio) if next => self.make_tuplet(doc, ratio),
            Action::Tuplet(ratio) => self.start_tuplet(doc, ratio),
            Action::StickyTuplets => Ok(self.toggle_sticky_tuplets()),
            Action::Articulation(a) if latches => self.latch_articulations(doc, &[a]),
            Action::Articulation(_) if self.cursor.selected.is_none() => {
                Ok(Effect::Status("Select a note first".into()))
            }
            Action::Articulation(a) => self.articulation(doc, a),
            Action::Mark(mark) => self.note_mark(doc, mark),
            Action::FlipTies => self.turn_ties(doc, false),
            Action::AutomaticTies => self.turn_ties(doc, true),
            Action::Popover(kind) => Ok(Effect::Popover(kind)),
            Action::ForceDuration => Ok(self.toggle_force_duration(doc)),
            Action::ReinputPitches => self.toggle_reinput(doc),
            Action::ChordMode => Ok(self.toggle_chord_mode(doc.score())),
            Action::PitchFirst => Ok(self.toggle_pitch_first()),
            Action::Line(kind) => self.start_line(doc, kind),
            Action::Gallery(gallery) => Ok(Effect::Gallery(gallery)),
            Action::Repeat => self.repeat(doc),
            Action::Flip => self.flip(doc),
            Action::SwapVoices => self.swap_voices(doc),
            Action::StaffUp => self.move_staff(doc, true),
            Action::StaffDown => self.move_staff(doc, false),
            Action::StringUp => self.move_string(doc, true),
            Action::StringDown => self.move_string(doc, false),
            Action::AddBar => self.add_bar(doc),
            Action::InsertBar => self.insert_bar(doc),
            Action::DeleteBars => self.delete_bars(doc),
            Action::PadLayout(layout) => {
                self.layout = layout;
                Ok(Effect::State)
            }
            Action::NextPadLayout => {
                self.layout = self.layout.next();
                Ok(Effect::State)
            }
        }
    }
}
