//! Note input: the key maps, and the actions they share.
//!
//! Every key map drives the same [`Command`]s; they differ only in which key
//! does what. The editor turns its keyboard events into [`KeyPress`]es and
//! passes them to [`NoteInput::key`], along with the [`Document`]. Buttons
//! and menus run an [`Action`] instead, with [`NoteInput::run`].
//!
//! Each key map is one file (`sibelius.rs`, `finale.rs`, `dorico.rs`) and owns
//! all of its keys, so changing one never moves a key in another. What a key map must
//! answer besides that is in `profile.rs`. The other files hold what the key
//! maps share: `lines.rs`, `tuplets.rs`, `graces.rs`, `passage.rs`,
//! `gallery.rs`, `popover.rs` and, for typing and changing notes, this one.
//!
//! Pitches are typed as the player reads them. When the editor shows
//! instrument pitch, a note typed on a B-flat trumpet staff is stored a major
//! second lower, at concert pitch, like every other note in the file.

use notare_model::{
    Articulation, Clef, Fraction, Grace, Pitch, Score, Section, Step, TimeSignature, Transposition,
};

use crate::bars::{self, SectionBar};
use crate::edit::{self, Command, Document, EditError, EntryMode, InsertScope, Loc, Outcome};
use crate::transpose;

mod accidentals;
mod action;
mod chords;
mod dorico;
mod finale;
mod gallery;
mod graces;
mod lines;
mod passage;
mod popover;
mod profile;
mod rests;
mod sibelius;
#[cfg(test)]
mod tests;
mod tuplets;

pub use action::Action;
pub use finale::ArticulationKey;
pub use gallery::{Gallery, gallery_items};
pub use passage::{Clip, Range};
pub use popover::{Marking, Popover, next_mark};
pub use profile::{KeyUse, Profile};
pub use rests::{extent, gap_rest, gap_rest_id};
pub use sibelius::PadLayout;
pub use tuplets::{parse_ratio, tuplet_ratio};

/// A key on the numeric keypad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum PadKey {
    Digit(u8),
    Dot,
    Enter,
    Plus,
    Minus,
    Slash,
    Star,
    /// `=` on a Mac keypad's top row.
    Equal,
}

/// A key, independent of the UI toolkit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum KeyCode {
    /// A letter, lower case.
    Letter(char),
    /// A digit on the main keyboard row.
    Digit(u8),
    /// A key on the numeric keypad.
    Pad(PadKey),
    /// Punctuation on the main keyboard: `.`, `=`, `-`, `/` and so on.
    Symbol(char),
    /// F1 to F12.
    F(u8),
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    Delete,
    Backspace,
    Tab,
    Space,
}

/// Modifier keys. `command` is Ctrl on Windows and Linux, Cmd on macOS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Mods {
    pub shift: bool,
    pub command: bool,
    pub alt: bool,
}

/// One key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    /// The key.
    pub code: KeyCode,
    /// Modifiers held.
    pub mods: Mods,
}

impl KeyPress {
    /// A key with no modifiers.
    pub fn plain(code: KeyCode) -> Self {
        KeyPress {
            code,
            mods: Mods::default(),
        }
    }

    /// A key with modifiers.
    pub fn with(code: KeyCode, mods: Mods) -> Self {
        KeyPress { code, mods }
    }
}

/// Where the next note goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caret {
    /// Section, staff and voice.
    pub loc: Loc,
    /// Position in the section.
    pub at: Fraction,
    /// Finale's caret height, as a written pitch (Enter types a note there).
    pub pitch: Option<Pitch>,
}

/// What a key press did.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// The key is not part of the key map; the editor may use it.
    Unhandled,
    /// Input state changed (duration, caret, voice); the score did not.
    State,
    /// The score changed.
    Edited(Outcome),
    /// The editor should open a popover; what is typed goes to
    /// [`NoteInput::enter`].
    Popover(Popover),
    /// The key did nothing useful here; show this in the status bar.
    Status(String),
    /// The editor should offer a list to pick from (lines or instruments);
    /// the choice goes to [`NoteInput::pick`].
    Gallery(Gallery),
}

/// Note input state: the caret, the chosen duration and accidental, and the
/// selected event.
#[derive(Debug, Clone)]
pub struct NoteInput {
    /// The key map.
    pub profile: Profile,
    /// True while note input is on (Sibelius: after N; Finale: the caret is shown).
    pub active: bool,
    /// Where the next note goes.
    pub caret: Option<Caret>,
    /// The selected event: (section id, event id).
    pub selected: Option<(String, String)>,
    /// The chosen note value, undotted.
    pub duration: Fraction,
    /// Augmentation dots on the chosen value.
    pub dots: u8,
    /// Accidental for the next typed note: -1 flat, 0 natural, 1 sharp.
    pub accidental: Option<i8>,
    /// The accidental of the note at the caret was turned off, so typing its
    /// letter again doesn't keep it.
    accidental_off: bool,
    /// Overwrite or Insert.
    pub mode: EntryMode,
    /// Show pitches as the player reads them (and type them that way).
    pub instrument_pitch: bool,
    /// Finale: the articulation key was pressed and the next letter picks one.
    pub articulation_key: Option<ArticulationKey>,
    /// Articulations added to every note typed: Finale's sticky ones, and
    /// Dorico's, which are chosen before the note.
    pub sticky_articulations: Vec<Articulation>,
    /// Finale: a duration key also enters a note at the caret's height, as
    /// in Speedy Entry.
    pub duration_commits: bool,
    /// Sibelius: the Keypad layout the numeric keypad types from.
    pub layout: PadLayout,
    /// Read the keypad's top row the Mac way (= accent, / staccato, * tenuto).
    pub mac_keypad: bool,
    /// Sibelius laptop keys: the main number row acts as the Keypad and
    /// intervals move to Shift+1 to 9.
    pub laptop: bool,
    /// Sticky tuplets: each new note outside a tuplet starts another one of
    /// the last kind made.
    pub sticky_tuplets: bool,
    /// The last tuplet made, for sticky tuplets.
    pub last_ratio: Option<[u32; 2]>,
    /// Grace note entry: typed notes become grace notes of this kind.
    pub grace: Option<Grace>,
    /// Lines growing with each note typed: (section id, line id).
    pub open_lines: Vec<(String, String)>,
    /// Re-input pitches: letters retype the pitches of the existing rhythm.
    pub reinput: bool,
    /// A passage selected with Shift and the arrows.
    pub range: Option<Range>,
    /// One note of the selected chord (Alt+Up and Down): (event id, index).
    pub chord_note: Option<(String, usize)>,
    /// Dorico: letters type rests.
    pub rest_mode: bool,
    /// Dorico: letters stack above the note at the caret.
    pub chord_mode: bool,
    /// Dorico: the pitch is typed first, and the duration writes the note.
    pub pitch_first: bool,
    /// Dorico: pitches waiting for a duration, as written, lowest first.
    pub waiting: Vec<Pitch>,
    /// Dorico: the step the arrows move the caret and the selection by.
    pub grid: Fraction,
    /// Dorico: what Insert mode pushes along.
    pub insert_scope: InsertScope,
    /// Dorico: where Insert mode stops pushing: (section id, position).
    pub insert_stop: Option<(String, Fraction)>,
    /// Dorico: the tuplet every note typed goes into until it is ended.
    pub tuplet_run: Option<([u32; 2], Option<Fraction>)>,
    /// Dorico: the kind of grace note `/` types.
    pub grace_kind: Grace,
    /// Dorico: the voice made for slashes.
    slash_voice: Option<Loc>,
    /// Dorico: the chord being typed, and the caret's place at it.
    chord_at: Option<((String, String), Fraction)>,
    /// Markings waiting for the next note typed.
    next_note: Vec<(Popover, String, bool)>,
    /// The last duration key and when, for a dot on a quick second press.
    last_digit: Option<(u8, std::time::Instant)>,
    /// Which octave the next letter goes in: 1 above the last note, -1
    /// below it, 0 the nearest.
    octave: i8,
    /// The last pitch typed, as written, for choosing the octave.
    last: Option<Pitch>,
    /// Grace notes typed before there is a note to lead into: stored pitch.
    pending_graces: Vec<(Pitch, Grace)>,
}

