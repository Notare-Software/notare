//! Cues on the canvas: the dialog that adds cue notes for other players, and
//! making a cue longer or shorter.

use iced::{Point, Task};
use notare_engine::bars::time_at;
use notare_engine::edit::bar_at;
use notare_engine::input::{CueReader, KeyCode, KeyPress, KeyUse, Marking, cue_of};
use notare_model::Fraction;

use super::{CueMessage, Editor, Message};
use crate::board;

/// How near an end of a cue's label the pointer takes hold of it, in staff
/// spaces.
const GRIP: f32 = 1.0;

/// The Add Cue Notes dialog: who gets the selected music.
#[derive(Debug, Clone, PartialEq)]
pub struct CueDraft {
    /// The players, each with whether they are ticked.
    pub readers: Vec<(CueReader, bool)>,
}

/// An end of a cue being dragged.
#[derive(Debug, Clone, PartialEq)]
pub struct CueDrag {
    pub section: String,
    pub marking: Marking,
    /// The end, and not the start.
    pub end: bool,
    /// Where it would go.
    pub to: Fraction,
}

impl Editor {
    /// Handles a message from the Add Cue Notes dialog.
    pub(super) fn cue_message(&mut self, message: CueMessage) -> Task<Message> {
        match message {
            CueMessage::Open => match self.input.cue_readers(self.doc.score()) {
                Some(readers) if !readers.is_empty() => {
                    let readers = readers.into_iter().map(|r| (r, false));
                    self.shell.cues = Some(CueDraft {
                        readers: readers.collect(),
                    });
                }
                Some(_) => self.status = "Cue notes need another instrument to go to".into(),
                None => self.status = "Select the notes to show as a cue first".into(),
            },
            CueMessage::Tick(i, on) => {
                let draft = self.shell.cues.as_mut();
                if let Some(reader) = draft.and_then(|d| d.readers.get_mut(i)) {
                    reader.1 = on;
                }
            }
            CueMessage::Save => {
                let Some(draft) = self.shell.cues.take() else {
                    return Task::none();
                };
                if self.blocked(KeyUse::Edits) {
                    return Task::none();
                }
                let ticked = draft.readers.into_iter().filter(|r| r.1);
                let staves: Vec<String> = ticked.map(|r| r.0.staff).collect();
                let effect = self.input.add_cues(&mut self.doc, &staves);
                return self.effect(effect);
            }
            CueMessage::Cancel => self.shell.cues = None,
        }
        Task::none()
    }

    /// Paste as Cue: shows the copied music over the selected rests.
    pub(crate) fn paste_as_cue(&mut self) -> Task<Message> {
        let Some(clip) = self.clipboard.clone() else {
            return Task::none();
        };
        let effect = self.input.paste_as_cue(&mut self.doc, &clip);
        self.effect(effect)
    }

    /// Shift and an arrow with a cue selected: its end moves by a beat, or
    /// with Ctrl by a bar. `None` for any other key.
    pub(super) fn cue_key(
        &mut self,
        section: &str,
        marking: &Marking,
        key: KeyPress,
    ) -> Option<Task<Message>> {
        let later = match key.code {
            KeyCode::Right => true,
            KeyCode::Left => false,
            _ => return None,
        };
        if !key.mods.shift {
            return None;
        }
        let score = self.doc.score();
        let cue = cue_of(score, section, marking)?;
        let end = cue.at + cue.dur;
        let s = &score.sections[section];
        // Just before the end is the bar and the beat that are given up.
        let inside = end - Fraction::new(1, 1024);
        let (start, stop) = bar_at(s, if later { end } else { inside });
        let to = if key.mods.command {
            if later { stop } else { start }
        } else {
            let beat = Fraction::new(1, i64::from(time_at(s, start).beat_type));
            if later {
                (end + beat).min(stop)
            } else {
                (end - beat).max(start)
            }
        };
        let effect = self
            .input
            .resize_cue(&mut self.doc, section, marking, true, to);
        Some(self.effect(effect))
    }

    /// Takes hold of an end of a cue's label at the pointer.
    pub(super) fn grip_cue(&self, at: Point) -> Option<CueDrag> {
        let (bx, by) = self.camera.to_board(at.x, at.y);
        let hit = self.board.hit(bx, by)?;
        let block = &self.board.blocks[hit.block];
        if self.input.active || self.read_only || !block.editable() {
            return None;
        }
        let mark = &block.strip.as_ref()?.map.marks[hit.mark?];
        let marking = crate::popovers::marking(mark);
        let cue = cue_of(self.doc.score(), &block.section, &marking)?;
        let x = hit.local.0;
        let end = mark.right - x < GRIP;
        (end || x - mark.left < GRIP).then(|| CueDrag {
            section: block.section.clone(),
            end,
            to: if end { cue.at + cue.dur } else { cue.at },
            marking,
        })
    }

    /// Follows the pointer with the end of a cue: to the nearest beat.
    pub(super) fn drag_cue(&mut self, at: Point) {
        let Some(drag) = &self.cue_drag else { return };
        let Some((bi, _)) = self.mark_box(&drag.section, &drag.marking) else {
            return;
        };
        let (bx, _) = self.camera.to_board(at.x, at.y);
        let block = &self.board.blocks[bi];
        let Some(strip) = &block.strip else { return };
        let x = bx - block.strip_origin().0;
        let bars = &strip.map.bars;
        let Some(bar) = bars.iter().find(|b| x < b.right).or(bars.last()) else {
            return;
        };
        let section = &self.doc.score().sections[&drag.section];
        let beat = Fraction::new(1, i64::from(time_at(section, bar.start).beat_type));
        let mut to = board::snap(bar, x, beat);
        if (bar.right - x).abs() < (bar.x(to) - x).abs() {
            to = bar.end;
        }
        if let Some(drag) = &mut self.cue_drag {
            drag.to = to;
        }
    }

    /// Lets go of the end of a cue.
    pub(super) fn drop_cue(&mut self) -> Task<Message> {
        let Some(drag) = self.cue_drag.take() else {
            return Task::none();
        };
        let effect = self.input.resize_cue(
            &mut self.doc,
            &drag.section,
            &drag.marking,
            drag.end,
            drag.to,
        );
        self.effect(effect)
    }

    /// Whether the selection has music that can be a cue for someone.
    pub(crate) fn can_give_cues(&self) -> bool {
        let readers = self.input.cue_readers(self.doc.score());
        readers.is_some_and(|r| !r.is_empty())
    }
}
