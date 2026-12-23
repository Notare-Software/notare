//! The parts of [`NoteInput`](super::NoteInput).

use notare_model::{Articulation, Fraction, Grace, Note, Pitch};

use super::{Caret, Profile, Range};
use crate::edit::{InsertScope, Loc};

/// The key map and how it reads the keyboard. These are the user's settings:
/// starting or stopping note input never changes them.
#[derive(Debug, Clone)]
pub struct InputPrefs {
    /// The key map.
    pub profile: Profile,
    /// Show pitches as the player reads them (and type them that way).
    pub instrument_pitch: bool,
    /// Finale: a duration key also enters a note at the caret's height, as
    /// in Speedy Entry.
    pub duration_commits: bool,
    /// Sibelius laptop keys: the main number row acts as the Keypad and
    /// intervals move to Shift+1 to 9.
    pub laptop: bool,
    /// Read the keypad's top row the Mac way (= accent, / staccato, * tenuto).
    pub mac_keypad: bool,
}

impl Default for InputPrefs {
    fn default() -> Self {
        InputPrefs {
            profile: Profile::Sibelius,
            instrument_pitch: true,
            duration_commits: false,
            laptop: false,
            mac_keypad: cfg!(target_os = "macos"),
        }
    }
}

/// The caret and what is selected.
#[derive(Debug, Clone, Default)]
pub struct Cursor {
    /// Where the next note goes.
    pub caret: Option<Caret>,
    /// The selected event: (section id, event id).
    pub selected: Option<(String, String)>,
    /// A passage selected with Shift and the arrows.
    pub range: Option<Range>,
    /// One note of the selected chord (Alt+Up and Down): (event id, index).
    pub chord_note: Option<(String, usize)>,
}

impl Cursor {
    /// Selects nothing. The caret stays, and so does the chosen note of a
    /// chord ([`Cursor::clear_selection`] forgets that too).
    pub fn deselect(&mut self) {
        self.selected = None;
        self.range = None;
    }

    /// Selects nothing, not even a note of a chord. The caret stays.
    pub fn clear_selection(&mut self) {
        self.deselect();
        self.chord_note = None;
    }
}

/// What the next note typed will be: its value, accidental and octave, and
/// what goes on it.
#[derive(Debug, Clone)]
pub struct NextNote {
    /// The chosen note value, undotted.
    pub duration: Fraction,
    /// Augmentation dots on the chosen value.
    pub dots: u8,
    /// Accidental for the next typed note: -1 flat, 0 natural, 1 sharp.
    pub accidental: Option<i8>,
    /// The accidental of the note at the caret was turned off, so typing its
    /// letter again doesn't keep it.
    pub(super) accidental_off: bool,
    /// Grace note entry: typed notes become grace notes of this kind.
    pub grace: Option<Grace>,
    /// Articulations added to every note typed: Finale's sticky ones, and
    /// Dorico's, which are chosen before the note.
    pub sticky_articulations: Vec<Articulation>,
    /// Sticky tuplets: each new note outside a tuplet starts another one of
    /// the last kind made.
    pub sticky_tuplets: bool,
    /// The last tuplet made, for sticky tuplets.
    pub last_ratio: Option<[u32; 2]>,
    /// Which octave the next letter goes in: 1 above the last note, -1
    /// below it, 0 the nearest.
    pub(super) octave: i8,
    /// The last pitch typed, as written, for choosing the octave.
    pub(super) last: Option<Pitch>,
    /// Grace notes typed before there is a note to lead into, as stored.
    pub(super) pending_graces: Vec<(Note, Grace)>,
}

impl Default for NextNote {
    fn default() -> Self {
        NextNote {
            duration: Fraction::new(1, 4),
            dots: 0,
            accidental: None,
            accidental_off: false,
            grace: None,
            sticky_articulations: Vec::new(),
            sticky_tuplets: false,
            last_ratio: None,
            octave: 0,
            last: None,
            pending_graces: Vec::new(),
        }
    }
}

/// What only Dorico's key map uses.
#[derive(Debug, Clone)]
pub struct DoricoState {
    /// Letters type rests.
    pub rest_mode: bool,
    /// Letters stack above the note at the caret.
    pub chord_mode: bool,
    /// The pitch is typed first, and the duration writes the note.
    pub pitch_first: bool,
    /// Pitches waiting for a duration, as written, lowest first.
    pub waiting: Vec<Pitch>,
    /// The step the arrows move the caret and the selection by.
    pub grid: Fraction,
    /// What Insert mode pushes along.
    pub insert_scope: InsertScope,
    /// Where Insert mode stops pushing: (section id, position).
    pub insert_stop: Option<(String, Fraction)>,
    /// The tuplet every note typed goes into until it is ended.
    pub tuplet_run: Option<([u32; 2], Option<Fraction>)>,
    /// The kind of grace note `/` types.
    pub grace_kind: Grace,
    /// The voice made for slashes.
    pub(super) slash_voice: Option<Loc>,
    /// The chord being typed, and the caret's place at it.
    pub(super) chord_at: Option<((String, String), Fraction)>,
    /// The last duration key and when, for a dot on a quick second press.
    pub(super) last_digit: Option<(u8, std::time::Instant)>,
}

impl Default for DoricoState {
    fn default() -> Self {
        DoricoState {
            rest_mode: false,
            chord_mode: false,
            pitch_first: false,
            waiting: Vec::new(),
            grid: Fraction::new(1, 8),
            insert_scope: InsertScope::Voice,
            insert_stop: None,
            tuplet_run: None,
            grace_kind: Grace::Acciaccatura,
            slash_voice: None,
            chord_at: None,
            last_digit: None,
        }
    }
}
