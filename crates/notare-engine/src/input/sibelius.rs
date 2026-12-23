//! The Sibelius key map: which key does what. The actions themselves are
//! shared by every key map (see [`super`]).

use notare_model::{ArpeggioKind, Articulation, BeamMode, Fraction, Grace, Notehead};

use super::*;

/// Sibelius Keypad (first layout): 1 = 32nd up to 6 = whole.
fn duration(digit: u8) -> Option<Fraction> {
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

/// The plain arpeggio sign.
const ARPEGGIO: NoteMark = NoteMark::Arpeggio(ArpeggioKind::Plain);

/// The Sibelius Keypad layouts Notare has. F12 (quarter tones) is in the
/// backlog until the model holds what it enters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PadLayout {
    /// F7: durations, rest, dot, tie, accidentals, common articulations.
    #[default]
    Notes,
    /// F8: grace notes, double dot, 64th, breve and bar rest.
    More,
    /// F9: beams and tremolos.
    Beams,
    /// F10: the other articulations.
    Articulations,
    /// F11: jazz articulations and arpeggio signs.
    Jazz,
}

impl PadLayout {
    /// Every layout, in keypad `+` order.
    pub const ALL: [PadLayout; 5] = [
        PadLayout::Notes,
        PadLayout::More,
        PadLayout::Beams,
        PadLayout::Articulations,
        PadLayout::Jazz,
    ];

    /// The function key that picks the layout.
    pub fn key(self) -> u8 {
        match self {
            PadLayout::Notes => 7,
            PadLayout::More => 8,
            PadLayout::Beams => 9,
            PadLayout::Articulations => 10,
            PadLayout::Jazz => 11,
        }
    }

    /// The layout's name, as the Keypad's tabs show it.
    pub fn name(self) -> &'static str {
        match self {
            PadLayout::Notes => "Common notes",
            PadLayout::More => "More notes",
            PadLayout::Beams => "Beams and tremolos",
            PadLayout::Articulations => "Articulations",
            PadLayout::Jazz => "Jazz articulations and arpeggios",
        }
    }

    /// The layout keypad `+` goes to next.
    pub fn next(self) -> PadLayout {
        let i = PadLayout::ALL.iter().position(|l| *l == self).unwrap_or(0);
        PadLayout::ALL[(i + 1) % PadLayout::ALL.len()]
    }
}

