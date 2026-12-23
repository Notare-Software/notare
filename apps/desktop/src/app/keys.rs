//! Keys and note input actions, and what they do to the window.

use iced::Task;
use notare_engine::edit::EntryMode;
use notare_engine::input::{Action, Effect, KeyCode, KeyPress, KeyUse, PadKey, Popover, Profile};

use super::{
    CueMessage, DiagramMessage, DrumMessage, Editor, InputMessage, Message, Mode, OverlayMessage,
};
use crate::commands::Cmd;
use crate::keymaps;
use crate::shell::{ListKind, ListOverlay};

impl Editor {
    /// Handles a message about note input, its key map or undo.
    pub(super) fn input_message(&mut self, message: InputMessage) -> Task<Message> {
        match message {
            InputMessage::Undo => {
                let before = self.doc.score().clone();
                if let Some(label) = self.doc.undo() {
                    self.input.forget_graces();
                    self.status = format!("Undid {label}");
                    self.follow_edit(&before, false);
                    self.fix_selection();
                }
            }
            InputMessage::Redo => {
                let before = self.doc.score().clone();
                if let Some(label) = self.doc.redo() {
                    self.status = format!("Redid {label}");
                    self.follow_edit(&before, true);
                    self.fix_selection();
                }
            }
            InputMessage::Toggle => {
                if let Some(key) = self.input.prefs.profile.input_key() {
                    return self.key(key);
                }
                // The key map has no key for it (Finale's N is the natural sign):
                // start at the caret, or the selected section's start.
                if self.input.active {
                    self.input.stop();
                } else if let Some(caret) = self
                    .input
                    .cursor
                    .caret
                    .clone()
                    .or_else(|| self.default_caret())
                {
                    self.input.start(caret);
                }
            }
            InputMessage::Voice(v) => {
                if let Some(c) = &mut self.input.cursor.caret {
                    c.loc.voice = v;
                }
            }
            InputMessage::InsertMode(on) => {
                self.input.mode = if on {
                    EntryMode::Insert
                } else {
                    EntryMode::Overwrite
                };
            }
            InputMessage::InstrumentPitch(on) => {
                self.input.prefs.instrument_pitch = on;
                self.board_options.instrument_pitch = on;
                self.preview_cache = None;
            }
            InputMessage::Profile(p) => {
                self.input.prefs.profile = p;
                self.input.articulation_key = None;
                self.prefs.keyboard = p.id().into();
                self.status = keymaps::of(p).chosen.into();
                self.save_prefs();
            }
            InputMessage::KeypadLayout(layout) => self.input.layout = layout,
        }
        Task::none()
    }

