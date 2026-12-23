//! The popover: one small text field, over the canvas at the caret or the
//! selection, that writes a marking. What each kind understands is the
//! engine's ([`Popover`]); this is the field, the keys in it, moving from
//! note to note for lyrics and Chord Symbols, and opening a marking again.

use iced::Task;
use notare_engine::edit::{self, Command, LyricTarget};
use notare_engine::input::{
    self, Caret, Effect, KeyCode, KeyPress, KeyUse, Marking, PadKey, Popover,
};
use notare_layout::{MarkBox, MarkRef};
use notare_model::{Fraction, Score, Syllabic};

use crate::app::{Editor, Message};
use crate::board::{self, BlockKind};
use crate::commands::Cmd;

/// The open popover.
#[derive(Debug, Clone, PartialEq)]
pub struct TextEntry {
    /// What it writes.
    pub popover: Popover,
    /// The field's contents.
    pub value: String,
    /// Why the last entry could not be written.
    pub error: Option<String>,
    /// The chosen row of the list under the field.
    pub choice: Option<usize>,
    /// The marking being changed, and its section, rather than a new one.
    pub marking: Option<(String, Marking)>,
    /// For lyrics: where they go.
    lyric: Option<Lyric>,
    /// What the field held when it last moved on. Keys typed before the
    /// field is drawn again arrive on top of it, and it is taken off.
    committed: String,
}

/// The note a syllable goes on.
#[derive(Debug, Clone, PartialEq)]
struct Lyric {
    section: String,
    event: String,
    /// The section's own line or a linked repeat's.
    target: LyricTarget,
    /// The last syllable ended with a hyphen.
    in_word: bool,
}

/// Where the popover goes after an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// It closes.
    Close,
    /// Lyrics: the next note. Chord Symbols: the next note, rest or stop in
    /// an empty bar ([`input::NoteInput::chord_stops`]).
    Next,
    /// The one before.
    Previous,
    /// Chord Symbols: the next bar.
    NextBar,
    /// The bar before.
    PreviousBar,
}

/// Where the popover points on the canvas, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Its left edge.
    pub x: f32,
    /// The top of what it is about.
    pub top: f32,
    /// The bottom of it.
    pub bottom: f32,
}

/// What a drawn mark is to the engine.
pub fn marking(m: &MarkBox) -> Marking {
    match m.what.clone() {
        MarkRef::Text(id) => Marking::Text(id),
        MarkRef::Line(id) => Marking::Line(id),
        MarkRef::Key(at) => Marking::Key(at),
        MarkRef::Time(at) => Marking::Time(at),
        MarkRef::Tempo(at) => Marking::Tempo(at),
        MarkRef::Clef(at) => Marking::Clef(m.staff.clone(), at),
        MarkRef::RehearsalMark(at) => Marking::RehearsalMark(at),
        MarkRef::Chord(at) => Marking::Chord(at),
        MarkRef::Instrument(at) => Marking::Instrument(m.staff.clone(), at),
        MarkRef::Cue(id) => Marking::Cue(m.staff.clone(), id),
    }
}

impl Editor {
    /// Opens a popover at the caret or the selection.
    pub(crate) fn open_popover(&mut self, popover: Popover) -> Task<Message> {
        if popover != Popover::Lyrics && self.block().is_some_and(|b| !b.editable()) {
            self.status = "A linked repeat only has its own lyrics".into();
            return Task::none();
        }
        let at_caret = self.input.active && self.input.prefs.profile.marks_at_caret();
        let mut lyric = None;
        match popover {
            Popover::Lyrics => {
                let Some((section, event)) = self.first_note() else {
                    self.status = "Select a note first".into();
                    return Task::none();
                };
                // On an expanded linked repeat, lyrics go to that repeat.
                let target = match self.block() {
                    Some(b)
                        if b.section == section
                            && matches!(b.kind, BlockKind::LinkedRepeat { .. }) =>
                    {
                        let entry = b.entry.expect("in arrangement");
                        LyricTarget::Entry(self.doc.score().arrangement[entry].id.clone())
                    }
                    _ => LyricTarget::Section(section.clone()),
                };
                self.input.stop();
                self.input.cursor.range = None;
                self.input.cursor.selected = Some((section.clone(), event.clone()));
                lyric = Some(Lyric {
                    section,
                    event,
                    target,
                    in_word: false,
                });
            }
            Popover::Chords => {
                // During Dorico input it starts at the caret, elsewhere at
                // the note just typed.
                if at_caret && let Some(c) = self.input.cursor.caret.clone() {
                    self.input.stop();
                    self.go_to(c);
                }
                self.input.stop();
            }
            Popover::Dynamics
            | Popover::Techniques
            | Popover::Ornaments
            | Popover::Holds
            | Popover::NoteTools => {
                if !at_caret
                    && self.input.cursor.selected.is_none()
                    && self.input.cursor.range.is_none()
                {
                    self.status = "Select a note first".into();
                    return Task::none();
                }
                if !at_caret && matches!(popover, Popover::Dynamics | Popover::Techniques) {
                    self.input.stop();
                }
            }
            Popover::RehearsalMark if !at_caret => self.input.stop(),
            _ => {}
        }
        if self.input.cursor.caret.is_none()
            && self.input.cursor.selected.is_none()
            && self.input.cursor.range.is_none()
        {
            self.input.cursor.caret = self.default_caret();
        }
        let value = match popover {
            Popover::RehearsalMark => input::next_mark(self.doc.score()),
            Popover::Tuplet => "3:2".into(),
            _ => String::new(),
        };
        self.status.clear();
        self.show_popover(TextEntry {
            popover,
            value,
            error: None,
            choice: None,
            marking: None,
            lyric,
            committed: String::new(),
        })
    }