impl NoteInput {
    /// The Sibelius key map.
    pub(super) fn sibelius(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
    ) -> Result<Effect, EditError> {
        use KeyCode::*;
        let m = key.mods;
        let plain = !m.command && !m.alt && !m.shift;
        if self.prefs.laptop
            && let Some(effect) = self.sibelius_laptop(doc, key)
        {
            return effect;
        }
        match key.code {
            // ---- Starting and stopping
            Escape => self.escape(doc),
            Letter('n') if plain => {
                if self.active {
                    self.stop();
                } else if let Some(caret) = self.caret_from_selection(doc.score()) {
                    self.start(caret);
                } else {
                    return Ok(Effect::Status("Select a note or a bar first".into()));
                }
                Ok(Effect::State)
            }
            // ---- The Keypad
            F(n @ 7..=11) if plain => {
                self.layout = PadLayout::ALL
                    .into_iter()
                    .find(|l| l.key() == n)
                    .unwrap_or_default();
                Ok(Effect::State)
            }
            Pad(pad) => self.sibelius_pad(doc, pad),
            // ---- Notes
            Letter(c @ 'a'..='g') if plain => self.type_letter(doc, c),
            // Shift+letter adds the note to the chord.
            Letter(c @ 'a'..='g') if m.shift && !m.command && !m.alt => self.add_letter(doc, c),
            Digit(d @ 1..=9) if !m.command && !m.alt => self.interval(doc, d, !m.shift),
            Digit(d @ 2..=9) if m.command && !m.alt && !m.shift => {
                self.make_tuplet(doc, tuplet_ratio(d))
            }
            Letter('k') if m.shift && m.alt && !m.command => Ok(self.toggle_sticky_tuplets()),
            Symbol(';') if !m.command => self.toggle_grace(doc, Grace::Acciaccatura),
            Digit(v @ 1..=4) if m.alt && !m.command && !m.shift => Ok(self.choose_voice(v)),
            // ---- Changing what is there
            Letter('r') if plain => self.repeat(doc),
            Enter if !m.command && !m.alt => self.edit_selected_pitches(doc, |p, _| respell(p)),
            Letter('x') if plain => self.flip(doc),
            Letter('v') if m.shift && !m.command && !m.alt => self.swap_voices(doc),
            Letter('b') if m.command && !m.alt => {
                if m.shift {
                    self.insert_bar(doc)
                } else {
                    self.add_bar(doc)
                }
            }
            Backspace | Delete if m.command => self.delete_bars(doc),
            Backspace | Delete => self.delete(doc),
            // Sibelius has no Force Duration; O is free in it.
            Letter('o') if plain => Ok(self.toggle_force_duration(doc)),
            // ---- Noteheads
            Digit(n) if n <= 2 && m.alt && m.shift && !m.command => {
                let head = [Notehead::Normal, Notehead::Cross, Notehead::Diamond][usize::from(n)];
                self.note_mark(doc, NoteMark::Head(head))
            }
            // ---- Lines, popovers and lists
            Letter('b') if m.alt && !m.command && !m.shift => Ok(Effect::Popover(Popover::Bars)),
            Letter('s') if !m.command && !m.alt => {
                if m.shift {
                    self.stop_lines(doc, true)
                } else {
                    self.start_line(doc, LineKind::Slur)
                }
            }
            Letter('h') if !m.command && !m.alt => self.start_line(
                doc,
                if m.shift {
                    LineKind::Diminuendo
                } else {
                    LineKind::Crescendo
                },
            ),
            Letter('l') if !m.command && !m.alt => {
                if m.shift {
                    self.stop_lines(doc, false)
                } else {
                    Ok(Effect::Gallery(Gallery::Lines))
                }
            }
            Letter('q') if plain => Ok(Effect::Popover(Popover::Clef)),
            Letter('k') if plain => Ok(Effect::Popover(Popover::Key)),
            Letter('t') if plain => Ok(Effect::Popover(Popover::Time)),
            Letter('i') if plain => Ok(Effect::Gallery(Gallery::Instruments)),
            Letter('l') if m.command => Ok(Effect::Popover(Popover::Lyrics)),
            Letter('k') if m.command => Ok(Effect::Popover(Popover::Chords)),
            Letter('e') if m.command => Ok(Effect::Popover(Popover::Dynamics)),
            Letter('t') if m.command && m.alt => Ok(Effect::Popover(Popover::Tempo)),
            Letter('t') if m.command => Ok(Effect::Popover(Popover::Techniques)),
            Letter('r') if m.command => Ok(Effect::Popover(Popover::RehearsalMark)),
            // ---- Moving and selecting
            Tab if !m.command && !m.alt => self.cycle(doc, !m.shift),
            Left | Right if m.alt => Ok(Effect::Unhandled),
            Left | Right if m.shift => self.extend(doc, key.code == Right, m.command),
            Left | Right => self.step_selection(doc, key.code == Right, m.command),
            Up | Down if m.shift && m.command && !m.alt => self.move_staff(doc, key.code == Up),
            Up | Down if m.alt && !m.command && !m.shift => self.chord_step(doc, key.code == Up),
            Up | Down if m.shift && !m.command && !m.alt => self.extend_staff(doc, key.code == Up),
            // ---- Pitch
            Up | Down => {
                let step = if m.command { 7 } else { 1 };
                self.move_pitch(doc, if key.code == Up { step } else { -step }, false)
            }
            PageUp | PageDown if m.shift => {
                self.chromatic(doc, if key.code == PageUp { 1 } else { -1 })
            }
            _ => Ok(Effect::Unhandled),
        }
    }

    /// The keys that work differently on a tab staff: the number row types
    /// frets, and the arrows choose the string during input. With laptop keys
    /// on, `=` and `-` change the duration.
    pub(super) fn sibelius_tab(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
        tab: &TabCaret,
        last: Option<&tab::Digit>,
    ) -> Option<Result<Effect, EditError>> {
        use KeyCode::*;
        if key.mods != Mods::default() {
            return None;
        }
        match key.code {
            Digit(d) => Some(self.type_fret(doc, tab, d, last)),
            Up | Down if self.active => {
                self.step_string(doc.score(), tab, key.code == Up);
                Some(Ok(Effect::State))
            }
            Symbol(c @ ('=' | '+' | '-')) if self.prefs.laptop => {
                Some(self.step_duration(doc, c != '-'))
            }
            _ => None,
        }
    }