impl Default for NoteInput {
    fn default() -> Self {
        NoteInput {
            profile: Profile::Sibelius,
            active: false,
            caret: None,
            selected: None,
            duration: Fraction::new(1, 4),
            dots: 0,
            accidental: None,
            accidental_off: false,
            mode: EntryMode::Overwrite,
            instrument_pitch: true,
            articulation_key: None,
            sticky_articulations: Vec::new(),
            duration_commits: false,
            layout: PadLayout::Notes,
            mac_keypad: cfg!(target_os = "macos"),
            laptop: false,
            sticky_tuplets: false,
            last_ratio: None,
            grace: None,
            open_lines: Vec::new(),
            reinput: false,
            range: None,
            chord_note: None,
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
            next_note: Vec::new(),
            last_digit: None,
            octave: 0,
            last: None,
            pending_graces: Vec::new(),
        }
    }
}

fn step_of(letter: char) -> Option<Step> {
    Some(match letter {
        'a' => Step::A,
        'b' => Step::B,
        'c' => Step::C,
        'd' => Step::D,
        'e' => Step::E,
        'f' => Step::F,
        'g' => Step::G,
        _ => return None,
    })
}

const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

/// The alteration a key signature gives a letter.
pub fn key_alter(fifths: i8, step: Step) -> i8 {
    // Order of sharps: F C G D A E B.
    const ORDER: [Step; 7] = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ];
    let pos = ORDER.iter().position(|s| *s == step).expect("a step") as i8;
    if fifths > 0 && pos < fifths {
        1
    } else if fifths < 0 && 6 - pos < -fifths {
        -1
    } else {
        0
    }
}

/// The pitch with letter `step` nearest to `reference` (within a fourth).
pub fn nearest(step: Step, reference: Pitch) -> Pitch {
    let r = reference.diatonic_index();
    let base = (r - 3).div_euclid(7) * 7;
    let mut index = base + step.index();
    while index < r - 3 {
        index += 7;
    }
    Pitch {
        step,
        alter: 0,
        octave: index.div_euclid(7) as i8,
    }
}

/// The nearest pitch with letter `step` above `reference`, or below it.
fn beyond(step: Step, reference: Pitch, above: bool) -> Pitch {
    let r = reference.diatonic_index();
    let up = (step.index() - r).rem_euclid(7);
    let by = match (above, up) {
        (true, 0) => 7,
        (true, n) => n,
        (false, n) => n - 7,
    };
    Pitch {
        step,
        alter: 0,
        octave: (r + by).div_euclid(7) as i8,
    }
}

/// Moves a pitch by letter steps, keeping the key's alteration.
pub fn diatonic_shift(pitch: Pitch, steps: i32, fifths: i8) -> Pitch {
    let index = pitch.diatonic_index() + steps;
    let step = STEPS[index.rem_euclid(7) as usize];
    Pitch {
        step,
        alter: key_alter(fifths, step),
        octave: index.div_euclid(7) as i8,
    }
}

/// The middle line of a clef, as a starting point for the octave.
pub fn clef_middle(clef: Clef) -> Pitch {
    let (step, octave) = match clef {
        Clef::Treble | Clef::Percussion | Clef::Tab => (Step::B, 4),
        Clef::Treble8vb => (Step::B, 3),
        Clef::Bass => (Step::D, 3),
        Clef::Alto => (Step::C, 4),
        Clef::Tenor => (Step::A, 3),
    };
    Pitch {
        step,
        alter: 0,
        octave,
    }
}

/// The length of a beat: a dotted value in compound meters such as 6/8.
fn beat_length(time: TimeSignature) -> Fraction {
    let compound = time.beat_type >= 8 && time.beats > 3 && time.beats.is_multiple_of(3);
    Fraction::new(if compound { 3 } else { 1 }, i64::from(time.beat_type))
}

/// Where a bar's beats fall. A pick-up's count back from the barline after it.
fn beats(bar: &SectionBar) -> Vec<Fraction> {
    let beat = beat_length(bar.time);
    let mut at = bar.start;
    if bar.pickup {
        let mut left = bar.length;
        while left > beat {
            left = left - beat;
        }
        at = at + left;
    }
    let mut out = vec![bar.start];
    while at < bar.end() {
        out.push(at);
        at = at + beat;
    }
    out
}

