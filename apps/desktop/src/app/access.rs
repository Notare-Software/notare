//! Whether the score can change now.

use notare_engine::input::KeyUse;

use super::{Editor, Mode};

impl Editor {
    /// Whether the window offers changes to the score: in Edit, and not for
    /// a file from a newer Notare.
    pub(crate) fn editing(&self) -> bool {
        self.mode == Mode::Edit && !self.read_only
    }

    /// True for a file from a newer Notare, and says so in the status bar.
    pub(super) fn refuses_edits(&mut self) -> bool {
        if self.read_only {
            self.status = "This file is from a newer Notare and opens read-only".into();
        }
        self.read_only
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
            && (self.input.cursor.selected.is_some() || self.input.cursor.range.is_some())
        {
            self.status = "This is a linked repeat: its notes are the source's. Use Make independent to change them.".into();
            return true;
        }
        self.refuses_edits()
    }
}