    pub(super) fn key(&mut self, key: KeyPress) -> Task<Message> {
        self.last_click = None;
        if self.text_entry.is_some() {
            return self.popover_key(key);
        }
        // Overlays take Escape and the arrows first.
        if self.shell.palette.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Overlay(OverlayMessage::Dismiss)),
                KeyCode::Up => self.update(Message::Overlay(OverlayMessage::PaletteMove(-1))),
                KeyCode::Down => self.update(Message::Overlay(OverlayMessage::PaletteMove(1))),
                KeyCode::Enter => self.update(Message::Overlay(OverlayMessage::PaletteSubmit)),
                _ => Task::none(),
            };
        }
        if self.shell.list.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Overlay(OverlayMessage::Dismiss)),
                KeyCode::Up => self.update(Message::Overlay(OverlayMessage::ListMove(-1))),
                KeyCode::Down => self.update(Message::Overlay(OverlayMessage::ListMove(1))),
                KeyCode::Enter | KeyCode::Pad(PadKey::Enter) => {
                    self.update(Message::Overlay(OverlayMessage::ListSubmit))
                }
                _ => Task::none(),
            };
        }
        // A dialog keeps its keys from the music.
        if self.shell.drum_map.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Drums(DrumMessage::Cancel)),
                KeyCode::Enter | KeyCode::Pad(PadKey::Enter) => {
                    self.update(Message::Drums(DrumMessage::Save))
                }
                _ => Task::none(),
            };
        }
        if self.shell.cues.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Cues(CueMessage::Cancel)),
                KeyCode::Enter | KeyCode::Pad(PadKey::Enter) => {
                    self.update(Message::Cues(CueMessage::Save))
                }
                _ => Task::none(),
            };
        }
        if self.shell.diagram.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Diagram(DiagramMessage::Cancel)),
                KeyCode::Enter | KeyCode::Pad(PadKey::Enter) => {
                    self.update(Message::Diagram(DiagramMessage::Save))
                }
                _ => Task::none(),
            };
        }
        if key.code == KeyCode::Escape
            && (self.shell.context.is_some()
                || self.shell.find.is_some()
                || self.shell.preferences
                || self.about
                || self.shell.start)
        {
            return self.update(Message::Overlay(OverlayMessage::Dismiss));
        }
        // The profile's keys win. First its window keys (panels, the
        // palette, Find, Fit)...
        let profile = self.input.prefs.profile;
        if let Some((_, cmd)) = keymaps::window_keys(profile)
            .into_iter()
            .find(|(k, _)| *k == key)
        {
            self.input.articulation_key = None;
            // Finale's Ctrl+Shift+P goes between Edit and Preview.
            if cmd == Cmd::PreviewMode && self.mode == Mode::Preview {
                return self.run(Cmd::EditMode);
            }
            return self.run(cmd);
        }
        // ...then the app-wide keys, which no profile's note input takes...
        if let Some((_, cmd)) = crate::commands::app_wide()
            .into_iter()
            .find(|(k, _)| *k == key)
        {
            return self.run(cmd);
        }
        // ...then its note input keys.
        if self.mode == Mode::Preview {
            return Task::none();
        }
        if self.blocked(profile.key_use(key)) {
            return Task::none();
        }
        // A selected marking: Delete removes it, and Return in Dorico opens
        // it again. Any other key goes back to the notes.
        if let Some((section, marking)) = self.selected_mark.take() {
            if let Some(task) = self.cue_key(&section, &marking, key) {
                self.selected_mark = Some((section, marking));
                return task;
            }
            match key.code {
                KeyCode::Delete | KeyCode::Backspace => {
                    return self.remove_marking(&section, &marking);
                }
                KeyCode::Enter if profile == Profile::Dorico => {
                    return self.reopen_marking(section, marking);
                }
                KeyCode::Escape => return Task::none(),
                _ => {}
            }
        }
        // Starting input with nothing selected starts at the selected section.
        if profile.toggles_input(key)
            && !self.input.active
            && self.input.cursor.selected.is_none()
            && self.input.cursor.range.is_none()
            && self.input.cursor.caret.is_none()
            && let Some(caret) = self.default_caret()
        {
            self.input.start(caret);
            return Task::none();
        }
        // Finale's caret is on as soon as a duration is chosen.
        if profile.starts_input(key)
            && !self.input.active
            && self.input.cursor.selected.is_none()
            && let Some(caret) = self
                .input
                .cursor
                .caret
                .clone()
                .or_else(|| self.default_caret())
        {
            self.input.start(caret);
        }
        let effect = self.input.key(&mut self.doc, key);
        self.effect(effect)
    }

    /// Acts on what a note input key did.
    pub(crate) fn effect(&mut self, effect: Effect) -> Task<Message> {
        match effect {
            Effect::Unhandled => {}
            Effect::State => self.status.clear(),
            Effect::Edited(_) => {
                self.status.clear();
                self.refresh_board();
                self.follow_caret();
            }
            Effect::Popover(popover) => return self.open_popover(popover),
            Effect::Status(s) => self.status = s,
            Effect::Gallery(g) => {
                self.shell.list = Some(ListOverlay {
                    kind: ListKind::Gallery(g),
                    items: self.input.items(self.doc.score(), g),
                    selected: 0,
                });
            }
        }
        Task::none()
    }

    /// Runs a note input action from the ribbon, a menu, the Keypad or the
    /// palette.
    pub(crate) fn act(&mut self, action: Action) -> Task<Message> {
        let what = match action {
            Action::Popover(Popover::Lyrics) => KeyUse::Lyrics,
            _ => KeyUse::Edits,
        };
        if self.mode == Mode::Preview || self.blocked(what) {
            return Task::none();
        }
        let effect = self.input.run(&mut self.doc, action);
        self.effect(effect)
    }
}