/// The key in force at a position, in fifths, as stored (concert).
pub fn key_at(section: &Section, at: Fraction) -> i8 {
    section
        .key_changes
        .iter()
        .filter(|c| c.at <= at)
        .max_by_key(|c| c.at)
        .map_or(section.key.fifths, |c| c.key.fifths)
}

/// The instrument and clef of a staff.
fn staff_info(score: &Score, staff: &str) -> Option<(Option<Transposition>, Clef)> {
    score.instruments.iter().find_map(|i| {
        i.staves
            .iter()
            .find(|s| s.id == staff)
            .map(|s| (i.transposition, s.clef))
    })
}

impl NoteInput {
    /// The chosen duration with its dots.
    pub fn value(&self) -> Fraction {
        let mut total = self.duration;
        let mut part = self.duration;
        for _ in 0..self.dots {
            part = Fraction::new(part.num(), part.den() * 2);
            total = total + part;
        }
        total
    }

    /// Starts note input at a caret.
    pub fn start(&mut self, caret: Caret) {
        self.active = true;
        self.accidental_off = false;
        self.caret = Some(caret);
        // A bar selection gives the caret its start and then goes.
        self.range = None;
        self.last = None;
        self.articulation_key = None;
    }

    /// Stops note input. The selection stays.
    pub fn stop(&mut self) {
        self.active = false;
        self.accidental = None;
        self.accidental_off = false;
        self.articulation_key = None;
        self.sticky_articulations.clear();
        self.grace = None;
        self.pending_graces.clear();
        self.rest_mode = false;
        self.chord_mode = false;
        self.waiting.clear();
        self.tuplet_run = None;
        self.slash_voice = None;
        self.chord_at = None;
        self.next_note.clear();
    }

    /// The letter of a key press as a pitch, as written: near the last note
    /// typed, with the accidental chosen for it or the one in force there.
    fn letter_pitch(
        &mut self,
        score: &Score,
        caret: &Caret,
        letter: char,
    ) -> Result<Pitch, EditError> {
        let step = step_of(letter).expect("a to g");
        if !score.sections.contains_key(&caret.loc.section) {
            return Err(EditError::NoSection(caret.loc.section.clone()));
        }
        let reference = self
            .last
            .unwrap_or_else(|| self.middle(score, &caret.loc.staff));
        let pitch = self.in_octave(step, reference);
        Ok(self.spell_letter(score, &caret.loc, caret.at, pitch))
    }

    /// The pitch with letter `step` in the octave asked for.
    fn in_octave(&mut self, step: Step, reference: Pitch) -> Pitch {
        match std::mem::take(&mut self.octave) {
            0 => nearest(step, reference),
            by => beyond(step, reference, by > 0),
        }
    }

    /// The command that writes at the caret: over what is there, or pushing
    /// it along in Insert mode.
    fn entry(&self, score: &Score, caret: &Caret, dur: Fraction, pitches: Vec<Pitch>) -> Command {
        let loc = caret.loc.clone();
        // A tuplet's notes are filled in, never pushed.
        let scoped = self.mode == EntryMode::Insert && self.profile.scopes_insert();
        if scoped && self.tuplet_member(score, caret).is_none() {
            return Command::InsertEvent {
                loc,
                at: caret.at,
                dur,
                pitches,
                scope: self.insert_scope,
                until: self
                    .insert_stop
                    .as_ref()
                    .filter(|(s, _)| *s == caret.loc.section)
                    .map(|(_, at)| *at),
            };
        }
        Command::PlaceEvent {
            loc,
            at: caret.at,
            dur,
            pitches,
            mode: if scoped {
                EntryMode::Overwrite
            } else {
                self.mode
            },
        }
    }

    /// The pieces of the note an event starts or is part of. In Dorico's key
    /// map all notes tied together are one note. In the others only the note
    /// just typed is more than one event, when a barline or the meter split
    /// it.
    fn pieces_of(&self, score: &Score, section: &str, event: &str) -> Vec<String> {
        let one = vec![event.to_owned()];
        let Some(s) = score.sections.get(section) else {
            return one;
        };
        let Some((staff, v, i)) = edit::find_event(s, event) else {
            return one;
        };
        let voice = &s.staves[&staff].voices[v];
        let chain = edit::tied_chain(voice, i);
        let last = &voice[*chain.end()];
        let first = if self.profile.ties_make_one_note() {
            *chain.start()
        } else if self.active
            && self.caret.as_ref().is_some_and(|c| {
                c.at == last.at + last.dur && c.loc.staff == staff && c.loc.voice == v
            })
        {
            i
        } else {
            return one;
        };
        voice[first..=*chain.end()]
            .iter()
            .map(|e| e.id.clone())
            .collect()
    }

    /// Turns Force Duration on or off.
    fn toggle_force_duration(&mut self, doc: &mut Document) -> Effect {
        doc.force_duration = !doc.force_duration;
        Effect::Status(
            if doc.force_duration {
                "Force Duration on: notes are written exactly as typed"
            } else {
                "Force Duration off: notes are split and tied to show the beats"
            }
            .into(),
        )
    }

    /// Re-pitch an existing rhythm (Lock duration) on or off, starting input
    /// at the selection.
    fn toggle_reinput(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        self.reinput = !self.reinput;
        if self.reinput && !self.active {
            let Some((loc, at)) = self.position(doc.score()) else {
                self.reinput = false;
                return Ok(Effect::Status("Select a note or a bar first".into()));
            };
            self.start(Caret {
                loc,
                at,
                pitch: None,
            });
        }
        Ok(Effect::State)
    }

    /// The transposition shown for a staff (written = shown).
    fn shown(&self, score: &Score, staff: &str) -> Option<Transposition> {
        if !self.instrument_pitch {
            return None;
        }
        staff_info(score, staff).and_then(|(t, _)| t)
    }

    /// Converts a stored (concert) pitch to the pitch shown on a staff.
    pub fn to_shown(&self, score: &Score, staff: &str, pitch: Pitch) -> Pitch {
        match self.shown(score, staff) {
            Some(t) => transpose::transpose_pitch(pitch, transpose::written_interval(t)),
            None => pitch,
        }
    }

    /// Converts a pitch as shown on a staff to stored (concert) pitch.
    pub fn to_stored(&self, score: &Score, staff: &str, pitch: Pitch) -> Pitch {
        match self.shown(score, staff) {
            Some(t) => transpose::transpose_pitch(pitch, t),
            None => pitch,
        }
    }

