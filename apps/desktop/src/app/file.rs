//! Opening and saving.

use iced::Task;
use notare_engine::templates;

use super::{Editor, FileMessage, Message};
use crate::files;
use crate::shell::Shell;

impl Editor {
    /// Handles a message about files.
    pub(super) fn file_message(&mut self, message: FileMessage) -> Task<Message> {
        match message {
            FileMessage::New(template) => {
                let score = templates::new_score(template, "Untitled");
                let shell = std::mem::take(&mut self.shell);
                *self = Editor::new(score, None, self.renderer.clone(), self.prefs.clone());
                self.shell = Shell {
                    start: false,
                    ..shell
                };
                self.status = format!("New {} score", template.name());
            }
            FileMessage::Open => {
                if let Some(path) = files::pick_open() {
                    self.open(&path);
                }
            }
            FileMessage::OpenRecent(path) => self.open(&path),
            FileMessage::Save => return self.save(false),
            FileMessage::SaveAs => return self.save(true),
        }
        Task::none()
    }

    /// Opens a file in this window.
    pub fn open(&mut self, path: &std::path::Path) {
        match files::open(path) {
            Ok(opened) => {
                let read_only = opened.read_only;
                self.prefs.add_recent(&opened.path);
                self.save_prefs();
                let shell = std::mem::take(&mut self.shell);
                *self = Editor::new(
                    opened.score,
                    Some(opened.path),
                    self.renderer.clone(),
                    self.prefs.clone(),
                );
                self.shell = Shell {
                    start: false,
                    ..shell
                };
                self.read_only = read_only;
                if read_only {
                    self.status = "This file is from a newer Notare: it opens read-only".into();
                }
            }
            Err(e) => {
                self.toast(e.clone(), true, false);
                self.status = e;
            }
        }
    }

    pub(super) fn save(&mut self, ask: bool) -> Task<Message> {
        if self.read_only {
            self.status = "This file is from a newer Notare and cannot be saved over".into();
            return Task::none();
        }
        let path = match (&self.path, ask) {
            (Some(p), false) => Some(p.clone()),
            _ => files::pick_save(self.doc.score().info.title.as_deref().unwrap_or("")),
        };
        if let Some(path) = path {
            self.save_to(&path);
        }
        Task::none()
    }

    /// Saves to a path.
    pub fn save_to(&mut self, path: &std::path::Path) {
        match files::save(path, self.doc.score()) {
            Ok(()) => {
                self.doc.mark_saved();
                self.path = Some(path.to_owned());
                self.prefs.add_recent(path);
                self.save_prefs();
                self.status = format!("Saved {}", path.display());
            }
            Err(e) => self.status = e,
        }
    }
}
