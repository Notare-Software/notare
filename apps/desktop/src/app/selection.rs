//! The selection: after an undo, all of a section, and the clipboard.

use notare_engine::edit::Command;
use notare_engine::input::Effect;
use notare_model::Fraction;

use super::Editor;
use crate::shell::{ListKind, ListOverlay};

impl Editor {
    /// Moves the caret with an undo or redo on its staff and voice: after
    /// an undo, to where the undone music started (so a note typed next
    /// replaces it); after a redo, to where the redone music ends.
    pub(super) fn follow_edit(&mut self, before: &notare_model::Score, redo: bool) {
        let Some(caret) = &self.input.cursor.caret else {
            return;
        };
        let voice_of = |score: &notare_model::Score| -> Vec<notare_model::Event> {
            score
                .sections
                .get(&caret.loc.section)
                .and_then(|s| s.staves.get(&caret.loc.staff))
                .and_then(|c| c.voices.get(caret.loc.voice))
                .cloned()
                .unwrap_or_default()
        };
        let (old, new) = (voice_of(before), voice_of(self.doc.score()));
        let at = if redo {
            // The end of the last event that differs, counting from the end.
            let same_tail = old
                .iter()
                .rev()
                .zip(new.iter().rev())
                .take_while(|(a, b)| a == b)
                .count();
            if same_tail == new.len() {
                return;
            }
            let e = &new[new.len() - same_tail - 1];
            e.at + e.dur
        } else {
            let same_head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
            let first = [old.get(same_head), new.get(same_head)]
                .into_iter()
                .flatten()
                .map(|e| e.at)
                .min();
            match first {
                Some(at) => at,
                None => return,
            }
        };
        if let Some(c) = &mut self.input.cursor.caret {
            c.at = at;
        }
    }

    /// After undo or redo: drop a selection that no longer exists.
    pub(super) fn fix_selection(&mut self) {
        self.selected_mark = None;
        if let Some((section, event)) = &self.input.cursor.selected
            && notare_engine::input::extent(self.doc.score(), section, event).is_none()
        {
            self.input.cursor.selected = None;
        }
        if let Some(c) = &self.input.cursor.caret
            && !self.doc.score().sections.contains_key(&c.loc.section)
        {
            self.input.cursor.caret = None;
            self.input.stop();
        }
    }

    /// Selects the whole section as a passage (Ctrl+A).
    pub(crate) fn select_all(&mut self) {
        let Some(section) = self
            .input
            .cursor
            .caret
            .as_ref()
            .map(|c| c.loc.section.clone())
            .or_else(|| self.input.cursor.selected.as_ref().map(|s| s.0.clone()))
            .or_else(|| self.selected_section().map(str::to_owned))
        else {
            return;
        };
        let score = self.doc.score();
        let Some(s) = score.sections.get(&section) else {
            return;
        };
        let staves = score
            .instruments
            .iter()
            .flat_map(|i| i.staves.iter().map(|st| st.id.clone()))
            .collect();
        self.input.stop();
        self.input.cursor.range = Some(notare_engine::input::Range {
            section,
            staves,
            from: Fraction::ZERO,
            to: notare_engine::bars::section_length(s),
        });
    }

    /// Copy (and with `cut`, Cut): puts the selection on the clipboard.
    pub(crate) fn copy_selection(&mut self, cut: bool) {
        let Some(clip) = self.input.copy(&self.doc) else {
            self.status = "Select a note or a bar to copy".into();
            return;
        };
        self.clipboard = Some(clip);
        if cut {
            if self.input.cursor.range.is_some() {
                let effect = self.input.clear_passage(&mut self.doc);
                let _ = self.effect(effect.unwrap_or_else(|e| Effect::Status(e.to_string())));
            } else if let Some((section, event)) = self.input.cursor.selected.clone() {
                self.apply(Command::DeleteEvent { section, event });
            }
        }
    }

    /// Paste: writes the clipboard at the selection or the caret.
    pub(crate) fn paste(&mut self) {
        let Some(clip) = self.clipboard.clone() else {
            return;
        };
        let Some(target) = self.input.paste_target(self.doc.score()) else {
            self.status = "Select a bar or a note to paste at".into();
            return;
        };
        let effect = self.input.paste(&mut self.doc, &clip, &target);
        let _ = self.effect(effect);
    }

    /// Opens a list overlay of the undo or redo history.
    pub(crate) fn open_history(&mut self, redo: bool) {
        let items: Vec<String> = if redo {
            self.doc.redo_labels()
        } else {
            self.doc.undo_labels()
        }
        .into_iter()
        .map(str::to_owned)
        .collect();
        if items.is_empty() {
            return;
        }
        self.shell.list = Some(ListOverlay {
            kind: if redo { ListKind::Redo } else { ListKind::Undo },
            items,
            selected: 0,
        });
    }
}
