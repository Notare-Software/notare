//! Note input: the Sibelius and Finale Simple Entry key maps.
//!
//! Both key maps drive the same [`Command`]s; they differ only in which key
//! does what. The editor turns its keyboard events into [`KeyPress`]es and
//! passes them to [`NoteInput::key`], along with the [`Document`].
//!
//! Pitches are typed as the player reads them. When the editor shows
//! instrument pitch, a note typed on a B-flat trumpet staff is stored a major
//! second lower, at concert pitch, like every other note in the file.

use notare_model::{
    Articulation, Clef, Fraction, Grace, Pitch, Score, Section, Step, Transposition,
};

use crate::edit::{self, Command, Document, EditError, EntryMode, Loc, Outcome};
use crate::transpose;

mod finale;
mod sibelius;

pub use finale::{ArticulationKey, parse_ratio};
pub use sibelius::{Clip, Gallery, PadLayout, Range, gallery_items, tuplet_ratio};

/// Which key map is in use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
    /// Sibelius: N starts input, the numeric Keypad picks durations and
    /// accidentals, A to G type notes, 1 to 9 add intervals.
    #[default]
    Sibelius,
    /// Finale Simple Entry, Full keyboard: the numeric keypad picks
    /// durations, A to G type notes, 1 to 8 add intervals.
    FinaleSimple,
    /// Finale Simple Entry, Laptop Set: 0 to 8 pick durations and F2 to F8
    /// add intervals.
    FinaleLaptop,
}

impl Profile {
    /// Every profile, in menu order.
    pub const ALL: [Profile; 3] = [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
    ];

    /// True for both of Finale's key sets.
    pub fn is_finale(self) -> bool {
        self != Profile::Sibelius
    }

    /// The name shown in Preferences.
    pub fn name(self) -> &'static str {
        match self {
            Profile::Sibelius => "Sibelius",
            Profile::FinaleSimple => "Finale Simple Entry, Full keyboard",
            Profile::FinaleLaptop => "Finale Simple Entry, Laptop Set",
        }
    }
}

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

/// Text the editor should ask for: these open a text box at the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum TextRequest {
    Lyric,
    ChordSymbol,
    Expression,
    Technique,
    RehearsalMark,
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
    /// The editor should open a text box.
    Request(TextRequest),
    /// The editor should ask for a tuplet's ratio, for
    /// [`NoteInput::custom_tuplet`].
    TupletRatio,
    /// The key did nothing useful here; show this in the status bar.
    Status(String),
    /// The editor should offer a list to pick from (clefs, lines and so on);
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
    /// Overwrite or Insert.
    pub mode: EntryMode,
    /// Show pitches as the player reads them (and type them that way).
    pub instrument_pitch: bool,
    /// Finale: the articulation key was pressed and the next letter picks one.
    pub articulation_key: Option<ArticulationKey>,
    /// Finale: articulations added to every note typed.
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
            last: None,
            pending_graces: Vec::new(),
        }
    }
}

