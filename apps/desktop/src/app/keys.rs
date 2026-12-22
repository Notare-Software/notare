//! Keys and note input actions, and what they do to the window.

use iced::Task;
use notare_engine::input::{Action, Effect, KeyCode, KeyPress, KeyUse, PadKey, Popover, Profile};

use super::{Editor, Message, Mode};
use crate::commands::Cmd;
use crate::keymaps;
use crate::shell::{ListKind, ListOverlay};

impl Editor {
    pub(super) fn key(&mut self, key: KeyPress) -> Task<Message> {
        self.last_click = None;
        if self.text_entry.is_some() {
            return self.popover_key(key);
        }
        // Overlays take Escape and the arrows first.
        if self.shell.palette.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Dismiss),
                KeyCode::Up => self.update(Message::PaletteMove(-1)),
                KeyCode::Down => self.update(Message::PaletteMove(1)),
                KeyCode::Enter => self.update(Message::PaletteSubmit),
                _ => Task::none(),
            };
        }
        if self.shell.list.is_some() {
            return match key.code {
                KeyCode::Escape => self.update(Message::Dismiss),
                KeyCode::Up => self.update(Message::ListMove(-1)),
                KeyCode::Down => self.update(Message::ListMove(1)),
                KeyCode::Enter | KeyCode::Pad(PadKey::Enter) => self.update(Message::ListSubmit),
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
            return self.update(Message::Dismiss);
        }
        // The profile's keys win. First its window keys (panels, the
        // palette, Find, Fit)...
        let profile = self.input.profile;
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
            && self.input.selected.is_none()
            && self.input.range.is_none()
            && self.input.caret.is_none()
            && let Some(caret) = self.default_caret()
        {
            self.input.start(caret);
            return Task::none();
        }
        // Finale's caret is on as soon as a duration is chosen.
        if profile.starts_input(key)
            && !self.input.active
            && self.input.selected.is_none()
            && let Some(caret) = self.input.caret.clone().or_else(|| self.default_caret())
        {
            self.input.start(caret);
        }
        let effect = self.input.key(&mut self.doc, key);
        self.effect(effect)
    }

    /// Refuses changes where notes can't change: a linked repeat (only its
    /// lyrics are its own) and a read-only file.
    pub(crate) fn blocked(&mut self, what: KeyUse) -> bool {
        if what == KeyUse::Navigates {
            return false;
        }
        if let Some(block) = self.block()
            && !block.editable()
            && what != KeyUse::Lyrics
            && (self.input.selected.is_some() || self.input.range.is_some())
        {
            self.status = "This is a linked repeat: its notes are the source's. Use Make independent to change them.".into();
            return true;
        }
        if self.read_only {
            self.status = "This file is from a newer Notare and opens read-only".into();
            return true;
        }
        false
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
                    items: notare_engine::input::gallery_items(g),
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
