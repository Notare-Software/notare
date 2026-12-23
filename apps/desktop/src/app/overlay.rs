//! What floats over the window: the palette, lists, the Find bar and toasts.

use iced::Task;

use super::{Editor, InputMessage, Message, OverlayMessage};
use crate::shell::ListKind;

impl Editor {
    /// Handles a message about what floats over the window.
    pub(super) fn overlay_message(&mut self, message: OverlayMessage) -> Task<Message> {
        match message {
            OverlayMessage::PaletteQuery(q) => {
                if let Some(p) = &mut self.shell.palette {
                    p.query = q;
                    p.selected = 0;
                }
            }
            OverlayMessage::PaletteMove(d) => {
                let n = crate::overlays::palette_matches(self).len();
                if let Some(p) = &mut self.shell.palette
                    && n > 0
                {
                    p.selected = (p.selected as i64 + i64::from(d)).rem_euclid(n as i64) as usize;
                }
            }
            OverlayMessage::PaletteSubmit => {
                let matches = crate::overlays::palette_matches(self);
                let pick = self
                    .shell
                    .palette
                    .as_ref()
                    .and_then(|p| matches.get(p.selected).copied());
                if let Some(cmd) = pick {
                    return self.update(Message::Overlay(OverlayMessage::PalettePick(cmd)));
                }
            }
            OverlayMessage::PalettePick(cmd) => {
                self.shell.palette = None;
                return self.run(cmd);
            }
            OverlayMessage::ListMove(d) => {
                if let Some(l) = &mut self.shell.list
                    && !l.items.is_empty()
                {
                    let n = l.items.len() as i64;
                    l.selected = (l.selected as i64 + i64::from(d)).rem_euclid(n) as usize;
                }
            }
            OverlayMessage::ListPick(i) => {
                let Some(list) = self.shell.list.take() else {
                    return Task::none();
                };
                match list.kind {
                    ListKind::Gallery(g) => {
                        let effect = self.input.pick(&mut self.doc, g, i);
                        return self.effect(effect);
                    }
                    ListKind::Undo => {
                        let before = self.doc.score().clone();
                        let n = self.doc.undo_many(i + 1);
                        self.follow_edit(&before, false);
                        self.status = format!("Undid {n} edits");
                        self.fix_selection();
                    }
                    ListKind::Redo => {
                        let before = self.doc.score().clone();
                        let n = self.doc.redo_many(i + 1);
                        self.follow_edit(&before, true);
                        self.status = format!("Redid {n} edits");
                        self.fix_selection();
                    }
                    ListKind::LastEnding(section) => self.delete_ending(section, i == 0),
                }
            }
            OverlayMessage::ListSubmit => {
                if let Some(i) = self.shell.list.as_ref().map(|l| l.selected) {
                    return self.update(Message::Overlay(OverlayMessage::ListPick(i)));
                }
            }
            OverlayMessage::FindQuery(q) => {
                if let Some(f) = &mut self.shell.find {
                    f.query = q;
                }
            }
            OverlayMessage::FindSubmit => {
                let Some(f) = self.shell.find.clone() else {
                    return Task::none();
                };
                if f.endings {
                    match f.query.trim().parse::<u32>() {
                        Ok(n) if n >= 2 => {
                            self.shell.find = None;
                            self.make_endings(n);
                        }
                        _ => self.status = "Endings come in twos or more: type 2 or more".into(),
                    }
                } else if f.goto {
                    self.shell.find = None;
                    self.go_to_bar(f.query.trim());
                } else {
                    if f.query != self.shell.find_query {
                        self.shell.find_query = f.query.clone();
                        self.shell.find_index = 0;
                    }
                    self.find_next();
                }
            }
            OverlayMessage::About(on) => self.about = on,
            OverlayMessage::Dismiss => {
                if self.shell.list.take().is_none()
                    && self.shell.drum_map.take().is_none()
                    && self.shell.diagram.take().is_none()
                    && self.shell.cues.take().is_none()
                    && self.shell.find.take().is_none()
                    && self.shell.context.take().is_none()
                    && self.shell.palette.take().is_none()
                    && !std::mem::take(&mut self.shell.preferences)
                    && !std::mem::take(&mut self.about)
                {
                    self.shell.start = false;
                }
            }
            OverlayMessage::FieldEscape => {
                if self.text_entry.is_some() {
                    self.text_entry = None;
                } else if self.shell.palette.is_some()
                    || self.shell.find.is_some()
                    || self.shell.drum_map.is_some()
                {
                    return self.update(Message::Overlay(OverlayMessage::Dismiss));
                }
            }
            OverlayMessage::Tick(now) => self.shell.toasts.retain(|t| t.until > now),
            OverlayMessage::CloseToast(id) => self.shell.toasts.retain(|t| t.id != id),
            OverlayMessage::ToastUndo(id) => {
                self.shell.toasts.retain(|t| t.id != id);
                return self.update(Message::Input(InputMessage::Undo));
            }
        }
        Task::none()
    }
}