    /// Shows the field with the keyboard in it and its text selected, so
    /// typing replaces it.
    fn show_popover(&mut self, entry: TextEntry) -> Task<Message> {
        self.text_entry = Some(entry);
        iced::widget::operation::focus(crate::ui::TEXT_ENTRY)
            .chain(iced::widget::operation::select_all(crate::ui::TEXT_ENTRY))
    }

    /// Opens the popover that wrote a marking, with its text.
    pub(crate) fn reopen_marking(&mut self, section: String, marking: Marking) -> Task<Message> {
        if let Marking::Instrument(..) = marking {
            // The caret is where it stands.
            return if self.blocked(KeyUse::Edits) {
                Task::none()
            } else {
                self.run(Cmd::ChangeInstrument)
            };
        }
        let Some((popover, value)) = self.input.reopen(self.doc.score(), &section, &marking) else {
            self.status = "This marking has no popover".into();
            return Task::none();
        };
        if self.blocked(KeyUse::Edits) {
            return Task::none();
        }
        if let Marking::Chord(at) = marking
            && let Some(mut caret) = self.default_caret()
        {
            // Space goes on from here.
            caret.loc.section.clone_from(&section);
            caret.at = at;
            self.go_to(caret);
        }
        self.show_popover(TextEntry {
            popover,
            value,
            error: None,
            choice: None,
            marking: Some((section, marking)),
            lyric: None,
            committed: String::new(),
        })
    }

    /// Deletes a selected marking.
    pub(crate) fn remove_marking(&mut self, section: &str, marking: &Marking) -> Task<Message> {
        if self.blocked(KeyUse::Edits) {
            return Task::none();
        }
        match self.input.rewrite(&mut self.doc, section, marking, "") {
            Ok(effect) => self.effect(effect),
            Err(why) => {
                self.status = why;
                Task::none()
            }
        }
    }

    /// A key the open popover's field did not take.
    pub(crate) fn popover_key(&mut self, key: KeyPress) -> Task<Message> {
        match key.code {
            KeyCode::Escape => self.text_entry = None,
            KeyCode::Up => self.move_choice(-1),
            KeyCode::Down => self.move_choice(1),
            KeyCode::Enter | KeyCode::Pad(PadKey::Enter) => {
                return self.text_commit(Step::Close);
            }
            KeyCode::Tab => {
                let step = if key.mods.shift {
                    Step::PreviousBar
                } else {
                    Step::NextBar
                };
                if self.text_entry.as_ref().map(|e| e.popover) == Some(Popover::Chords) {
                    return self.text_commit(step);
                }
            }
            _ => {
                let keeps = [Cmd::Save, Cmd::SaveAs, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::Quit];
                if let Some((_, cmd)) = crate::commands::app_wide()
                    .into_iter()
                    .find(|(k, c)| *k == key && keeps.contains(c))
                {
                    return self.run(cmd);
                }
            }
        }
        Task::none()
    }

    /// Up and Down in the list under the field. The field shows what the row
    /// types, so the list teaches the short way.
    fn move_choice(&mut self, by: isize) {
        let Some(entry) = &self.text_entry else {
            return;
        };
        let choices = self.input.choices(self.doc.score(), entry.popover);
        let n = choices.len() as isize;
        if n == 0 {
            return;
        }
        let i = match entry.choice {
            Some(i) => (i as isize + by).rem_euclid(n),
            None if by > 0 => 0,
            None => n - 1,
        };
        self.choose(i as usize);
    }

