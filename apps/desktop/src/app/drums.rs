//! The list of drums beside the canvas and the Drum map dialog.

use iced::Task;
use notare_engine::edit::{Command, drums_in_use, slug};
use notare_engine::input::{KeyUse, written_drums};
use notare_model::{Drum, Extra, StemDirection};

use super::{DrumMessage, Editor, Message};

/// The Drum map dialog: the drum map as it will be when it is saved.
#[derive(Debug, Clone)]
pub struct DrumMapDraft {
    /// The staff the drums are of.
    pub staff: String,
    /// Its instrument's name.
    pub instrument: String,
    /// How many lines the staff has.
    pub lines: u8,
    /// The drums from the highest, with their ids. A new one has none yet.
    pub drums: Vec<(Option<String>, Drum)>,
    /// The drums the music uses, which stay.
    pub used: Vec<String>,
    /// Why it could not be saved.
    pub error: Option<String>,
}

impl Editor {
    /// Handles a message from the list of drums or the Drum map dialog.
    pub(super) fn drum_message(&mut self, message: DrumMessage) -> Task<Message> {
        match message {
            DrumMessage::Enter(drum) => {
                if self.blocked(KeyUse::Edits) {
                    return Task::none();
                }
                let effect = self.input.enter_drum(&mut self.doc, &drum);
                return self.effect(effect);
            }
            DrumMessage::Edit => self.shell.drum_map = self.drum_map_draft(),
            DrumMessage::Save => self.save_drum_map(),
            DrumMessage::Cancel => self.shell.drum_map = None,
            DrumMessage::Add => {
                if let Some(draft) = &mut self.shell.drum_map {
                    draft.error = None;
                    draft.drums.push((
                        None,
                        Drum {
                            name: String::new(),
                            position: 4.min(2 * (draft.lines as i8 - 1)),
                            head: None,
                            stem: Some(StemDirection::Up),
                            midi: None,
                            extra: Extra::default(),
                        },
                    ));
                }
            }
            DrumMessage::Remove(i) => {
                if let Some(draft) = &mut self.shell.drum_map
                    && i < draft.drums.len()
                {
                    draft.error = None;
                    draft.drums.remove(i);
                }
            }
            DrumMessage::Name(i, name) => self.draft_drum(i, |d| d.name = name),
            DrumMessage::Position(i, position) => self.draft_drum(i, |d| d.position = position),
            DrumMessage::Head(i, head) => self.draft_drum(i, |d| d.head = head),
            DrumMessage::Stem(i, stem) => self.draft_drum(i, |d| d.stem = stem),
            DrumMessage::Sound(i, midi) => self.draft_drum(i, |d| d.midi = midi),
        }
        Task::none()
    }

    /// Changes one drum of the dialog.
    fn draft_drum(&mut self, i: usize, change: impl FnOnce(&mut Drum)) {
        if let Some(draft) = &mut self.shell.drum_map
            && let Some((_, drum)) = draft.drums.get_mut(i)
        {
            draft.error = None;
            change(drum);
        }
    }

    /// The drum map of the staff with the caret or selection, to edit.
    fn drum_map_draft(&self) -> Option<DrumMapDraft> {
        let score = self.doc.score();
        let staff = self.input.kit(score)?;
        let (instrument, _) = score.staff(&staff.id)?;
        let drums = written_drums(staff).into_iter().rev();
        Some(DrumMapDraft {
            staff: staff.id.clone(),
            instrument: instrument.name.clone(),
            lines: staff.lines.unwrap_or(5),
            drums: drums
                .map(|(id, d)| (Some(id.to_owned()), d.clone()))
                .collect(),
            used: drums_in_use(score, &staff.id),
            error: None,
        })
    }

    /// Saves the dialog's drum map as one edit. It stays open when something
    /// is wrong with it.
    fn save_drum_map(&mut self) {
        let Some(draft) = self.shell.drum_map.clone() else {
            return;
        };
        let score = self.doc.score();
        let Some((_, staff)) = score.staff(&draft.staff) else {
            self.shell.drum_map = None;
            return;
        };
        // The drums keep their order in the file, with new ones after them.
        let mut drums = staff.drums.clone();
        drums.retain(|id, _| draft.drums.iter().any(|d| d.0.as_ref() == Some(id)));
        for (id, mut drum) in draft.drums {
            drum.name = drum.name.trim().to_owned();
            let id = id.unwrap_or_else(|| {
                let base = slug(&drum.name);
                let free = |id: &String| !drums.contains_key(id) && !staff.drums.contains_key(id);
                let more = (2..).map(|n| format!("{base}-{n}"));
                let mut ids = std::iter::once(base.clone()).chain(more);
                ids.find(free).expect("some id is free")
            });
            drums.insert(id, drum);
        }
        if drums == staff.drums {
            self.shell.drum_map = None;
            return;
        }
        let staff = draft.staff;
        let done = self.doc.apply(Command::SetDrumMap { staff, drums });
        match done {
            Ok(_) => {
                self.shell.drum_map = None;
                self.status = "Drum map changed".into();
                self.refresh_board();
            }
            Err(e) => {
                if let Some(draft) = &mut self.shell.drum_map {
                    draft.error = Some(e.to_string());
                }
            }
        }
    }
}