    /// Laptop keys: the main number row acts as the Keypad, and intervals
    /// move to Shift (above) and Shift+Alt (below). `None` for a key they
    /// leave alone.
    fn sibelius_laptop(
        &mut self,
        doc: &mut Document,
        key: KeyPress,
    ) -> Option<Result<Effect, EditError>> {
        use KeyCode::*;
        let m = key.mods;
        if m.command {
            return None;
        }
        let pad = match key.code {
            Digit(d) if !m.shift && !m.alt => PadKey::Digit(d),
            Digit(d @ 1..=9) if m.shift => return Some(self.interval(doc, d, !m.alt)),
            Symbol('.') => PadKey::Dot,
            Symbol('-') => PadKey::Minus,
            Symbol('=' | '+') => PadKey::Plus,
            Symbol('/') => PadKey::Slash,
            _ => return None,
        };
        Some(self.sibelius_pad(doc, pad))
    }

    /// A numeric keypad key, read through the current Keypad layout.
    fn sibelius_pad(&mut self, doc: &mut Document, pad: PadKey) -> Result<Effect, EditError> {
        use PadKey::*;
        if pad == Plus {
            self.layout = self.layout.next();
            return Ok(Effect::State);
        }
        if pad == Enter && self.layout != PadLayout::Beams {
            return self.tie(doc);
        }
        match self.layout {
            PadLayout::Notes => match pad {
                Digit(0) => self.type_rest(doc),
                Digit(d @ 1..=6) => {
                    let dur = duration(d).expect("1 to 6");
                    self.keypad_duration(doc, dur)
                }
                Digit(7) => self.keypad_accidental(doc, 0),
                Digit(8) => self.keypad_accidental(doc, 1),
                Digit(9) => self.keypad_accidental(doc, -1),
                Dot => self.toggle_dot(doc),
                // The top row: / * - on Windows and Linux, = / * on a Mac.
                Equal if self.prefs.mac_keypad => self.articulation(doc, Articulation::Accent),
                Slash if self.prefs.mac_keypad => self.articulation(doc, Articulation::Staccato),
                Star if self.prefs.mac_keypad => self.articulation(doc, Articulation::Tenuto),
                Slash => self.articulation(doc, Articulation::Accent),
                Star => self.articulation(doc, Articulation::Staccato),
                Minus if !self.prefs.mac_keypad => self.articulation(doc, Articulation::Tenuto),
                _ => Ok(Effect::Unhandled),
            },
            PadLayout::More => match pad {
                Digit(0) => self.bar_rest(doc),
                Digit(1) => self.keypad_duration(doc, Fraction::new(1, 64)),
                Digit(6) => self.keypad_duration(doc, Fraction::new(2, 1)),
                Digit(7) => self.toggle_grace(doc, Grace::Acciaccatura),
                Digit(8) => self.toggle_grace(doc, Grace::Appoggiatura),
                Dot => self.double_dot(doc),
                _ => Ok(Effect::Unhandled),
            },
            PadLayout::Beams => {
                let mark = match pad {
                    Digit(0) => return self.clear_tremolo(doc),
                    Digit(n @ 1..=5) => NoteMark::Strokes(n),
                    Digit(6) => NoteMark::Buzz,
                    Enter => NoteMark::TremoloWithNext,
                    Digit(7) => NoteMark::Beam(BeamMode::Start),
                    Digit(8) => NoteMark::Beam(BeamMode::Middle),
                    Digit(9) => NoteMark::Beam(BeamMode::None),
                    _ => return Ok(Effect::Unhandled),
                };
                self.note_mark(doc, mark)
            }
            PadLayout::Jazz => {
                let a = match pad {
                    Digit(7) => return self.note_mark(doc, ARPEGGIO),
                    Digit(8) => {
                        return self.note_mark(doc, NoteMark::Arpeggio(ArpeggioKind::Up));
                    }
                    Digit(9) => {
                        return self.note_mark(doc, NoteMark::Arpeggio(ArpeggioKind::Down));
                    }
                    Digit(4) => Articulation::Scoop,
                    Digit(5) => Articulation::Fall,
                    Digit(6) => Articulation::Doit,
                    Digit(1) => Articulation::Plop,
                    Digit(3) => {
                        return self.note_mark(doc, NoteMark::Arpeggio(ArpeggioKind::Bracket));
                    }
                    _ => return Ok(Effect::Unhandled),
                };
                self.articulation(doc, a)
            }
            PadLayout::Articulations => {
                let a = match pad {
                    Digit(7) => Articulation::Staccato,
                    Digit(8) => Articulation::Staccatissimo,
                    Digit(9) => Articulation::Tenuto,
                    Digit(4) => Articulation::Accent,
                    Digit(5) => Articulation::Marcato,
                    Digit(6) => Articulation::Fermata,
                    Digit(1) => Articulation::BreathMark,
                    Digit(2) => Articulation::Caesura,
                    _ => return Ok(Effect::Unhandled),
                };
                self.articulation(doc, a)
            }
        }
    }
}