    /// The key shown on a staff at a position.
    pub fn shown_key(&self, score: &Score, section: &Section, staff: &str, at: Fraction) -> i8 {
        let fifths = key_at(section, at);
        match self.shown(score, staff) {
            Some(t) => transpose::transposed_key(fifths, transpose::written_interval(t)),
            None => fifths,
        }
    }

    /// Handles one key press.
    pub fn key(&mut self, doc: &mut Document, key: KeyPress) -> Effect {
        self.on_gap_rest(doc, |input, doc| input.try_key(doc, key))
            .unwrap_or_else(|e| Effect::Status(e.to_string()))
    }

    fn try_key(&mut self, doc: &mut Document, key: KeyPress) -> Result<Effect, EditError> {
        match self.profile {
            Profile::Sibelius => self.sibelius(doc, key),
            Profile::FinaleSimple | Profile::FinaleLaptop => self.finale(doc, key),
            Profile::Dorico => self.dorico(doc, key),
        }
    }

    // ---- Actions shared by every key map ----

    /// Esc: stops note input, or clears the selection when it is off.
    fn escape(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        self.close_lines(doc)?;
        if self.active {
            self.stop();
        } else {
            self.selected = None;
            self.range = None;
            self.chord_note = None;
        }
        Ok(Effect::State)
    }

    /// Moves the caret to voice 1 to 4.
    fn choose_voice(&mut self, voice: u8) -> Effect {
        if let Some(c) = &mut self.caret {
            c.loc.voice = usize::from(voice - 1);
        }
        Effect::State
    }

    fn middle(&self, score: &Score, staff: &str) -> Pitch {
        staff_info(score, staff).map_or(clef_middle(Clef::Treble), |(_, c)| clef_middle(c))
    }

    /// A caret just after the selected event, or at the start of the first
    /// section when nothing is selected.
    fn caret_from_selection(&self, score: &Score) -> Option<Caret> {
        if let Some((section, event)) = &self.selected {
            let s = score.sections.get(section)?;
            let (staff, voice, i) = edit::find_event(s, event)?;
            let e = &s.staves[&staff].voices[voice][i];
            return Some(Caret {
                loc: Loc {
                    section: section.clone(),
                    staff,
                    voice,
                },
                at: e.at,
                pitch: None,
            });
        }
        self.caret.clone()
    }

    fn type_letter(&mut self, doc: &mut Document, letter: char) -> Result<Effect, EditError> {
        if self.active && self.reinput {
            return self.reinput_letter(doc, letter);
        }
        let Some(caret) = self.caret.clone().filter(|_| self.active) else {
            if self.selected.is_some() {
                // Outside note input a letter changes the selected note and
                // starts note input after it.
                return self.retype_selected(doc, letter);
            }
            return Ok(Effect::Unhandled);
        };
        let pitch = self.letter_pitch(doc.score(), &caret, letter)?;
        if let Some(kind) = self.grace {
            return self.type_grace(doc, &caret, pitch, kind);
        }
        self.place_pitch(doc, pitch)
    }

    /// Writes a shown pitch at the caret with the chosen duration.
    fn place_pitch(&mut self, doc: &mut Document, shown: Pitch) -> Result<Effect, EditError> {
        self.place_chord(doc, vec![shown])
    }

    /// Writes shown pitches at the caret with the chosen duration.
    fn place_chord(&mut self, doc: &mut Document, shown: Vec<Pitch>) -> Result<Effect, EditError> {
        let Some(caret) = self.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        let staff = &caret.loc.staff;
        let stored = shown
            .iter()
            .map(|p| self.to_stored(doc.score(), staff, *p))
            .collect();
        let sticky = self.sticky_tuplet(doc, &caret)?;
        let dur = self.entry_value(doc.score(), &caret);
        let command = self.entry(doc.score(), &caret, dur, stored);
        let slash = self.in_slash_voice(doc.score(), &caret.loc);
        let out = if sticky {
            doc.apply_amend(command)?
        } else {
            doc.apply(command)?
        };
        self.last = shown.last().copied();
        self.after_entry(&caret, &out);
        if let Some((section, event)) = &out.event {
            if slash {
                doc.apply_amend(Command::SetSlash {
                    section: section.clone(),
                    events: self.pieces_of(doc.score(), section, event),
                    slash: true,
                })?;
            }
            self.flush_graces(doc, section, event)?;
            self.extend_lines(doc, section, event)?;
            self.stick_articulations(doc, section, event)?;
            self.write_waiting(doc)?;
        }
        Ok(Effect::Edited(out))
    }

    /// Whether a voice holds slashes: one made for them, or one with nothing
    /// else in it.
    fn in_slash_voice(&self, score: &Score, loc: &Loc) -> bool {
        if self.slash_voice.as_ref() == Some(loc) {
            return true;
        }
        score
            .sections
            .get(&loc.section)
            .and_then(|s| s.staves.get(&loc.staff))
            .and_then(|c| c.voices.get(loc.voice))
            .is_some_and(|v| {
                v.iter().any(|e| e.slash) && v.iter().all(|e| e.slash || e.notes.is_empty())
            })
    }

    /// The value to enter at the caret: the chosen value, or the tuplet
    /// member's value inside a tuplet.
    fn entry_value(&self, score: &Score, caret: &Caret) -> Fraction {
        self.tuplet_member(score, caret)
            .unwrap_or_else(|| self.value())
    }

    /// The length of the tuplet member at the caret, when there is one.
    fn tuplet_member(&self, score: &Score, caret: &Caret) -> Option<Fraction> {
        score.sections.get(&caret.loc.section).and_then(|s| {
            let content = s.staves.get(&caret.loc.staff)?;
            let voice = content.voices.get(caret.loc.voice)?;
            let e = voice
                .iter()
                .find(|e| e.grace.is_none() && e.at == caret.at)?;
            content
                .tuplets
                .iter()
                .any(|t| {
                    let from = voice.iter().position(|x| x.id == t.from);
                    let to = voice.iter().position(|x| x.id == t.to);
                    let i = voice.iter().position(|x| x.id == e.id);
                    matches!((from, to, i), (Some(f), Some(t), Some(i)) if f <= i && i <= t)
                })
                .then_some(e.dur)
        })
    }