    /// Puts a row of the list in the field.
    pub(crate) fn choose(&mut self, i: usize) {
        if let Some(entry) = &mut self.text_entry
            && let choices = self.input.choices(self.doc.score(), entry.popover)
            && let Some((text, _)) = choices.into_iter().nth(i)
        {
            entry.value = text;
            entry.choice = Some(i);
            entry.error = None;
            entry.committed.clear();
        }
    }

    pub(crate) fn text_input(&mut self, value: String) -> Task<Message> {
        let back = self.modifiers.shift();
        let Some(entry) = &mut self.text_entry else {
            return Task::none();
        };
        // The same text again, such as a second Space, was typed in the empty
        // field: on top of the old text it would be longer.
        let value = match value.strip_prefix(entry.committed.as_str()) {
            Some(rest) if !entry.committed.is_empty() && !rest.is_empty() => rest.to_owned(),
            _ => {
                entry.committed.clear();
                value
            }
        };
        let space = value.ends_with(' ');
        let advance = match entry.popover {
            Popover::Lyrics => space || value.ends_with('-'),
            Popover::Chords => space,
            _ => false,
        };
        entry.value = value;
        entry.error = None;
        entry.choice = None;
        if !advance {
            return Task::none();
        }
        self.text_commit(if space && back {
            Step::Previous
        } else {
            Step::Next
        })
    }

    /// Writes the entry. Lyrics and Chord Symbols then go where `step` says;
    /// every other popover closes. An entry it can't read stays in the field
    /// with the reason under it.
    pub(crate) fn text_commit(&mut self, step: Step) -> Task<Message> {
        let Some(entry) = self.text_entry.clone() else {
            return Task::none();
        };
        let local = self.modifiers.alt();
        let written = if let Some(lyric) = &entry.lyric {
            self.write_lyric(lyric, &entry.value)
        } else if let Some((section, marking)) = &entry.marking {
            self.input
                .rewrite(&mut self.doc, section, marking, &entry.value)
        } else {
            self.input
                .enter(&mut self.doc, entry.popover, &entry.value, local)
        };
        let effect = match written {
            Ok(effect) => effect,
            Err(why) => {
                if let Some(e) = &mut self.text_entry {
                    e.error = Some(why);
                }
                return Task::none();
            }
        };
        let next = match (&entry.lyric, step) {
            (_, Step::Close) => None,
            (Some(lyric), _) => {
                let back = step == Step::Previous;
                beside(self.doc.score(), &lyric.section, &lyric.event, back).map(|event| {
                    self.input.cursor.selected = Some((lyric.section.clone(), event.clone()));
                    Some(Lyric {
                        event,
                        in_word: !back && entry.value.trim_end().ends_with('-'),
                        ..lyric.clone()
                    })
                })
            }
            (None, _) if entry.popover == Popover::Chords => self.move_chord(step).then_some(None),
            _ => None,
        };
        self.text_entry = next.map(|lyric| TextEntry {
            value: String::new(),
            error: None,
            choice: None,
            marking: None,
            lyric,
            // The field still shows this until it is drawn again.
            committed: format!("{}{}", entry.committed, entry.value),
            ..entry
        });
        self.effect(effect)
    }

    /// Writes one syllable. An underscore joins two words on one note.
    fn write_lyric(&mut self, lyric: &Lyric, value: &str) -> Result<Effect, String> {
        let hyphen = value.trim_end().ends_with('-');
        let text = value.trim().trim_end_matches('-').replace('_', " ");
        let text = text.trim();
        if text.is_empty() {
            return Ok(Effect::State);
        }
        let syllabic = match (lyric.in_word, hyphen) {
            (false, false) => Syllabic::Single,
            (false, true) => Syllabic::Begin,
            (true, true) => Syllabic::Middle,
            (true, false) => Syllabic::End,
        };
        self.doc
            .apply(Command::SetLyric {
                target: lyric.target.clone(),
                event: lyric.event.clone(),
                text: Some(text.to_owned()),
                syllabic: Some(syllabic),
                extend: false,
            })
            .map(Effect::Edited)
            .map_err(|e| e.to_string())
    }

    /// The note lyrics start on: the selected one, or the first of the
    /// selected bars.
    fn first_note(&self) -> Option<(String, String)> {
        let Some(r) = &self.input.cursor.range else {
            return self.input.cursor.selected.clone();
        };
        let staves = &self.doc.score().sections.get(&r.section)?.staves;
        let voice = staves.get(r.staves.first()?)?.voices.first()?;
        voice
            .iter()
            .find(|e| e.grace.is_none() && !e.notes.is_empty() && e.at >= r.from && e.at < r.to)
            .map(|e| (r.section.clone(), e.id.clone()))
    }