/// Sibelius Keypad (first layout): 1 = 32nd up to 6 = whole.
fn sibelius_duration(digit: u8) -> Option<Fraction> {
    match digit {
        1 => Some(Fraction::new(1, 32)),
        2 => Some(Fraction::new(1, 16)),
        3 => Some(Fraction::new(1, 8)),
        4 => Some(Fraction::new(1, 4)),
        5 => Some(Fraction::new(1, 2)),
        6 => Some(Fraction::new(1, 1)),
        _ => None,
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
        self.articulation_key = None;
        self.sticky_articulations.clear();
        self.grace = None;
        self.pending_graces.clear();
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
        match self.try_key(doc, key) {
            Ok(effect) => effect,
            Err(e) => Effect::Status(e.to_string()),
        }
    }

    fn try_key(&mut self, doc: &mut Document, key: KeyPress) -> Result<Effect, EditError> {
        use KeyCode::*;
        let m = key.mods;
        // The letter after Finale's articulation key.
        if let Some(sticky) = self.articulation_key.take() {
            return self.pick_articulation(doc, key, sticky);
        }
        // Finale uses some of the text keys with Shift or Alt for its own
        // commands, or leaves them free.
        let text = m.command && !(self.profile.is_finale() && (m.shift || m.alt));
        // Shared by every profile.
        match key.code {
            Escape => {
                self.close_lines(doc)?;
                if self.active {
                    self.stop();
                } else {
                    self.selected = None;
                    self.range = None;
                    self.chord_note = None;
                }
                return Ok(Effect::State);
            }
            // Finale's layer keys are Shift+Alt; its Alt+1 to 8 change durations.
            Digit(v @ 1..=4) if m.alt && !m.command && m.shift == self.profile.is_finale() => {
                if let Some(c) = &mut self.caret {
                    c.loc.voice = usize::from(v - 1);
                }
                return Ok(Effect::State);
            }
            Letter('l') if text => return Ok(Effect::Request(TextRequest::Lyric)),
            Letter('k') if text => return Ok(Effect::Request(TextRequest::ChordSymbol)),
            Letter('e') if text => return Ok(Effect::Request(TextRequest::Expression)),
            Letter('t') if text => return Ok(Effect::Request(TextRequest::Technique)),
            Letter('r') if text => return Ok(Effect::Request(TextRequest::RehearsalMark)),
            Delete | Backspace if !m.command => return self.delete(doc),
            Left | Right
                if !m.alt && !(m.shift && (self.profile == Profile::Sibelius || !self.active)) =>
            {
                let forward = key.code == Right;
                return self.step_selection(doc, forward, m.command);
            }
            _ => {}
        }
        match self.profile {
            Profile::Sibelius => self.sibelius(doc, key),
            Profile::FinaleSimple | Profile::FinaleLaptop => self.finale(doc, key),
        }
    }

    /// The Sibelius key map before Phase 2.6, still reached for the keys it
    /// shares with [`NoteInput::sibelius`].
    fn sibelius_core(&mut self, doc: &mut Document, key: KeyPress) -> Result<Effect, EditError> {
        use KeyCode::*;
        let m = key.mods;
        match key.code {
            Letter('n') if !m.command && !m.alt && !m.shift => {
                if self.active {
                    self.stop();
                } else if let Some(caret) = self.caret_from_selection(doc.score()) {
                    self.start(caret);
                } else {
                    return Ok(Effect::Status("Select a note or a bar first".into()));
                }
                Ok(Effect::State)
            }
            Letter(c @ 'a'..='g') if !m.command && !m.alt => {
                if m.shift {
                    // Shift+letter adds the note to the chord.
                    return self.add_letter(doc, c);
                }
                self.type_letter(doc, c)
            }
            Pad(pad) => self.sibelius_pad(doc, pad),
            Digit(d @ 1..=9) if !m.command && !m.alt => self.interval(doc, d, !m.shift),
            Up | Down if m.command => {
                self.move_pitch(doc, if key.code == Up { 7 } else { -7 }, false)
            }
            Up | Down => self.move_pitch(doc, if key.code == Up { 1 } else { -1 }, false),
            PageUp | PageDown if m.shift => {
                self.chromatic(doc, if key.code == PageUp { 1 } else { -1 })
            }
            _ => Ok(Effect::Unhandled),
        }
    }

    // ---- Actions shared by both key maps ----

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
        let step = step_of(letter).expect("a to g");
        let score = doc.score();
        let section = score
            .sections
            .get(&caret.loc.section)
            .ok_or_else(|| EditError::NoSection(caret.loc.section.clone()))?;
        let reference = self
            .last
            .unwrap_or_else(|| self.middle(score, &caret.loc.staff));
        let mut pitch = nearest(step, reference);
        let fifths = self.shown_key(score, section, &caret.loc.staff, caret.at);
        pitch.alter = self.accidental.take().unwrap_or(key_alter(fifths, step));
        if let Some(kind) = self.grace {
            return self.type_grace(doc, &caret, pitch, kind);
        }
        self.place_pitch(doc, pitch)
    }

    /// Writes a shown pitch at the caret with the chosen duration.
    fn place_pitch(&mut self, doc: &mut Document, shown: Pitch) -> Result<Effect, EditError> {
        let Some(caret) = self.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        let stored = self.to_stored(doc.score(), &caret.loc.staff, shown);
        let sticky = self.sticky_tuplet(doc, &caret)?;
        let dur = self.entry_value(doc.score(), &caret);
        let command = Command::PlaceEvent {
            loc: caret.loc.clone(),
            at: caret.at,
            dur,
            pitches: vec![stored],
            mode: self.mode,
        };
        let out = if sticky {
            doc.apply_amend(command)?
        } else {
            doc.apply(command)?
        };
        self.last = Some(shown);
        self.after_entry(&caret, &out);
        if let Some((section, event)) = &out.event {
            self.flush_graces(doc, section, event)?;
            self.extend_lines(doc, section, event)?;
            self.stick_articulations(doc, section, event)?;
        }
        Ok(Effect::Edited(out))
    }

    /// The value to enter at the caret: the chosen value, or the tuplet
    /// member's value inside a tuplet.
    fn entry_value(&self, score: &Score, caret: &Caret) -> Fraction {
        let member = score.sections.get(&caret.loc.section).and_then(|s| {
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
        });
        member.unwrap_or_else(|| self.value())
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
        let command = Command::PlaceEvent {
            loc: caret.loc.clone(),
            at: caret.at,
            dur,
            pitches: Vec::new(),
            mode: self.mode,
        };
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
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::State);
        };
        let out = doc.apply(Command::SetDuration {
            section,
            event,
            dur,
        })?;
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
        Ok(Effect::Edited(out))
    }

    /// Chooses a duration from a button: the next note's during input, else
    /// the selected note's.
    pub fn choose_duration(&mut self, doc: &mut Document, dur: Fraction) -> Effect {
        self.set_duration(doc, dur)
            .unwrap_or_else(|e| Effect::Status(e.to_string()))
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

    fn accidental(&mut self, doc: &mut Document, alter: i8) -> Result<Effect, EditError> {
        if self.active && self.profile == Profile::Sibelius {
            // Sibelius: choose the accidental, then type the note.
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

    /// Rewrites every note of the selected event, working in shown pitch.
    fn edit_selected_pitches(
        &mut self,
        doc: &mut Document,
        f: impl Fn(Pitch, i8) -> Pitch,
    ) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let score = doc.score();
        let (loc, at) = locate(score, &section, &event)?;
        let s = &score.sections[&section];
        let fifths = self.shown_key(score, s, &loc.staff, at);
        let e = event_ref(score, &section, &event)?;
        if e.notes.is_empty() {
            return Ok(Effect::Status("A rest has no pitch".into()));
        }
        // With one note of a chord chosen (Alt+Up and Down), only it changes.
        let only = self
            .chord_note
            .as_ref()
            .filter(|(id, i)| *id == event && *i < e.notes.len())
            .map(|(_, i)| *i);
        let new: Vec<Pitch> = e
            .notes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                if only.is_some_and(|o| o != i) {
                    return n.pitch;
                }
                let shown = self.to_shown(score, &loc.staff, n.pitch);
                self.to_stored(score, &loc.staff, f(shown, fifths))
            })
            .collect();
        let moved = only.map(|i| new[i]);
        let out = doc.apply(Command::SetPitches {
            section,
            event: event.clone(),
            pitches: new.clone(),
        })?;
        if let Some(p) = new.last() {
            self.last = Some(self.to_shown(doc.score(), &loc.staff, *p));
        }
        // The chord is kept sorted, so the chosen note may have moved.
        if let (Some(p), Some((_, i))) = (moved, self.chord_note.as_mut())
            && let Ok(e) = event_ref(doc.score(), &loc.section, &event)
            && let Some(at) = e.notes.iter().position(|n| n.pitch == p)
        {
            *i = at;
        }
        Ok(Effect::Edited(out))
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
        let mut pitch = nearest(step, reference);
        let fifths = self.shown_key(score, &score.sections[&section], &loc.staff, at);
        pitch.alter = key_alter(fifths, step);
        let dur = e.dur;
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
        let mut pitch = nearest(step, reference);
        let fifths = self.shown_key(score, &score.sections[&section], &loc.staff, at);
        pitch.alter = key_alter(fifths, step);
        let stored = self.to_stored(score, &loc.staff, pitch);
        let out = doc.apply(Command::AddPitch {
            section,
            event,
            pitch: stored,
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
        let stored = self.to_stored(score, &loc.staff, pitch);
        let out = doc.apply(Command::AddPitch {
            section,
            event,
            pitch: stored,
        })?;
        Ok(Effect::Edited(out))
    }

    fn tie(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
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

    fn grace_before(&mut self, doc: &mut Document, kind: Grace) -> Result<Effect, EditError> {
        // A grace note goes before the selected note, a step above it.
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Status(
                "Select the note the grace note leads into".into(),
            ));
        };
        let score = doc.score();
        let (loc, at) = locate(score, &section, &event)?;
        let e = event_ref(score, &section, &event)?;
        let Some(top) = e.notes.last() else {
            return Ok(Effect::Status("A grace note leads into a note".into()));
        };
        let fifths = self.shown_key(score, &score.sections[&section], &loc.staff, at);
        let shown = diatonic_shift(self.to_shown(score, &loc.staff, top.pitch), 1, fifths);
        let pitch = self.to_stored(score, &loc.staff, shown);
        let out = doc.apply(Command::AddGrace {
            section,
            event,
            pitch,
            dur: Fraction::new(1, 8),
            kind,
        })?;
        if out.event.is_some() {
            self.selected = out.event.clone();
        }
        Ok(Effect::Edited(out))
    }

    /// Starts a tuplet: the note just typed becomes the first of a tuplet of
    /// its value, as with Sibelius's Ctrl+3 and Finale's 9. With no note just
    /// typed, a tuplet of the chosen value starts at the caret.
    fn make_tuplet(&mut self, doc: &mut Document, ratio: [u32; 2]) -> Result<Effect, EditError> {
        let Some(caret) = self.caret.clone() else {
            return Ok(Effect::Unhandled);
        };
        // The note just typed, ending at the caret.
        let just_typed = self.selected.clone().and_then(|(section, event)| {
            let e = event_ref(doc.score(), &section, &event).ok()?;
            (self.active && section == caret.loc.section && e.at + e.dur == caret.at).then(|| {
                (
                    e.at,
                    e.dur,
                    e.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(),
                )
            })
        });
        let (at, unit, pitches) = match just_typed {
            Some((at, dur, pitches)) => (at, dur, pitches),
            _ => (caret.at, self.value(), Vec::new()),
        };
        // Lines on the note (a slur being drawn) move to its first member.
        let old = self.selected.clone().filter(|_| !pitches.is_empty());
        let lines: Vec<notare_model::Line> = old
            .as_ref()
            .and_then(|(section, id)| {
                let s = doc.score().sections.get(section)?;
                Some(
                    s.lines
                        .iter()
                        .filter(|l| l.from == *id || l.to == *id)
                        .cloned()
                        .collect(),
                )
            })
            .unwrap_or_default();
        let out = doc.apply(Command::PlaceTuplet {
            loc: caret.loc.clone(),
            at,
            unit,
            ratio,
        })?;
        self.last_ratio = Some(ratio);
        let mut next = at;
        if !pitches.is_empty() {
            // Put the typed note back as the first member.
            let each = Fraction::new(
                unit.num() * i64::from(ratio[1]),
                unit.den() * i64::from(ratio[0]),
            );
            let o = doc.apply_amend(Command::PlaceEvent {
                loc: caret.loc.clone(),
                at,
                dur: each,
                pitches,
                mode: EntryMode::Overwrite,
            })?;
            self.selected = o.event.clone();
            next = at + each;
            if let (Some((section, old)), Some((_, new))) = (&old, &o.event) {
                self.carry_lines(doc, section, old, new, lines)?;
            }
        }
        if let Some(c) = &mut self.caret {
            c.at = next;
        }
        Ok(Effect::Edited(out))
    }

    /// Puts back lines that ended on an event a command replaced, on the
    /// event that took its place, keeping open lines open.
    fn carry_lines(
        &mut self,
        doc: &mut Document,
        section: &str,
        old: &str,
        new: &str,
        lines: Vec<notare_model::Line>,
    ) -> Result<(), EditError> {
        for l in lines {
            let still = doc
                .score()
                .sections
                .get(section)
                .is_some_and(|s| s.lines.iter().any(|x| x.id == l.id));
            if still {
                continue;
            }
            let swap = |id: &str| {
                if id == old {
                    new.to_owned()
                } else {
                    id.to_owned()
                }
            };
            let out = doc.apply_amend(Command::AddLine {
                section: section.to_owned(),
                kind: l.line_type.clone(),
                from: swap(&l.from),
                to: swap(&l.to),
            })?;
            if let Some(id) = out.id {
                for open in &mut self.open_lines {
                    if open.0 == section && open.1 == l.id {
                        open.1 = id.clone();
                    }
                }
            }
        }
        Ok(())
    }

    fn delete(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        if self.range.is_some() && !self.active {
            return self.clear_passage(doc);
        }
        let Some((section, event)) = self.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let prev = neighbour(doc.score(), &section, &event, false);
        let out = doc.apply(Command::DeleteEvent {
            section: section.clone(),
            event: event.clone(),
        })?;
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

    /// Left and Right: select the previous or next event in the voice (with
    /// Ctrl or Cmd, the first event of the previous or next bar).
    fn step_selection(
        &mut self,
        doc: &mut Document,
        forward: bool,
        by_bar: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        if let Some((section, event)) = self.selected.clone() {
            let (loc, at) = locate(score, &section, &event)?;
            let s = &score.sections[&section];
            let voice = &s.staves[&loc.staff].voices[loc.voice];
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
                voice.iter().find(|e| e.grace.is_none() && e.at >= goal)
            } else {
                neighbour(score, &section, &event, forward)
                    .and_then(|(id, _, _)| voice.iter().find(|e| e.id == id))
            };
            if let Some(e) = target {
                let (id, e_at, e_dur) = (e.id.clone(), e.at, e.dur);
                self.selected = Some((section.clone(), id));
                if let Some(c) = &mut self.caret {
                    c.loc = loc.clone();
                    c.at = if forward { e_at + e_dur } else { e_at };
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

/// An event's staff, voice and position.
pub fn locate(score: &Score, section: &str, event: &str) -> Result<(Loc, Fraction), EditError> {
    let s = score
        .sections
        .get(section)
        .ok_or_else(|| EditError::NoSection(section.into()))?;
    let (staff, voice, i) =
        edit::find_event(s, event).ok_or_else(|| EditError::NoEvent(event.into()))?;
    let at = s.staves[&staff].voices[voice][i].at;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::{self, Template};
    use KeyCode::*;

    fn press(input: &mut NoteInput, doc: &mut Document, keys: &[KeyPress]) {
        for &k in keys {
            let effect = input.key(doc, k);
            assert!(
                !matches!(effect, Effect::Status(_) | Effect::Unhandled),
                "{k:?}: {effect:?}"
            );
        }
    }

    fn k(code: KeyCode) -> KeyPress {
        KeyPress::plain(code)
    }

    fn shift(code: KeyCode) -> KeyPress {
        KeyPress::with(
            code,
            Mods {
                shift: true,
                ..Default::default()
            },
        )
    }

    fn cmd(code: KeyCode) -> KeyPress {
        KeyPress::with(
            code,
            Mods {
                command: true,
                ..Default::default()
            },
        )
    }

    fn letters(s: &str) -> Vec<KeyPress> {
        s.chars().map(|c| k(Letter(c))).collect()
    }

    fn start(doc: &Document, input: &mut NoteInput, staff: &str) {
        let section = doc.score().arrangement[0].section_id.clone();
        input.start(Caret {
            loc: Loc {
                section,
                staff: staff.into(),
                voice: 0,
            },
            at: Fraction::ZERO,
            pitch: None,
        });
    }

    fn pitches(doc: &Document, staff: &str, voice: usize) -> Vec<(String, Fraction)> {
        let score = doc.score();
        let s = &score.sections[&score.arrangement[0].section_id];
        s.staves[staff].voices[voice]
            .iter()
            .map(|e| {
                let names: Vec<String> = e
                    .notes
                    .iter()
                    .map(|n| {
                        format!(
                            "{}{}",
                            transpose::format_note_name(n.pitch.step, n.pitch.alter),
                            n.pitch.octave
                        )
                    })
                    .collect();
                let name = if names.is_empty() {
                    "r".into()
                } else {
                    names.join("+")
                };
                (name, e.dur)
            })
            .collect()
    }

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    #[test]
    fn sibelius_letters_take_the_nearest_octave_and_the_key() {
        let mut doc = Document::new(bare(Template::LeadSheet));
        doc.short_last_bars = true;
        let section = doc.score().arrangement[0].section_id.clone();
        doc.apply(Command::SetKey { section, fifths: 1 }).unwrap();
        let mut input = NoteInput::default();
        start(&doc, &mut input, "s-voice");
        // Quarter notes G A B C D, F (sharp from the key), then an
        // eighth-note E and a dotted quarter with a flat.
        press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(4)))]);
        press(&mut input, &mut doc, &letters("gabcdf"));
        press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(3)))]);
        press(&mut input, &mut doc, &letters("e"));
        press(
            &mut input,
            &mut doc,
            &[
                k(Pad(PadKey::Digit(4))),
                k(Pad(PadKey::Dot)),
                k(Pad(PadKey::Digit(9))),
            ],
        );
        press(&mut input, &mut doc, &letters("b"));
        let got = pitches(&doc, "s-voice", 0);
        let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["G4", "A4", "B4", "C5", "D5", "F#5", "E5", "Bb4"]);
        assert_eq!(got[6].1, f(1, 8));
        assert_eq!(got[7].1, f(3, 8));
        assert!(input.selected.is_some());
    }

    #[test]
    fn sibelius_chords_ties_rests_and_octaves() {
        let mut doc = Document::new(bare(Template::LeadSheet));
        doc.short_last_bars = true;
        let mut input = NoteInput::default();
        start(&doc, &mut input, "s-voice");
        press(&mut input, &mut doc, &letters("c"));
        // A third above C, then a third above that: a C major triad.
        press(&mut input, &mut doc, &[k(Digit(3)), k(Digit(3))]);
        // Tie it, then the same chord again by typing C and adding E and G.
        press(&mut input, &mut doc, &[k(Pad(PadKey::Enter))]);
        press(&mut input, &mut doc, &letters("c"));
        press(
            &mut input,
            &mut doc,
            &[shift(Letter('e')), shift(Letter('g'))],
        );
        // A rest, then a C an octave up.
        press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(0)))]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[cmd(Up)]);
        let got = pitches(&doc, "s-voice", 0);
        let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
        // The rest is written once (r) and voice 1 is complete.
        assert_eq!(names, ["C5+E5+G5", "C5+E5+G5", "r", "C6"]);
        let s = &doc.score().sections[&doc.score().arrangement[0].section_id];
        assert!(s.staves["s-voice"].voices[0][0].notes.iter().all(|n| n.tie));
        // Undo takes back the octave.
        doc.undo();
        assert_eq!(pitches(&doc, "s-voice", 0)[3].0, "C5");
    }

    #[test]
    fn sibelius_triplets_and_voices() {
        let mut doc = Document::new(bare(Template::LeadSheet));
        doc.short_last_bars = true;
        let mut input = NoteInput::default();
        start(&doc, &mut input, "s-voice");
        press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(3)))]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[cmd(Digit(3))]);
        press(&mut input, &mut doc, &letters("de"));
        press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(5)))]);
        press(&mut input, &mut doc, &letters("f"));
        let got = pitches(&doc, "s-voice", 0);
        assert_eq!(got[0], ("C5".into(), f(1, 12)));
        assert_eq!(got[2], ("E5".into(), f(1, 12)));
        assert_eq!(got[3], ("F5".into(), f(1, 2)));
        let s = &doc.score().sections[&doc.score().arrangement[0].section_id];
        assert_eq!(s.staves["s-voice"].tuplets.len(), 1);

        // Voice 2 from the start of the bar.
        let alt2 = KeyPress::with(
            Digit(2),
            Mods {
                alt: true,
                ..Default::default()
            },
        );
        press(&mut input, &mut doc, &[alt2]);
        input.caret.as_mut().unwrap().at = Fraction::ZERO;
        input.last = None;
        press(&mut input, &mut doc, &[k(Pad(PadKey::Digit(6)))]);
        press(&mut input, &mut doc, &letters("c"));
        let v2 = pitches(&doc, "s-voice", 1);
        assert_eq!(v2, vec![("C5".to_string(), f(1, 1))]);
        let issues = notare_model::validate(doc.score());
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn transposing_instruments_are_typed_as_written() {
        let mut score = bare(Template::Blank);
        let tpt = templates::instrument("Trumpet in Bb").unwrap();
        edit::apply(&mut score, Command::AddInstrument { instrument: tpt }).unwrap();
        let mut doc = Document::new(score);
        doc.short_last_bars = true;
        let mut input = NoteInput::default();
        start(&doc, &mut input, "s-trumpet-in-bb");
        press(&mut input, &mut doc, &letters("d"));
        // Written D sounds C.
        assert_eq!(pitches(&doc, "s-trumpet-in-bb", 0)[0].0, "C5");
        // In concert pitch, the same key types a D.
        input.instrument_pitch = false;
        input.last = None;
        press(&mut input, &mut doc, &letters("d"));
        assert_eq!(pitches(&doc, "s-trumpet-in-bb", 0)[1].0, "D5");
    }

    fn finale(profile: Profile) -> (Document, NoteInput) {
        let (doc, mut input) = lead_sheet();
        input.profile = profile;
        (doc, input)
    }

    fn event(doc: &Document, i: usize) -> &notare_model::Event {
        &section_of(doc).staves["s-voice"].voices[0][i]
    }

    #[test]
    fn finale_full_keyboard() {
        let (mut doc, mut input) = finale(Profile::FinaleSimple);
        // Keypad 6 is a half; 5 a quarter, sharpened with =; 4 an eighth,
        // dotted after it is typed.
        press(&mut input, &mut doc, &[pad(6), k(Letter('e'))]);
        press(&mut input, &mut doc, &[pad(5), k(Letter('f'))]);
        press(&mut input, &mut doc, &[k(Symbol('='))]);
        press(&mut input, &mut doc, &[pad(4), k(Letter('g'))]);
        press(&mut input, &mut doc, &[k(Symbol('.'))]);
        // The number row adds a third above; T ties; keypad 0 is a rest.
        press(&mut input, &mut doc, &[k(Digit(3)), k(Letter('t'))]);
        press(&mut input, &mut doc, &[pad(3), pad(0)]);
        // Enter types at the caret's height: down a step from B4 is A4.
        press(&mut input, &mut doc, &[k(Down), k(Enter)]);
        let got = pitches(&doc, "s-voice", 0);
        let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["E5", "F#5", "G5+B5", "r", "A4"]);
        assert_eq!(got[2].1, f(3, 16));
        assert_eq!(got[3].1, f(1, 16));
        // Without a selection the number row says where durations are.
        input.selected = None;
        assert!(matches!(
            input.key(&mut doc, k(Digit(5))),
            Effect::Status(_)
        ));
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn finale_laptop_set() {
        let (mut doc, mut input) = finale(Profile::FinaleLaptop);
        // 0 to 8 pick durations; F2 to F8 and Shift+F2 to F9 add intervals.
        press(&mut input, &mut doc, &[k(Digit(0)), k(Letter('c'))]);
        press(&mut input, &mut doc, &[k(Digit(1)), k(Letter('d')), k(Tab)]);
        press(&mut input, &mut doc, &[k(Digit(5)), k(Letter('c'))]);
        press(&mut input, &mut doc, &[k(F(6)), shift(F(3))]);
        press(&mut input, &mut doc, &[mods(F(9), true, true, false)]);
        let got = pitches(&doc, "s-voice", 0);
        assert_eq!(got[0].1, f(1, 128));
        assert_eq!(got[1].1, f(1, 64));
        assert_eq!(got[3].0, "A4+C5+A5+B6");
        // = and - go by half steps; Alt+= and Alt+- set a sharp and a flat.
        press(&mut input, &mut doc, &[k(Letter('g')), k(Symbol('='))]);
        assert_eq!(names(&doc, "s-voice", 0)[4], "G#4");
        press(&mut input, &mut doc, &[k(Symbol('-')), k(Symbol('-'))]);
        assert_eq!(names(&doc, "s-voice", 0)[4], "Gb4");
        press(
            &mut input,
            &mut doc,
            &[mods(Symbol('='), false, false, true)],
        );
        assert_eq!(names(&doc, "s-voice", 0)[4], "G#4");
        // The numeric keypad is not part of this set.
        assert_eq!(input.key(&mut doc, pad(5)), Effect::Unhandled);
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn finale_changes_the_note_just_typed() {
        let (mut doc, mut input) = finale(Profile::FinaleSimple);
        let alt = |code| mods(code, false, false, true);
        press(&mut input, &mut doc, &letters("c"));
        // Alt+A then S; the staccato survives Alt+4, and the caret follows.
        assert!(matches!(
            input.key(&mut doc, alt(Letter('a'))),
            Effect::Status(_)
        ));
        press(&mut input, &mut doc, &[k(Letter('s')), alt(Digit(4))]);
        assert_eq!(event(&doc, 0).articulations, [Articulation::Staccato]);
        assert_eq!(event(&doc, 0).dur, f(1, 8));
        assert_eq!(input.caret.as_ref().unwrap().at, f(1, 8));
        assert_eq!(input.duration, f(1, 4), "the next note keeps its value");
        press(&mut input, &mut doc, &[pad(4), k(Letter('c'))]);
        // Shift+T ties back.
        press(&mut input, &mut doc, &[shift(Letter('t'))]);
        assert!(event(&doc, 0).notes[0].tie);
        // / breaks the automatic beam, joins it again; Shift+/ clears it.
        press(&mut input, &mut doc, &[k(Symbol('/'))]);
        assert_eq!(event(&doc, 1).beam, Some(notare_model::BeamMode::Start));
        press(&mut input, &mut doc, &[k(Symbol('/'))]);
        assert_eq!(event(&doc, 1).beam, Some(notare_model::BeamMode::Middle));
        press(&mut input, &mut doc, &[shift(Symbol('?'))]);
        assert_eq!(event(&doc, 1).beam, None);
        // L flips the stem, Shift+L clears it.
        press(&mut input, &mut doc, &[k(Letter('l'))]);
        assert!(event(&doc, 1).stem.is_some());
        press(&mut input, &mut doc, &[shift(Letter('l'))]);
        assert!(event(&doc, 1).stem.is_none());
        // Double accidentals, and \ and Alt+E respell.
        press(&mut input, &mut doc, &[shift(Symbol('+'))]);
        assert_eq!(names(&doc, "s-voice", 0)[1], "C##5");
        press(&mut input, &mut doc, &[shift(Symbol('_'))]);
        assert_eq!(names(&doc, "s-voice", 0)[1], "Cbb5");
        press(&mut input, &mut doc, &[k(Symbol('=')), k(Symbol('\\'))]);
        assert_eq!(names(&doc, "s-voice", 0)[1], "Db5");
        press(&mut input, &mut doc, &[alt(Letter('e'))]);
        assert_eq!(names(&doc, "s-voice", 0)[1], "C#5");
        // 9 makes the note just typed the first of a triplet.
        press(&mut input, &mut doc, &[k(Letter('d')), k(Digit(9))]);
        press(&mut input, &mut doc, &letters("ef"));
        assert_eq!(names(&doc, "s-voice", 0)[2..5], ["D5", "E5", "F5"]);
        assert_eq!(section_of(&doc).staves["s-voice"].tuplets.len(), 1);
        // Alt+9 asks for a ratio.
        assert_eq!(input.key(&mut doc, alt(Digit(9))), Effect::TupletRatio);
        press(&mut input, &mut doc, &letters("g"));
        assert!(matches!(
            input.custom_tuplet(&mut doc, [5, 4]),
            Effect::Edited(_)
        ));
        assert_eq!(section_of(&doc).staves["s-voice"].tuplets[1].ratio, [5, 4]);
        // Keys that need file format v2 do nothing.
        for key in [k(Letter('h')), cmd(Letter('f')), alt(Symbol('/'))] {
            assert_eq!(input.key(&mut doc, key), Effect::Unhandled, "{key:?}");
        }
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn finale_graces_layers_and_sticky_articulations() {
        let (mut doc, mut input) = finale(Profile::FinaleSimple);
        let alt = |code| mods(code, false, false, true);
        // Alt+G: the D becomes a grace note on the next note typed.
        press(&mut input, &mut doc, &[k(Letter('d')), alt(Letter('g'))]);
        press(&mut input, &mut doc, &letters("c"));
        assert_eq!(names(&doc, "s-voice", 0), ["D5", "C5"]);
        assert!(event(&doc, 0).grace.is_some());
        assert_eq!(event(&doc, 1).at, Fraction::ZERO);
        // A dot keeps the grace note.
        press(&mut input, &mut doc, &[k(Symbol('.'))]);
        assert_eq!(names(&doc, "s-voice", 0), ["D5", "C5"]);
        assert_eq!(event(&doc, 1).dur, f(3, 8));
        // Sticky accents, until the same keys turn them off.
        let sticky = mods(Letter('a'), true, true, true);
        let _ = input.key(&mut doc, sticky);
        press(&mut input, &mut doc, &letters("aef"));
        let _ = input.key(&mut doc, sticky);
        press(&mut input, &mut doc, &letters("ag"));
        let accents: Vec<bool> = section_of(&doc).staves["s-voice"].voices[0]
            .iter()
            .map(|e| !e.articulations.is_empty())
            .collect();
        // The last G crosses the barline as two tied notes.
        assert_eq!(accents, [false, true, true, true, false, false]);
        // Shift+Alt+2 is the second voice.
        press(&mut input, &mut doc, &[mods(Digit(2), true, false, true)]);
        assert_eq!(input.caret.as_ref().unwrap().loc.voice, 1);
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn finale_duration_commits_and_staff_moves() {
        let mut doc = Document::new(bare(Template::ChoirSatb));
        doc.short_last_bars = true;
        let mut input = NoteInput {
            profile: Profile::FinaleSimple,
            duration_commits: true,
            ..Default::default()
        };
        start(&doc, &mut input, "s-soprano");
        // Up and a number enter music with no letters.
        press(&mut input, &mut doc, &[k(Up), pad(5), k(Up), pad(4)]);
        let got = pitches(&doc, "s-soprano", 0);
        assert_eq!(got, [("C5".into(), f(1, 4)), ("D5".into(), f(1, 8))]);
        // Ctrl+Down goes to the staff below, at the same place.
        press(&mut input, &mut doc, &[cmd(Down)]);
        let caret = input.caret.clone().unwrap();
        assert_eq!((caret.loc.staff.as_str(), caret.at), ("s-alto", f(3, 8)));
        // Outside input, arrows move the selected note and Shift extends.
        press(&mut input, &mut doc, &[k(Escape)]);
        let section = doc.score().arrangement[0].section_id.clone();
        let first = section_of(&doc).staves["s-soprano"].voices[0][0].id.clone();
        input.selected = Some((section, first));
        press(&mut input, &mut doc, &[k(Up)]);
        assert_eq!(names(&doc, "s-soprano", 0)[0], "D5");
        press(&mut input, &mut doc, &[shift(Right), shift(Down)]);
        let r = input.range.clone().unwrap();
        assert_eq!((r.to, r.staves.len()), (f(3, 8), 2));
    }

    #[test]
    fn tuplet_ratios_are_parsed() {
        assert_eq!(parse_ratio("5:4"), Some([5, 4]));
        assert_eq!(parse_ratio(" 7 : 8 "), Some([7, 8]));
        assert_eq!(parse_ratio("6"), Some([6, 4]));
        for bad in ["", "1", "4:4", "3:0", "300", "x:2"] {
            assert_eq!(parse_ratio(bad), None, "{bad}");
        }
    }

    #[test]
    fn editing_outside_note_input() {
        let mut doc = Document::new(bare(Template::LeadSheet));
        doc.short_last_bars = true;
        let mut input = NoteInput::default();
        start(&doc, &mut input, "s-voice");
        press(&mut input, &mut doc, &letters("cde"));
        press(&mut input, &mut doc, &[k(Escape)]);
        assert!(!input.active);
        // Left selects D; Up moves it to E; Keypad 5 makes it a half note,
        // which writes over the E after it.
        press(
            &mut input,
            &mut doc,
            &[k(Left), k(Up), k(Pad(PadKey::Digit(5)))],
        );
        let names: Vec<_> = pitches(&doc, "s-voice", 0)
            .into_iter()
            .map(|(n, d)| format!("{n}/{d}"))
            .collect();
        assert_eq!(names, ["C5/1/4", "E5/1/2"]);
        // A letter retypes the selection and starts note input after it;
        // Escape stops input and Delete removes the selection.
        press(&mut input, &mut doc, &letters("a"));
        assert_eq!(pitches(&doc, "s-voice", 0)[1].0, "A5");
        assert!(input.active);
        assert_eq!(input.caret.as_ref().unwrap().at, Fraction::new(3, 4));
        press(&mut input, &mut doc, &[k(Escape), k(Delete)]);
        assert_eq!(pitches(&doc, "s-voice", 0).len(), 1);
        assert_eq!(input.selected.as_ref().unwrap().1, "e1");
        // Grace note before C: `;` in Sibelius (Ctrl+G is Find next).
        press(&mut input, &mut doc, &[k(Symbol(';'))]);
        let v = pitches(&doc, "s-voice", 0);
        assert_eq!(v[0].0, "D5");
        let issues = notare_model::validate(doc.score());
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn key_alterations() {
        assert_eq!(key_alter(2, Step::C), 1);
        assert_eq!(key_alter(2, Step::G), 0);
        assert_eq!(key_alter(-3, Step::A), -1);
        assert_eq!(key_alter(-3, Step::D), 0);
        let b4 = Pitch {
            step: Step::B,
            alter: 0,
            octave: 4,
        };
        assert_eq!(nearest(Step::C, b4).octave, 5);
        assert_eq!(nearest(Step::F, b4).octave, 4);
        assert_eq!(nearest(Step::E, b4).octave, 5);
    }

    // ---- Phase 2.6: the Sibelius keys ----

    fn mods(code: KeyCode, shift: bool, command: bool, alt: bool) -> KeyPress {
        KeyPress::with(
            code,
            Mods {
                shift,
                command,
                alt,
            },
        )
    }

    fn pad(d: u8) -> KeyPress {
        k(Pad(PadKey::Digit(d)))
    }

    fn names(doc: &Document, staff: &str, voice: usize) -> Vec<String> {
        pitches(doc, staff, voice)
            .into_iter()
            .map(|p| p.0)
            .collect()
    }

    /// A new score without the empty bars a new section starts with, so the
    /// tests see only what they type.
    fn bare(template: Template) -> notare_model::Score {
        let mut score = templates::new_score(template, "T");
        for section in score.sections.values_mut() {
            section.staves.values_mut().for_each(|c| c.voices.clear());
        }
        score
    }

    fn section_of(doc: &Document) -> &Section {
        &doc.score().sections[&doc.score().arrangement[0].section_id]
    }

    fn lead_sheet() -> (Document, NoteInput) {
        let mut doc = Document::new(bare(Template::LeadSheet));
        doc.short_last_bars = true;
        let mut input = NoteInput {
            mac_keypad: false,
            ..NoteInput::default()
        };
        start(&doc, &mut input, "s-voice");
        (doc, input)
    }

    #[test]
    fn r_repeats_the_note_and_ctrl_numbers_make_tuplets() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[k(Letter('r')), k(Letter('r'))]);
        assert_eq!(names(&doc, "s-voice", 0), ["C5", "C5", "C5"]);
        assert_eq!(input.caret.as_ref().unwrap().at, f(3, 4));
        // Ctrl+5 turns the quarter just typed into the first of a quintuplet.
        press(&mut input, &mut doc, &letters("d"));
        press(&mut input, &mut doc, &[cmd(Digit(5))]);
        let s = section_of(&doc);
        assert_eq!(s.staves["s-voice"].tuplets[0].ratio, [5, 4]);
        assert_eq!(pitches(&doc, "s-voice", 0)[3].1, f(1, 5));
        assert_eq!(tuplet_ratio(2), [2, 3]);
        assert_eq!(tuplet_ratio(7), [7, 4]);
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn sticky_tuplets_start_the_next_one() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &[pad(3)]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[cmd(Digit(3))]);
        let _ = input.key(&mut doc, mods(Letter('k'), true, false, true));
        assert!(input.sticky_tuplets);
        press(&mut input, &mut doc, &letters("defga"));
        let s = section_of(&doc);
        assert_eq!(s.staves["s-voice"].tuplets.len(), 2);
        assert_eq!(
            names(&doc, "s-voice", 0),
            ["C5", "D5", "E5", "F5", "G5", "A5"]
        );
    }

    #[test]
    fn lines_grow_during_entry_until_a_rest_or_the_stop_key() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[k(Letter('s')), k(Letter('h'))]);
        press(&mut input, &mut doc, &letters("de"));
        // Shift+L stops the hairpin; the slur goes on to F, then a rest
        // stops it.
        press(&mut input, &mut doc, &[shift(Letter('l'))]);
        press(&mut input, &mut doc, &letters("f"));
        press(&mut input, &mut doc, &[pad(0)]);
        let ids: Vec<String> = section_of(&doc).staves["s-voice"].voices[0]
            .iter()
            .map(|e| e.id.clone())
            .collect();
        let lines = &section_of(&doc).lines;
        let slur = lines.iter().find(|l| l.line_type == "slur").unwrap();
        let hairpin = lines
            .iter()
            .find(|l| l.line_type == "hairpin.cresc")
            .unwrap();
        assert_eq!((&slur.from, &slur.to), (&ids[0], &ids[3]));
        assert_eq!((&hairpin.from, &hairpin.to), (&ids[0], &ids[2]));
        assert!(input.open_lines.is_empty());
        // A slur started and stopped on one note is dropped.
        press(&mut input, &mut doc, &letters("g"));
        press(&mut input, &mut doc, &[k(Letter('s')), shift(Letter('s'))]);
        assert_eq!(section_of(&doc).lines.len(), 2);
        // L opens the gallery; an 8va from it grows too.
        assert_eq!(
            input.key(&mut doc, k(Letter('l'))),
            Effect::Gallery(Gallery::Lines)
        );
        assert!(matches!(
            input.pick(&mut doc, Gallery::Lines, 3),
            Effect::Edited(_)
        ));
        press(&mut input, &mut doc, &letters("a"));
        assert_eq!(section_of(&doc).lines[2].line_type, "ottava.8va");
        assert_ne!(section_of(&doc).lines[2].from, section_of(&doc).lines[2].to);
        // One undo takes back the A and the 8va's growth together.
        doc.undo();
        let l = &section_of(&doc).lines[2];
        assert_eq!(l.from, l.to);
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn return_respells_and_alt_arrows_pick_a_chord_note() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &[pad(8)]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[k(Enter)]);
        assert_eq!(names(&doc, "s-voice", 0), ["Db5"]);
        press(&mut input, &mut doc, &[k(Enter)]);
        assert_eq!(names(&doc, "s-voice", 0), ["C#5"]);
        press(&mut input, &mut doc, &[k(Escape)]);
        // A chord: C E G. Alt+Down picks G, Down moves only it.
        input.selected = None;
        start(&doc, &mut input, "s-voice");
        input.caret.as_mut().unwrap().at = f(1, 4);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[k(Digit(3)), k(Digit(3))]);
        press(&mut input, &mut doc, &[mods(Down, false, false, true)]);
        press(&mut input, &mut doc, &[k(Down)]);
        assert_eq!(names(&doc, "s-voice", 0)[1], "C5+E5+F5");
        // Alt+Up from the bottom picks C; Up moves it to D.
        input.chord_note = None;
        press(&mut input, &mut doc, &[mods(Up, false, false, true)]);
        press(&mut input, &mut doc, &[k(Up)]);
        assert_eq!(names(&doc, "s-voice", 0)[1], "D5+E5+F5");
    }

    #[test]
    fn keypad_layouts() {
        let (mut doc, mut input) = lead_sheet();
        // F8: 64th, then a double-dotted quarter written as one note.
        press(&mut input, &mut doc, &[k(F(8)), pad(1)]);
        press(&mut input, &mut doc, &letters("c"));
        press(
            &mut input,
            &mut doc,
            &[k(F(7)), pad(4), k(F(8)), k(Pad(PadKey::Dot))],
        );
        press(&mut input, &mut doc, &letters("d"));
        let got = pitches(&doc, "s-voice", 0);
        assert_eq!(got[0].1, f(1, 64));
        assert_eq!(got[1].1, f(7, 16));
        // Keypad + cycles to F10: 5 is marcato.
        press(&mut input, &mut doc, &[k(Pad(PadKey::Plus))]);
        assert_eq!(input.layout, PadLayout::Articulations);
        press(&mut input, &mut doc, &[pad(5)]);
        let s = section_of(&doc);
        assert_eq!(
            s.staves["s-voice"].voices[0][1].articulations,
            [Articulation::Marcato]
        );
        // F8 7 types grace notes before the next note.
        press(&mut input, &mut doc, &[k(F(8)), pad(7)]);
        press(&mut input, &mut doc, &letters("e"));
        press(&mut input, &mut doc, &[pad(7), k(F(7)), pad(4)]);
        press(&mut input, &mut doc, &letters("f"));
        let v = &section_of(&doc).staves["s-voice"].voices[0];
        let grace = v.iter().find(|e| e.grace.is_some()).unwrap();
        let after = v
            .iter()
            .find(|e| e.grace.is_none() && e.at == grace.at)
            .unwrap();
        assert_eq!(after.notes[0].pitch.step, Step::F);
        // F8 0 mid-bar: a bar rest in the next bar, and the caret after it.
        press(&mut input, &mut doc, &[k(F(8)), pad(0)]);
        let caret = input.caret.as_ref().unwrap().at;
        assert_eq!(caret, f(2, 1));
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn mac_keypad_top_row() {
        let (mut doc, mut input) = lead_sheet();
        input.mac_keypad = true;
        press(&mut input, &mut doc, &letters("c"));
        press(
            &mut input,
            &mut doc,
            &[
                k(Pad(PadKey::Equal)),
                k(Pad(PadKey::Slash)),
                k(Pad(PadKey::Star)),
            ],
        );
        let e = &section_of(&doc).staves["s-voice"].voices[0][0];
        assert_eq!(
            e.articulations,
            [
                Articulation::Accent,
                Articulation::Staccato,
                Articulation::Tenuto
            ]
        );
    }

    #[test]
    fn laptop_keys() {
        let (mut doc, mut input) = lead_sheet();
        input.laptop = true;
        press(&mut input, &mut doc, &[k(Digit(5))]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[shift(Digit(3))]);
        assert_eq!(pitches(&doc, "s-voice", 0)[0], ("C5+E5".into(), f(1, 2)));
        press(&mut input, &mut doc, &[mods(Digit(3), true, false, true)]);
        assert_eq!(names(&doc, "s-voice", 0)[0], "A4+C5+E5");
    }

    #[test]
    fn galleries_add_clefs_keys_times_and_instruments() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &[pad(6)]);
        press(&mut input, &mut doc, &letters("c"));
        assert_eq!(
            input.key(&mut doc, k(Letter('q'))),
            Effect::Gallery(Gallery::Clefs)
        );
        assert!(matches!(
            input.pick(&mut doc, Gallery::Clefs, 2),
            Effect::Edited(_)
        ));
        assert!(matches!(
            input.pick(&mut doc, Gallery::Keys, 9),
            Effect::Edited(_)
        ));
        assert!(matches!(
            input.pick(&mut doc, Gallery::Times, 1),
            Effect::Edited(_)
        ));
        let s = section_of(&doc);
        assert_eq!(s.staves["s-voice"].clef_changes[0].clef, Clef::Bass);
        assert_eq!(s.staves["s-voice"].clef_changes[0].at, f(1, 1));
        assert_eq!(s.key_changes[0].key.fifths, 2);
        assert_eq!(s.time_changes[0].time.beats, 3);
        assert!(input.active, "the caret stays");
        assert!(matches!(
            input.pick(&mut doc, Gallery::Instruments, 5),
            Effect::Edited(_)
        ));
        assert_eq!(doc.score().instruments.len(), 2);
        assert_eq!(gallery_items(Gallery::Keys)[7], "C major, A minor");
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn bars_are_added_inserted_and_deleted() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &[pad(6)]);
        press(&mut input, &mut doc, &letters("cd"));
        press(&mut input, &mut doc, &[cmd(Letter('b'))]);
        assert_eq!(names(&doc, "s-voice", 0), ["C5", "D5", "r"]);
        // Ctrl+Shift+B before the D's bar pushes it on.
        press(&mut input, &mut doc, &[k(Escape)]);
        assert_eq!(input.selected.as_ref().unwrap().1, "e2");
        press(
            &mut input,
            &mut doc,
            &[mods(Letter('b'), true, true, false)],
        );
        let at: Vec<Fraction> = section_of(&doc).staves["s-voice"].voices[0]
            .iter()
            .map(|e| e.at)
            .collect();
        assert_eq!(at, [f(0, 1), f(2, 1), f(3, 1)]);
        // Ctrl+Backspace deletes the selected note's bar and closes the gap.
        press(&mut input, &mut doc, &[cmd(Backspace)]);
        assert_eq!(names(&doc, "s-voice", 0), ["C5", "r"]);
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn passages_flip_swap_move_and_repeat() {
        let mut doc = Document::new(bare(Template::ChoirSatb));
        doc.short_last_bars = true;
        let mut input = NoteInput::default();
        start(&doc, &mut input, "s-soprano");
        press(&mut input, &mut doc, &letters("cdef"));
        press(&mut input, &mut doc, &[k(Escape)]);
        // Shift+Right twice from the last note's start: select C D by
        // starting at the first note.
        let first = section_of(&doc).staves["s-soprano"].voices[0][0].id.clone();
        let section = doc.score().arrangement[0].section_id.clone();
        input.selected = Some((section.clone(), first));
        press(&mut input, &mut doc, &[shift(Right)]);
        let r = input.range.clone().unwrap();
        assert_eq!((r.from, r.to), (f(0, 1), f(1, 2)));
        // R repeats the passage after itself, over E and F.
        press(&mut input, &mut doc, &[k(Letter('r'))]);
        assert_eq!(names(&doc, "s-soprano", 0), ["C5", "D5", "C5", "D5"]);
        assert_eq!(input.range.as_ref().unwrap().from, f(1, 2));
        // X flips the copied stems.
        press(&mut input, &mut doc, &[k(Letter('x'))]);
        let v = &section_of(&doc).staves["s-soprano"].voices[0];
        assert!(v[2].stem.is_some() && v[3].stem.is_some());
        press(&mut input, &mut doc, &[k(Letter('x'))]);
        let v = &section_of(&doc).staves["s-soprano"].voices[0];
        assert!(v[2].stem.is_none(), "flipping back clears the override");
        // Ctrl+Shift+Down moves them to the alto staff.
        press(&mut input, &mut doc, &[mods(Down, true, true, false)]);
        assert_eq!(names(&doc, "s-alto", 0), ["C5", "D5"]);
        assert_eq!(input.range.as_ref().unwrap().staves, ["s-alto"]);
        // Shift+V puts them in voice 2.
        press(&mut input, &mut doc, &[shift(Letter('v'))]);
        assert_eq!(names(&doc, "s-alto", 1), ["C5", "D5"]);
        // Shift+Up adds the staff above; Ctrl+Shift+Right takes the bar.
        press(
            &mut input,
            &mut doc,
            &[shift(Up), mods(Right, true, true, false)],
        );
        let r = input.range.clone().unwrap();
        assert_eq!(r.staves, ["s-soprano", "s-alto"]);
        assert_eq!(r.to, f(2, 1));
        // Tab cycles through the objects.
        input.range = None;
        press(&mut input, &mut doc, &[k(Tab), k(Tab)]);
        assert!(input.selected.is_some());
        assert!(notare_model::validate(doc.score()).is_empty());
    }

    #[test]
    fn re_input_pitches_keeps_the_rhythm() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &[pad(5)]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[pad(0), pad(4)]);
        press(&mut input, &mut doc, &letters("de"));
        press(&mut input, &mut doc, &[k(Escape)]);
        start(&doc, &mut input, "s-voice");
        input.reinput = true;
        press(&mut input, &mut doc, &letters("gab"));
        let got = pitches(&doc, "s-voice", 0);
        let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["G4", "r", "A4", "B4"]);
        assert_eq!(got[0].1, f(1, 2));
    }

    #[test]
    fn undo_history() {
        let (mut doc, mut input) = lead_sheet();
        press(&mut input, &mut doc, &letters("cde"));
        assert_eq!(doc.undo_labels(), ["Note", "Note", "Note"]);
        assert_eq!(doc.undo_many(2), 2);
        assert_eq!(names(&doc, "s-voice", 0), ["C5"]);
        assert_eq!(doc.redo_labels().len(), 2);
        assert_eq!(doc.redo_many(5), 2);
        assert_eq!(names(&doc, "s-voice", 0), ["C5", "D5", "E5"]);
    }

    #[test]
    fn respelling_steps_through_the_letters() {
        let p = |step, alter, octave| Pitch {
            step,
            alter,
            octave,
        };
        assert_eq!(sibelius::respell(p(Step::B, 0, 4)), p(Step::C, -1, 5));
        assert_eq!(sibelius::respell(p(Step::C, -1, 5)), p(Step::B, 0, 4));
        assert_eq!(sibelius::respell(p(Step::E, 1, 4)), p(Step::F, 0, 4));
    }

    #[test]
    fn bars_copy_paste_and_clear() {
        let (mut doc, mut input) = lead_sheet();
        doc.short_last_bars = false;
        press(&mut input, &mut doc, &letters("cdef"));
        press(&mut input, &mut doc, &[k(Escape), k(Escape)]);
        let section = doc.score().arrangement[0].section_id.clone();
        let bar = |n: i64| Range {
            section: section.clone(),
            staves: vec!["s-voice".into()],
            from: f(n, 1),
            to: f(n + 1, 1),
        };
        // Copy bar 1 and paste it into bar 2.
        input.range = Some(bar(0));
        let clip = input.copy(&doc).expect("a bar is selected");
        input.range = None;
        input.caret = Some(Caret {
            loc: Loc {
                section: section.clone(),
                staff: "s-voice".into(),
                voice: 0,
            },
            at: f(1, 1),
            pitch: None,
        });
        let target = input.paste_target(doc.score()).unwrap();
        assert!(matches!(
            input.paste(&mut doc, &clip, &target),
            Effect::Edited(_)
        ));
        assert_eq!(
            names(&doc, "s-voice", 0),
            ["C5", "D5", "E5", "F5", "C5", "D5", "E5", "F5"]
        );
        assert_eq!(input.range, Some(bar(1)), "the pasted bar is selected");
        // Delete clears the last bar to a bar rest; the bar stays.
        press(&mut input, &mut doc, &[k(Delete)]);
        assert_eq!(names(&doc, "s-voice", 0), ["C5", "D5", "E5", "F5", "r"]);
        assert_eq!(crate::bars::section_bars(section_of(&doc)).len(), 2);
        // Undo brings the pasted notes back.
        doc.undo();
        assert_eq!(names(&doc, "s-voice", 0).len(), 8);
    }

    #[test]
    fn a_triplet_after_a_slur_fills_its_three_places() {
        // As in a new score: four empty bars, the last bar kept full.
        let mut doc = Document::new(templates::new_score(Template::LeadSheet, "T"));
        let mut input = NoteInput {
            mac_keypad: false,
            ..NoteInput::default()
        };
        start(&doc, &mut input, "s-voice");
        press(&mut input, &mut doc, &[pad(4)]);
        press(&mut input, &mut doc, &letters("c"));
        press(&mut input, &mut doc, &[k(Letter('s')), pad(3)]);
        press(&mut input, &mut doc, &letters("d"));
        press(&mut input, &mut doc, &[cmd(Digit(3))]);
        press(&mut input, &mut doc, &letters("ef"));
        let got: Vec<_> = section_of(&doc).staves["s-voice"].voices[0]
            .iter()
            .map(|e| (e.at, e.dur, e.notes.len()))
            .collect();
        assert_eq!(
            got[..4],
            [
                (f(0, 1), f(1, 4), 1),
                (f(1, 4), f(1, 12), 1),
                (f(1, 3), f(1, 12), 1),
                (f(5, 12), f(1, 12), 1),
            ],
            "{got:?}"
        );
        assert_eq!(input.caret.as_ref().unwrap().at, f(1, 2));
        // The slur survives Ctrl+3 and runs from the C to the last note.
        let s = section_of(&doc);
        let v = &s.staves["s-voice"].voices[0];
        assert_eq!(s.lines.len(), 1, "{:?}", s.lines);
        assert_eq!((&s.lines[0].from, &s.lines[0].to), (&v[0].id, &v[3].id));
        assert_eq!(input.open_lines.len(), 1);
    }
}