    fn after_entry(&mut self, caret: &Caret, out: &Outcome) {
        if let Some(next) = out.next_at
            && let Some(c) = &mut self.caret
        {
            c.at = next;
            c.loc = caret.loc.clone();
        }
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
    }

    fn type_rest(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(caret) = self.caret.clone().filter(|_| self.active) else {
            // Outside input: turn the selection into a rest.
            let Some((section, event)) = self.selected.clone() else {
                return Ok(Effect::Unhandled);
            };
            let (loc, at) = locate(doc.score(), &section, &event)?;
            let dur = event_ref(doc.score(), &section, &event)?.dur;
            let out = doc.apply(Command::PlaceEvent {
                loc,
                at,
                dur,
                pitches: Vec::new(),
                mode: EntryMode::Overwrite,
            })?;
            return Ok(Effect::Edited(out));
        };
        let sticky = self.sticky_tuplet(doc, &caret)?;
        let dur = self.entry_value(doc.score(), &caret);
        let command = self.entry(doc.score(), &caret, dur, Vec::new());
        let out = if sticky {
            doc.apply_amend(command)?
        } else {
            doc.apply(command)?
        };
        self.after_entry(&caret, &out);
        if let Some((section, event)) = &out.event {
            self.flush_graces(doc, section, event)?;
        }
        // A rest ends the lines being drawn.
        self.close_lines(doc)?;
        Ok(Effect::Edited(out))
    }

    fn set_duration(&mut self, doc: &mut Document, dur: Fraction) -> Result<Effect, EditError> {
        self.duration = dur;
        self.dots = 0;
        if self.active {
            return Ok(Effect::State);
        }
        // Outside input, the value applies to the selection.
        if self.selected.is_none() {
            return Ok(Effect::State);
        }
        self.apply_length(doc, dur)
    }