    /// Puts the caret at a place and selects the note there, if any.
    fn go_to(&mut self, caret: Caret) {
        self.input.cursor.range = None;
        self.input.cursor.selected = self
            .doc
            .score()
            .sections
            .get(&caret.loc.section)
            .and_then(|s| s.staves.get(&caret.loc.staff)?.voices.get(caret.loc.voice))
            .and_then(|v| {
                v.iter()
                    .find(|e| e.grace.is_none() && !e.notes.is_empty() && e.at == caret.at)
            })
            .map(|e| (caret.loc.section.clone(), e.id.clone()));
        self.input.cursor.caret = Some(caret);
    }

    /// Moves the Chord Symbol popover. False past the last place.
    fn move_chord(&mut self, step: Step) -> bool {
        let score = self.doc.score();
        let Some((loc, at)) = self.input.position(score) else {
            return false;
        };
        let Some(section) = score.sections.get(&loc.section) else {
            return false;
        };
        let stops: Vec<Fraction> = if matches!(step, Step::NextBar | Step::PreviousBar) {
            let bars = notare_engine::bars::section_bars(section);
            bars.iter().map(|b| b.start).collect()
        } else {
            self.input.chord_stops(score, &loc)
        };
        let back = matches!(step, Step::Previous | Step::PreviousBar);
        let to = if back {
            // At the first place, it stays there.
            Some(stops.into_iter().filter(|x| *x < at).max().unwrap_or(at))
        } else {
            stops.into_iter().filter(|x| *x > at).min()
        };
        let Some(at) = to else {
            return false;
        };
        self.go_to(Caret {
            loc,
            at,
            pitch: None,
        });
        true
    }

    /// The box a marking is drawn in, and its block. A Chord Symbol's box
    /// takes in its diagram.
    pub(crate) fn mark_box(&self, section: &str, what: &Marking) -> Option<(usize, MarkBox)> {
        let block = self.board.block_of_section(section)?;
        let marks = &self.board.blocks[block].strip.as_ref()?.map.marks;
        let mut found = marks.iter().filter(|m| marking(m) == *what);
        let mut all = found.next()?.clone();
        for m in found.filter(|m| m.entry == all.entry && m.staff == all.staff) {
            all.left = all.left.min(m.left);
            all.top = all.top.min(m.top);
            all.right = all.right.max(m.right);
            all.bottom = all.bottom.max(m.bottom);
        }
        Some((block, all))
    }

    /// Where the open popover points.
    pub fn popover_anchor(&self) -> Option<Anchor> {
        let entry = self.text_entry.as_ref()?;
        let marks = self.marks();
        let staff_box = |block: usize, id: &str| {
            let map = &self.board.blocks[block].strip.as_ref()?.map;
            let staff = map.staves.iter().find(|s| s.staff == id)?;
            Some((staff.top, staff.top + staff.height))
        };
        let (block, x, top, bottom) = if let Some((section, what)) = &entry.marking
            && let Some((b, m)) = self.mark_box(section, what)
        {
            (b, m.left, m.top, m.bottom)
        } else if let Some((b, x, top, height)) = marks.caret {
            (b, x, top, top + height)
        } else if let Some((b, e, _)) = marks.events.first() {
            let (top, bottom) = staff_box(*b, &e.staff)?;
            (*b, e.x, top, bottom)
        } else if let Some(&(b, l, t, _, bottom)) = marks.ranges.first() {
            (b, l, t + 1.0, bottom - 1.0)
        } else {
            let c = self.input.cursor.caret.as_ref()?;
            let b = self.board.block_of_section(&c.loc.section)?;
            let map = &self.board.blocks[b].strip.as_ref()?.map;
            let (top, bottom) = staff_box(b, &c.loc.staff)?;
            (b, board::x_of(map, c.at)?, top, bottom)
        };
        let (ox, oy) = self.board.blocks[block].strip_origin();
        let (x, top) = self.camera.to_screen(ox + x, oy + top);
        let (_, bottom) = self.camera.to_screen(0.0, oy + bottom);
        Some(Anchor { x, top, bottom })
    }
}

/// The next note (not a rest or grace note) in an event's voice, or the one
/// before.
fn beside(score: &Score, section: &str, event: &str, back: bool) -> Option<String> {
    let s = score.sections.get(section)?;
    let (staff, v, i) = edit::find_event(s, event)?;
    let voice = &s.staves[&staff].voices[v];
    let sings = |e: &&notare_model::Event| e.grace.is_none() && !e.notes.is_empty();
    let found = if back {
        // At the first note, it stays there.
        voice[..i].iter().rfind(sings).or(voice.get(i))
    } else {
        voice[i + 1..].iter().find(sings)
    };
    found.map(|e| e.id.clone())
}
