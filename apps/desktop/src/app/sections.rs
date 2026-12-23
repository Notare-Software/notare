//! Sections: selecting one, acting on its arrangement entry, and alternate
//! endings.

use iced::Task;
use notare_engine::edit::{Command, Loc, section_label};
use notare_engine::input::Caret;
use notare_model::{Fraction, Key, KeyMode, Tempo, TimeSignature};

use super::{Editor, EntryAction, Message, SectionMessage};
use crate::shell::{FindBar, ListKind, ListOverlay};

impl Editor {
    /// Handles a message about the arrangement or the selected section.
    pub(super) fn section_message(&mut self, message: SectionMessage) -> Task<Message> {
        match message {
            SectionMessage::SelectEntry(i) => {
                if let Some(b) = self.board.block_of_entry(i) {
                    self.select_block(Some(b));
                    self.scroll_to_block(b);
                }
            }
            SectionMessage::SelectBlock(b) => {
                self.select_block(Some(b));
                self.scroll_to_block(b);
            }
            SectionMessage::Entry(action) => self.entry_action(action),
            SectionMessage::NewName(s) => self.forms.new_section = s,
            SectionMessage::Add => {
                // Blank for a section without a name.
                let name = self.forms.new_section.trim().to_owned();
                let after = self.block().and_then(|b| b.entry);
                let after = after.or_else(|| self.doc.score().arrangement.len().checked_sub(1));
                if let Some(out) = self.apply(Command::AddSection { name, after }) {
                    self.forms.new_section.clear();
                    self.refresh_board();
                    if let Some(b) = out.entry.and_then(|e| self.board.block_of_entry(e)) {
                        self.select_block(Some(b));
                        self.scroll_to_block(b);
                        self.caret_to_section_start();
                    }
                }
            }
            SectionMessage::Name(s) => self.forms.name = s,
            SectionMessage::SubmitName => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let name = self.forms.name.clone();
                    self.apply(Command::RenameSection { section, name });
                }
            }
            SectionMessage::Key(fifths) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    self.apply(Command::SetKey {
                        section,
                        key: Key {
                            fifths,
                            mode: Some(KeyMode::Major),
                            ..Key::default()
                        },
                    });
                }
            }
            SectionMessage::Time(beats, beat_type) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    self.apply(Command::SetTime {
                        section,
                        time: TimeSignature::new(beats, beat_type),
                    });
                }
            }
            SectionMessage::TempoBpm(s) => self.forms.bpm = s,
            SectionMessage::TempoText(s) => self.forms.tempo_text = s,
            SectionMessage::SubmitTempo => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let text =
                        Some(self.forms.tempo_text.trim().to_owned()).filter(|t| !t.is_empty());
                    let bpm: Option<f64> = self.forms.bpm.trim().parse().ok();
                    let old = self
                        .doc
                        .score()
                        .sections
                        .get(&section)
                        .and_then(|s| s.tempo.clone());
                    let tempo = match (bpm, &text) {
                        (None, None) => None,
                        _ => Some(Tempo {
                            text,
                            beat_unit: Fraction::new(1, 4),
                            bpm: bpm.unwrap_or(100.0),
                            metronome: Some(bpm.is_some()),
                            feel: old.as_ref().and_then(|t| t.feel),
                            swing: old.and_then(|t| t.swing),
                            offset: None,
                            extra: Default::default(),
                        }),
                    };
                    self.apply(Command::SetTempo { section, tempo });
                }
            }
            SectionMessage::Pickup(num, den) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let pickup = (num > 0).then(|| Fraction::new(num, den));
                    if self.apply(Command::SetPickup { section, pickup }).is_some() {
                        self.refresh_board();
                        self.caret_to_section_start();
                    }
                }
            }
            SectionMessage::Transpose(semitones) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    self.apply(Command::TransposeSection {
                        section,
                        semitones,
                        flip: false,
                    });
                }
            }
            SectionMessage::ToggleHidden(inst) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let mut hidden = self.doc.score().sections[&section]
                        .hidden_instruments
                        .clone();
                    if let Some(i) = hidden.iter().position(|h| *h == inst) {
                        hidden.remove(i);
                    } else {
                        hidden.push(inst);
                    }
                    self.apply(Command::SetHiddenInstruments {
                        section,
                        instruments: hidden,
                    });
                }
            }
            SectionMessage::ToggleCollapsed => {
                if let Some(section) = self.selected_section().map(str::to_owned)
                    && !self.board_options.collapsed.remove(&section)
                {
                    self.board_options.collapsed.insert(section);
                }
            }
        }
        Task::none()
    }

    pub(super) fn select_block(&mut self, block: Option<usize>) {
        let before = self.selected_section().map(str::to_owned);
        self.selected_block = block.filter(|b| *b < self.board.blocks.len());
        // Selecting another section takes the caret (and note input) to its
        // start, so N and typing go where you are looking.
        let now = self.selected_section().map(str::to_owned);
        if now.is_some() && now != before {
            self.caret_to_section_start();
        }
        if let Some(section) = self
            .selected_section()
            .and_then(|id| self.doc.score().sections.get(id))
        {
            self.forms.name = section.name.clone();
            self.forms.bpm = section
                .tempo
                .as_ref()
                .map(|t| t.bpm.to_string())
                .unwrap_or_default();
            self.forms.tempo_text = section
                .tempo
                .as_ref()
                .and_then(|t| t.text.clone())
                .unwrap_or_default();
        }
    }

    /// Points the caret at the start of the selected section (the pick-up,
    /// if it has one), moving note input there when it is on.
    pub(super) fn caret_to_section_start(&mut self) {
        let Some(caret) = self.default_caret() else {
            return;
        };
        self.input.cursor.deselect();
        if self.input.active {
            self.input.start(caret);
        } else {
            self.input.cursor.caret = Some(caret);
        }
    }

    /// The start of the selected section's first staff.
    pub(crate) fn default_caret(&self) -> Option<Caret> {
        let block = self
            .block()
            .filter(|b| b.editable())
            .or_else(|| self.board.blocks.iter().find(|b| b.editable()))?;
        let staff = block.strip.as_ref()?.map.staves.first()?.staff.clone();
        Some(Caret {
            loc: Loc {
                section: block.section.clone(),
                staff,
                voice: 0,
            },
            at: Fraction::ZERO,
            pitch: None,
        })
    }

    pub(super) fn entry_action(&mut self, action: EntryAction) {
        let Some(index) = self.block().and_then(|b| b.entry) else {
            self.status = "Select a section in the arrangement first".into();
            return;
        };
        let section = self.selected_section().unwrap_or_default().to_owned();
        let n = self.doc.score().arrangement.len();
        let command = match action {
            EntryAction::LinkedRepeat => Command::LinkedRepeat { index },
            EntryAction::Duplicate => Command::Duplicate { index },
            EntryAction::MakeIndependent => Command::MakeIndependent { index },
            EntryAction::AddEnding => {
                let base = self.doc.score().sections[&section]
                    .ending_of
                    .clone()
                    .unwrap_or(section);
                Command::AddAlternateEnding { section: base }
            }
            EntryAction::Delete => {
                let ending_of = self.doc.score().sections[&section].ending_of.clone();
                if let Some(base) = ending_of {
                    self.ask_delete_ending(&section, &base);
                    return;
                }
                Command::RemoveEntry { index }
            }
            EntryAction::Up if index > 0 => Command::MoveEntry {
                from: index,
                to: index - 1,
            },
            EntryAction::Down if index + 1 < n => Command::MoveEntry {
                from: index,
                to: index + 1,
            },
            EntryAction::Up | EntryAction::Down => return,
        };
        let delete = action == EntryAction::Delete;
        if let Some(out) = self.apply(command) {
            self.refresh_board();
            let entry = out
                .entry
                .or(if delete { index.checked_sub(1) } else { None });
            let block = entry.and_then(|e| self.board.block_of_entry(e));
            self.select_block(block);
            if delete {
                self.fix_selection();
            }
        }
    }

    /// The bar selection Make alternate endings works on: the section and
    /// where the endings start, when the selection runs to the section's end
    /// in a section that can take endings.
    pub(crate) fn endings_range(&self) -> Option<(String, Fraction)> {
        let r = self.input.cursor.range.as_ref()?;
        let score = self.doc.score();
        let s = score.sections.get(&r.section)?;
        if s.ending_of.is_some()
            || score
                .sections
                .values()
                .any(|x| x.ending_of.as_deref() == Some(r.section.as_str()))
        {
            return None;
        }
        let bars = notare_engine::bars::section_bars(s);
        let last = bars.last()?;
        // The bar the selection starts in, and never the first bar.
        let start = bars.iter().rev().find(|b| b.start <= r.from)?.start;
        (r.to >= last.end() && start > Fraction::ZERO).then(|| (r.section.clone(), start))
    }

    /// Deleting an ending: with two, asks what becomes of the other one;
    /// with more, deletes it.
    pub(super) fn ask_delete_ending(&mut self, ending: &str, base: &str) {
        let score = self.doc.score();
        let count = score
            .sections
            .values()
            .filter(|s| s.ending_of.as_deref() == Some(base))
            .count();
        if count != 2 {
            self.delete_ending(ending.to_owned(), true);
            return;
        }
        let other = score
            .sections
            .iter()
            .find(|(_, s)| {
                s.ending_of.as_deref() == Some(base)
                    && s.ending_number != score.sections[ending].ending_number
            })
            .map_or_else(
                || "the other ending".to_owned(),
                |(id, _)| section_label(score, id),
            );
        let base_name = section_label(score, base);
        self.shell.list = Some(ListOverlay {
            kind: ListKind::LastEnding(ending.to_owned()),
            items: vec![
                format!("Merge {other} into {base_name}"),
                "Delete both endings".into(),
            ],
            selected: 0,
        });
    }

    pub(super) fn delete_ending(&mut self, section: String, merge_last: bool) {
        if let Some(out) = self.apply(Command::DeleteEnding {
            section,
            merge_last,
        }) {
            self.refresh_board();
            if let Some(b) = out.entry.and_then(|e| self.board.block_of_entry(e)) {
                self.select_block(Some(b));
                self.scroll_to_block(b);
            }
            self.status = "Deleted the ending".into();
        }
    }

    /// Asks how many alternate endings to make.
    pub(crate) fn open_endings_prompt(&mut self) -> Task<Message> {
        if self.endings_range().is_none() {
            self.status = "Select the section's last bars first".into();
            return Task::none();
        }
        self.shell.find = Some(FindBar {
            query: "2".into(),
            goto: false,
            endings: true,
        });
        iced::widget::operation::focus(crate::overlays::FIND_INPUT)
    }

    /// Makes `count` alternate endings from the selected last bars.
    pub(crate) fn make_endings(&mut self, count: u32) {
        let Some((section, from)) = self.endings_range() else {
            return;
        };
        if let Some(out) = self.apply(Command::EndingsFromBars {
            section,
            from,
            count,
        }) {
            self.input.cursor.deselect();
            self.refresh_board();
            if let Some(b) = out.entry.and_then(|e| self.board.block_of_entry(e)) {
                self.select_block(Some(b));
                self.scroll_to_block(b);
                self.caret_to_section_start();
            }
            self.status = format!(
                "Made {count} alternate ending{}",
                if count == 1 { "" } else { "s" }
            );
        }
    }
}