    /// Gives the selected note a new length.
    fn apply_length(&mut self, doc: &mut Document, dur: Fraction) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::State);
        };
        let command = if self.profile.ties_make_one_note()
            && event_ref(doc.score(), &section, &event)?.grace.is_none()
        {
            let events = self
                .chosen(doc.score())
                .map_or_else(|| vec![event.clone()], |c| c.1);
            Command::Lengthen {
                section,
                events,
                times: Fraction::ZERO,
                plus: dur,
            }
        } else {
            Command::SetDuration {
                section,
                event,
                dur,
            }
        };
        let out = doc.apply(command)?;
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
        Ok(Effect::Edited(out))
    }

    /// Chooses a duration from a button: the next note's during input, else
    /// the selected note's.
    pub fn choose_duration(&mut self, doc: &mut Document, dur: Fraction) -> Effect {
        self.run(doc, Action::Duration(dur))
    }

    fn toggle_dot(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        self.dots = if self.dots == 0 { 1 } else { 0 };
        if self.active {
            return Ok(Effect::State);
        }
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::State);
        };
        let e = event_ref(doc.score(), &section, &event)?;
        let dur = e.dur;
        // Dotted if it is 3/2 of a plain value; undot by taking 2/3.
        let undotted = Fraction::new(dur.num() * 2, dur.den() * 3);
        let new = if edit::is_plain(undotted) && dur.num() % 3 == 0 {
            undotted
        } else {
            dur + Fraction::new(dur.num(), dur.den() * 2)
        };
        self.apply_length(doc, new)
    }

    fn accidental(&mut self, doc: &mut Document, alter: i8) -> Result<Effect, EditError> {
        if self.active && self.profile.marks_next_note() {
            // Choose the accidental, then type the note.
            self.accidental = if self.accidental == Some(alter) {
                None
            } else {
                Some(alter)
            };
            return Ok(Effect::State);
        }
        self.edit_selected_pitches(doc, |p, _| Pitch { alter, ..p })
    }

    fn chromatic(&mut self, doc: &mut Document, by: i8) -> Result<Effect, EditError> {
        self.edit_selected_pitches(doc, |p, _| {
            let midi = p.midi() + i32::from(by);
            let natural = (i32::from(p.octave) + 1) * 12 + p.step.semitones();
            let alter = (midi - natural) as i8;
            if (-2..=2).contains(&alter) {
                Pitch { alter, ..p }
            } else {
                p
            }
        })
    }

    fn move_pitch(
        &mut self,
        doc: &mut Document,
        steps: i32,
        chromatic: bool,
    ) -> Result<Effect, EditError> {
        if chromatic {
            return self.chromatic(doc, steps.signum() as i8);
        }
        self.edit_selected_pitches(doc, |p, fifths| {
            if steps.abs() == 7 {
                Pitch {
                    octave: p.octave + if steps > 0 { 1 } else { -1 },
                    ..p
                }
            } else {
                diatonic_shift(p, steps, fifths)
            }
        })
    }

    /// Rewrites every note of the selection, working in shown pitch.
    fn edit_selected_pitches(
        &mut self,
        doc: &mut Document,
        f: impl Fn(Pitch, i8) -> Pitch,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let passage = self.range.is_some() && !self.active;
        let (section, events) = if passage {
            self.chosen(score).expect("a range")
        } else {
            let Some((section, event)) = self.selected.clone() else {
                return Ok(Effect::Unhandled);
            };
            let events = self.pieces_of(score, &section, &event);
            (section, events)
        };
        // With one note of a chord chosen (Alt+Up and Down), only it changes.
        let only = self.chord_note.clone().filter(|(id, i)| {
            !passage
                && events.contains(id)
                && event_ref(score, &section, id).is_ok_and(|e| *i < e.notes.len())
        });
        let mut commands = Vec::new();
        let mut last = None;
        let mut moved = None;
        for event in events {
            let (loc, at) = locate(score, &section, &event)?;
            let fifths = self.shown_key(score, &score.sections[&section], &loc.staff, at);
            let e = event_ref(score, &section, &event)?;
            if e.notes.is_empty() {
                continue;
            }
            let new: Vec<Pitch> = e
                .notes
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    if only.as_ref().is_some_and(|(_, o)| *o != i) {
                        return n.pitch;
                    }
                    let shown = self.to_shown(score, &loc.staff, n.pitch);
                    self.to_stored(score, &loc.staff, f(shown, fifths))
                })
                .collect();
            if let Some((id, i)) = &only
                && *id == event
            {
                moved = Some(new[*i]);
            }
            last = new.last().map(|p| self.to_shown(score, &loc.staff, *p));
            commands.push(Command::SetPitches {
                section: section.clone(),
                event,
                pitches: new,
            });
        }
        if commands.is_empty() {
            return Ok(Effect::Status("A rest has no pitch".into()));
        }
        let out = doc.apply_all("Change pitch", commands)?;
        if last.is_some() {
            self.last = last;
        }
        // The chord is kept sorted, so the chosen note may have moved.
        if let (Some(p), Some((event, i))) = (moved, self.chord_note.as_mut())
            && let Ok(e) = event_ref(doc.score(), &section, event)
            && let Some(at) = e.notes.iter().position(|n| n.pitch == p)
        {
            *i = at;
        }
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    fn retype_selected(&mut self, doc: &mut Document, letter: char) -> Result<Effect, EditError> {
        let (section, event) = self.selected.clone().expect("checked");
        let step = step_of(letter).expect("a to g");
        let score = doc.score();
        let (loc, at) = locate(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let reference = e
            .notes
            .last()
            .map(|n| self.to_shown(score, &loc.staff, n.pitch))
            .unwrap_or_else(|| self.middle(score, &loc.staff));
        let dur = e.dur;
        let pitch = self.spell_letter(score, &loc, at, nearest(step, reference));
        let stored = self.to_stored(score, &loc.staff, pitch);
        let out = doc.apply(Command::PlaceEvent {
            loc: loc.clone(),
            at,
            dur,
            pitches: vec![stored],
            mode: EntryMode::Overwrite,
        })?;
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
        // Changing a note's pitch starts note input after it, so the next
        // letters carry on from there.
        self.start(Caret {
            loc,
            at: at + dur,
            pitch: None,
        });
        self.last = Some(pitch);
        Ok(Effect::Edited(out))
    }

    fn add_letter(&mut self, doc: &mut Document, letter: char) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let step = step_of(letter).expect("a to g");
        let score = doc.score();
        let (loc, at) = locate(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let reference = e
            .notes
            .last()
            .map(|n| self.to_shown(score, &loc.staff, n.pitch))
            .unwrap_or_else(|| self.middle(score, &loc.staff));
        let pitch = self.unmarked(score, &loc, at, nearest(step, reference));
        let stored = self.to_stored(score, &loc.staff, pitch);
        let events = self.pieces_of(doc.score(), &section, &event);
        let out = doc.apply(Command::AddPitches {
            section,
            events,
            pitches: vec![stored],
        })?;
        Ok(Effect::Edited(out))
    }

    /// Adds a note `number` letter steps above (2 = a second; 1 repeats the
    /// note; 8 = an octave) the top note, or below the bottom note.
    fn interval(
        &mut self,
        doc: &mut Document,
        number: u8,
        above: bool,
    ) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let score = doc.score();
        let (loc, at) = locate(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let (Some(low), Some(high)) = (e.notes.first(), e.notes.last()) else {
            return Ok(Effect::Status("Intervals are added to a note".into()));
        };
        let fifths = self.shown_key(score, &score.sections[&section], &loc.staff, at);
        let steps = i32::from(number) - 1;
        let from = self.to_shown(
            score,
            &loc.staff,
            if above { high.pitch } else { low.pitch },
        );
        let pitch = diatonic_shift(from, if above { steps } else { -steps }, fifths);
        let pitch = self.unmarked(score, &loc, at, pitch);
        let stored = self.to_stored(score, &loc.staff, pitch);
        let events = self.pieces_of(doc.score(), &section, &event);
        let out = doc.apply(Command::AddPitches {
            section,
            events,
            pitches: vec![stored],
        })?;
        Ok(Effect::Edited(out))
    }

    fn tie(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let event = self
            .pieces_of(doc.score(), &section, &event)
            .pop()
            .unwrap_or(event);
        let out = doc.apply(Command::ToggleTie { section, event })?;
        Ok(Effect::Edited(out))
    }

    fn articulation(&mut self, doc: &mut Document, a: Articulation) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let out = doc.apply(Command::ToggleArticulation {
            section,
            event,
            articulation: a,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Adds articulations to every note of the selection, or takes them away
    /// when all of them have them.
    fn articulations(
        &mut self,
        doc: &mut Document,
        marks: &[Articulation],
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((section, events)) = self.chosen(score) else {
            return Ok(Effect::Status("Select a note first".into()));
        };
        let mut has = Vec::new();
        for event in events {
            let e = event_ref(score, &section, &event)?;
            if !e.notes.is_empty() {
                let all = marks.iter().all(|a| e.articulations.contains(a));
                has.push((event, e.articulations.clone(), all));
            }
        }
        if has.is_empty() {
            return Ok(Effect::Status("Select a note first".into()));
        }
        let remove = has.iter().all(|h| h.2);
        let commands: Vec<Command> = has
            .iter()
            .flat_map(|(event, now, _)| {
                marks.iter().filter(|a| now.contains(a) == remove).map(|a| {
                    Command::ToggleArticulation {
                        section: section.clone(),
                        event: event.clone(),
                        articulation: *a,
                    }
                })
            })
            .collect();
        let out = doc.apply_all("Articulation", commands)?;
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    fn delete(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        if self.range.is_some() && !self.active {
            return self.clear_passage(doc);
        }
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let pieces = self.pieces_of(doc.score(), &section, &event);
        let event = pieces.first().cloned().unwrap_or(event);
        let prev = neighbour(doc.score(), &section, &event, false);
        let commands = pieces.into_iter().map(|event| Command::DeleteEvent {
            section: section.clone(),
            event,
        });
        let out = doc
            .apply_all("Delete", commands.collect::<Vec<_>>())?
            .pop()
            .unwrap_or_default();
        // In input, Backspace steps back like a typewriter.
        if self.active {
            if let Ok((_, at)) = locate(doc.score(), &section, &event) {
                if let Some(c) = &mut self.caret {
                    c.at = at;
                }
            } else if let Some(c) = &mut self.caret {
                let e_at = prev.as_ref().map(|(_, at, dur)| *at + *dur);
                c.at = e_at.unwrap_or(c.at);
            }
        }
        self.selected = prev.map(|(id, _, _)| (section, id));
        Ok(Effect::Edited(out))
    }

    /// Left and Right during note input: moves the caret to the next or
    /// previous note or rest, with Ctrl or Cmd to the next or previous bar. An
    /// empty bar is one rest. Where a second voice shows nothing, it stops on
    /// the beats. The note or rest at the caret is selected, or at the end of
    /// the section the last one.
    fn move_caret(&mut self, score: &Score, caret: &Caret, forward: bool, by_bar: bool) -> Effect {
        let Some(s) = score.sections.get(&caret.loc.section) else {
            return Effect::Unhandled;
        };
        let (staff, voice) = (&caret.loc.staff, caret.loc.voice);
        let events = rests::shown_events(s, staff, voice);
        let bars = bars::section_bars(s);
        let end = bars::section_length(s);
        let mut stops: Vec<Fraction> = bars.iter().map(|b| b.start).collect();
        stops.push(end);
        if !by_bar {
            stops.extend(events.iter().map(|e| e.1));
            // Retyping pitches goes from note to note.
            if !self.reinput {
                // Where a voice shows nothing, not even rests, its beats.
                let covered = |at: Fraction| events.iter().any(|e| e.1 <= at && at < e.1 + e.2);
                for bar in &bars {
                    stops.extend(beats(bar).into_iter().filter(|at| !covered(*at)));
                }
            }
        }
        let to = if forward {
            stops.into_iter().filter(|x| *x > caret.at).min()
        } else {
            stops.into_iter().filter(|x| *x < caret.at).max()
        };
        let Some(to) = to else {
            return Effect::State;
        };
        if let Some(c) = &mut self.caret {
            c.at = to;
        }
        self.accidental_off = false;
        self.chord_note = None;
        self.selected = events
            .iter()
            .rfind(|e| e.1 <= to && (to < e.1 + e.2 || to == end))
            .map(|e| (caret.loc.section.clone(), e.0.clone()));
        Effect::State
    }

    /// Left and Right: select the previous or next event in the voice (with
    /// Ctrl or Cmd, the first event of the previous or next bar).
    fn step_selection(
        &mut self,
        doc: &mut Document,
        forward: bool,
        by_bar: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        if self.active
            && let Some(caret) = self.caret.clone()
        {
            return Ok(self.move_caret(score, &caret, forward, by_bar));
        }
        if let Some((section, event)) = self.selected.clone() {
            let (loc, at) = locate(score, &section, &event)?;
            let s = &score.sections[&section];
            let voice = rests::shown_events(s, &loc.staff, loc.voice);
            let target = if by_bar {
                let (start, end) = edit::bar_at(s, at);
                let goal = if forward {
                    end
                } else {
                    edit::bar_at(s, start - Fraction::new(1, 1024).min(start)).0
                };
                let goal = if !forward && start == at && goal == start {
                    Fraction::ZERO
                } else {
                    goal
                };
                voice.into_iter().find(|e| e.1 >= goal)
            } else if forward {
                // From a grace note, its own main note comes next.
                let main = voice.iter().any(|e| e.0 == event);
                voice
                    .into_iter()
                    .find(|e| if main { e.1 > at } else { e.1 >= at })
            } else {
                voice.into_iter().rev().find(|e| e.1 < at)
            };
            if let Some((id, e_at, _)) = target {
                self.selected = Some((section.clone(), id));
                if let Some(c) = &mut self.caret {
                    c.loc = loc.clone();
                    c.at = e_at;
                }
                return Ok(Effect::State);
            }
            return Ok(Effect::State);
        }
        let step = self.value();
        if let Some(c) = &mut self.caret {
            c.at = if forward {
                c.at + step
            } else if c.at >= step {
                c.at - step
            } else {
                Fraction::ZERO
            };
            return Ok(Effect::State);
        }
        Ok(Effect::Unhandled)
    }

    /// Where an added object goes: the caret during input, else the start
    /// of the selection.
    pub fn position(&self, score: &Score) -> Option<(Loc, Fraction)> {
        if self.active
            && let Some(c) = &self.caret
        {
            return Some((c.loc.clone(), c.at));
        }
        if let Some(r) = &self.range {
            return Some((
                Loc {
                    section: r.section.clone(),
                    staff: r.staves.first()?.clone(),
                    voice: 0,
                },
                r.from,
            ));
        }
        if let Some((section, event)) = &self.selected {
            return locate(score, section, event).ok();
        }
        self.caret.as_ref().map(|c| (c.loc.clone(), c.at))
    }

    /// Retypes the pitch of the next note at or after the caret, keeping its
    /// rhythm. Rests are skipped.
    fn reinput_letter(&mut self, doc: &mut Document, letter: char) -> Result<Effect, EditError> {
        let Some(caret) = self.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        let step = step_of(letter).expect("a to g");
        let score = doc.score();
        let section = score
            .sections
            .get(&caret.loc.section)
            .ok_or_else(|| EditError::NoSection(caret.loc.section.clone()))?;
        let Some(e) = section
            .staves
            .get(&caret.loc.staff)
            .and_then(|c| c.voices.get(caret.loc.voice))
            .and_then(|v| {
                v.iter()
                    .find(|e| e.grace.is_none() && !e.notes.is_empty() && e.at >= caret.at)
            })
            .cloned()
        else {
            return Ok(Effect::Status("No more notes to re-input".into()));
        };
        let reference = self.last.unwrap_or_else(|| {
            e.notes.last().map_or_else(
                || self.middle(score, &caret.loc.staff),
                |n| self.to_shown(score, &caret.loc.staff, n.pitch),
            )
        });
        let pitch = self.in_octave(step, reference);
        let pitch = self.spell_letter(score, &caret.loc, e.at, pitch);
        let stored = self.to_stored(score, &caret.loc.staff, pitch);
        let voice = &section.staves[&caret.loc.staff].voices[caret.loc.voice];
        // Notes tied together are one note to retype.
        let pieces: Vec<notare_model::Event> = if self.profile.ties_make_one_note() {
            let i = voice.iter().position(|x| x.id == e.id).expect("found");
            edit::tied_chain(voice, i)
                .map(|k| voice[k].clone())
                .collect()
        } else {
            vec![e.clone()]
        };
        let end = pieces.last().map_or(e.at, |x| x.at + x.dur);
        let more = voice
            .iter()
            .any(|x| x.grace.is_none() && !x.notes.is_empty() && x.at >= end);
        let out = if pieces.len() > 1 {
            let commands = pieces.iter().map(|x| Command::SetPitches {
                section: caret.loc.section.clone(),
                event: x.id.clone(),
                pitches: vec![stored; x.notes.len()],
            });
            doc.apply_all("Change pitch", commands.collect::<Vec<_>>())?
                .into_iter()
                .next()
                .unwrap_or_default()
        } else if e.notes.len() == 1 {
            // One note keeps its tie.
            doc.apply(Command::SetPitches {
                section: caret.loc.section.clone(),
                event: e.id.clone(),
                pitches: vec![stored],
            })?
        } else {
            doc.apply(Command::PlaceEvent {
                loc: caret.loc.clone(),
                at: e.at,
                dur: e.dur,
                pitches: vec![stored],
                mode: EntryMode::Overwrite,
            })?
        };
        self.last = Some(pitch);
        self.selected = Some((caret.loc.section.clone(), e.id.clone()));
        if let Some(c) = &mut self.caret {
            c.at = end;
        }
        // Dorico's Lock Duration ends with the last note.
        if !more && self.profile.ties_make_one_note() {
            self.reinput = false;
        }
        Ok(Effect::Edited(out))
    }

    fn double_dot(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        self.dots = if self.dots == 2 { 0 } else { 2 };
        if self.active {
            return Ok(Effect::State);
        }
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::State);
        };
        let dur = event_ref(doc.score(), &section, &event)?.dur;
        let Some((base, dots)) = base_value(dur) else {
            return Ok(Effect::Status("This note's value can't take dots".into()));
        };
        let new = if dots == 2 {
            base
        } else {
            base + Fraction::new(base.num() * 3, base.den() * 4)
        };
        let out = doc.apply(Command::SetDuration {
            section,
            event,
            dur: new,
        })?;
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
        Ok(Effect::Edited(out))
    }

    /// A rest filling the whole bar at the caret (or the selection's bar).
    fn bar_rest(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let section = doc
            .score()
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let (mut start, mut end) = edit::bar_at(section, at);
        // Typing mid-bar, the bar rest goes in the next bar.
        if self.active && start != at {
            (start, end) = edit::bar_at(section, end);
        }
        let out = doc.apply(Command::PlaceEvent {
            loc: loc.clone(),
            at: start,
            dur: end - start,
            pitches: Vec::new(),
            mode: EntryMode::Overwrite,
        })?;
        if self.active
            && let Some(c) = &mut self.caret
        {
            c.at = end;
        }
        self.selected = out.event.clone();
        self.close_lines(doc)?;
        Ok(Effect::Edited(out))
    }

    /// Adds the sticky articulations to a note just typed.
    fn stick_articulations(
        &mut self,
        doc: &mut Document,
        section: &str,
        event: &str,
    ) -> Result<(), EditError> {
        for a in self.sticky_articulations.clone() {
            if !event_ref(doc.score(), section, event)?
                .articulations
                .contains(&a)
            {
                doc.apply_amend(Command::ToggleArticulation {
                    section: section.to_owned(),
                    event: event.to_owned(),
                    articulation: a,
                })?;
            }
        }
        Ok(())
    }
}

/// The plain value a duration is written from, and its dots (0 to 2).
fn base_value(dur: Fraction) -> Option<(Fraction, u8)> {
    let mut v = Fraction::new(4, 1);
    while v >= Fraction::new(1, 128) {
        let half = Fraction::new(v.num(), v.den() * 2);
        let quarter = Fraction::new(v.num(), v.den() * 4);
        if dur == v {
            return Some((v, 0));
        }
        if dur == v + half {
            return Some((v, 1));
        }
        if dur == v + half + quarter {
            return Some((v, 2));
        }
        v = half;
    }
    None
}

/// The next spelling of the same sound, stepping up through the letters
/// and preferring single sharps and flats (C♯, D♭, B♯…).
fn respell(p: Pitch) -> Pitch {
    let midi = p.midi();
    for limit in [1, 2] {
        for k in 1..7 {
            let step = STEPS[(p.step.index() + k).rem_euclid(7) as usize];
            for octave in [p.octave - 1, p.octave, p.octave + 1] {
                let natural = (i32::from(octave) + 1) * 12 + step.semitones();
                let alter = midi - natural;
                if alter.abs() <= limit {
                    return Pitch {
                        step,
                        alter: alter as i8,
                        octave,
                    };
                }
            }
        }
    }
    p
}

/// Every staff of the score, top to bottom.
fn all_staves(score: &Score) -> Vec<String> {
    score
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(|s| s.id.clone()))
        .collect()
}

fn event_ref<'a>(
    score: &'a Score,
    section: &str,
    event: &str,
) -> Result<&'a notare_model::Event, EditError> {
    let s = score
        .sections
        .get(section)
        .ok_or_else(|| EditError::NoSection(section.into()))?;
    let (staff, v, i) =
        edit::find_event(s, event).ok_or_else(|| EditError::NoEvent(event.into()))?;
    Ok(&s.staves[&staff].voices[v][i])
}

/// An event's staff, voice and position. The event can be a rest that only
/// fills a gap.
pub fn locate(score: &Score, section: &str, event: &str) -> Result<(Loc, Fraction), EditError> {
    if !score.sections.contains_key(section) {
        return Err(EditError::NoSection(section.into()));
    }
    let (staff, voice, at, _) =
        extent(score, section, event).ok_or_else(|| EditError::NoEvent(event.into()))?;
    Ok((
        Loc {
            section: section.into(),
            staff,
            voice,
        },
        at,
    ))
}

/// The previous or next non-grace event in the same voice: (id, at, dur).
fn neighbour(
    score: &Score,
    section: &str,
    event: &str,
    forward: bool,
) -> Option<(String, Fraction, Fraction)> {
    let s = score.sections.get(section)?;
    let (staff, v, i) = edit::find_event(s, event)?;
    let voice = &s.staves[&staff].voices[v];
    let pick = |e: &notare_model::Event| (e.id.clone(), e.at, e.dur);
    if forward {
        voice[i + 1..].iter().find(|e| e.grace.is_none()).map(pick)
    } else {
        voice[..i]
            .iter()
            .rev()
            .find(|e| e.grace.is_none())
            .map(pick)
    }
}
