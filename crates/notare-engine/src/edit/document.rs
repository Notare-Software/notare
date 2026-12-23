//! A score being edited, with undo and redo.
//!
//! Undo keeps a copy of the score from before each command. Scores are small
//! (a few hundred kilobytes at most), so this is cheap and can never get out
//! of step with the commands.

use notare_model::Score;

use crate::bars;

use super::command::Command;
use super::place::{ensure_voice, fill_last_bar, insert_sorted, next_event_number, rest_event};
use super::tidy::tidy;
use super::{EditError, Outcome, apply, time};

/// How many commands undo remembers.
pub const UNDO_LIMIT: usize = 500;

struct Step {
    label: &'static str,
    before: Score,
}

/// A rest stored for the time one key or button runs.
pub(crate) struct HeldRest {
    /// Its id while it is stored.
    pub event: String,
    before: Score,
    held: Score,
    revision: u64,
}

/// A score being edited, with undo and redo.
pub struct Document {
    score: Score,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Bumped on every change, undo and redo, so views know when to re-lay out.
    revision: u64,
    saved_revision: u64,
    /// Lets a section end in a short bar. Off by default: an edit that leaves
    /// a section's last bar short fills the rest of the bar with rests.
    pub short_last_bars: bool,
    /// Force Duration, off by default: a typed note is split and tied the
    /// standard way for the meter. On, it is written exactly as typed, split
    /// only at barlines.
    pub force_duration: bool,
}

impl Document {
    /// Starts editing a score.
    pub fn new(score: Score) -> Self {
        Document {
            score,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            saved_revision: 0,
            short_last_bars: false,
            force_duration: false,
        }
    }

    /// Stores a rest that so far only fills a gap, without an undo step, until
    /// [`Document::release_rest`].
    pub(crate) fn hold_rest(&mut self, section: &str, id: &str) -> Option<HeldRest> {
        let s = self.score.sections.get(section)?;
        let (staff, at, dur) = bars::gap_rest(s, id)?;
        let event = format!("e{}", next_event_number(s));
        let before = self.score.clone();
        let content = self
            .score
            .sections
            .get_mut(section)?
            .staves
            .entry(staff)
            .or_default();
        ensure_voice(content, 0);
        insert_sorted(&mut content.voices[0], rest_event(event.clone(), at, dur));
        Some(HeldRest {
            event,
            before,
            held: self.score.clone(),
            revision: self.revision,
        })
    }

    /// Ends [`Document::hold_rest`]. The rest stays if the score was changed
    /// meanwhile, as part of that change's undo step; otherwise it goes.
    /// Returns whether the score changed.
    pub(crate) fn release_rest(&mut self, rest: HeldRest) -> bool {
        if self.revision == rest.revision {
            self.score = rest.before;
            return false;
        }
        if let Some(i) = self.undo.iter().rposition(|s| s.before == rest.held) {
            if self.undo.len() == i + 1 && self.score == rest.before {
                // Deleting the rest leaves the gap as it was.
                self.undo.pop();
                self.revision = rest.revision;
                return false;
            }
            self.undo[i].before = rest.before;
        }
        true
    }

    /// The current score.
    pub fn score(&self) -> &Score {
        &self.score
    }

    /// Changes on every edit, undo and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// True when there are changes since the last [`Document::mark_saved`].
    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// Records that the score was saved.
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    /// Applies a command. On success it can be undone; a command that changes
    /// nothing is not recorded.
    pub fn apply(&mut self, command: Command) -> Result<Outcome, EditError> {
        let label = command.label();
        let mut next = self.score.clone();
        let outcome = self.run(&mut next, command)?;
        self.finish(&mut next);
        if next != self.score {
            let before = std::mem::replace(&mut self.score, next);
            self.undo.push(Step { label, before });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        Ok(outcome)
    }

    /// Applies several commands as one undo step. If any fails, none apply.
    pub fn apply_all(
        &mut self,
        label: &'static str,
        commands: impl IntoIterator<Item = Command>,
    ) -> Result<Vec<Outcome>, EditError> {
        let mut next = self.score.clone();
        let outcomes = commands
            .into_iter()
            .map(|c| self.run(&mut next, c))
            .collect::<Result<Vec<_>, _>>()?;
        self.finish(&mut next);
        if next != self.score {
            let before = std::mem::replace(&mut self.score, next);
            self.undo.push(Step { label, before });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        Ok(outcomes)
    }

    /// The label of the command Undo would revert.
    pub fn undo_label(&self) -> Option<&'static str> {
        self.undo.last().map(|s| s.label)
    }

    /// The label of the command Redo would apply again.
    pub fn redo_label(&self) -> Option<&'static str> {
        self.redo.last().map(|s| s.label)
    }

    /// Applies a command as part of the last undo step, so one Undo reverts
    /// both (a line growing with each note typed). With no step to join it
    /// is recorded on its own.
    pub fn apply_amend(&mut self, command: Command) -> Result<Outcome, EditError> {
        if self.undo.is_empty() {
            return self.apply(command);
        }
        let mut next = self.score.clone();
        let outcome = self.run(&mut next, command)?;
        self.finish(&mut next);
        if next != self.score {
            self.score = next;
            self.redo.clear();
            self.revision += 1;
        }
        Ok(outcome)
    }

    /// Applies one command, and with Force Duration off writes its notes the
    /// standard way for the meter.
    fn run(&self, next: &mut Score, command: Command) -> Result<Outcome, EditError> {
        use Command::*;
        let section = match &command {
            PlaceEvent { loc, .. } | InsertEvent { loc, .. } | PlaceDrums { loc, .. } => {
                Some(loc.section.clone())
            }
            SetDuration { section, .. } | MoveInTime { section, .. } | Lengthen { section, .. } => {
                Some(section.clone())
            }
            _ => None,
        }
        .filter(|_| !self.force_duration);
        let old = section
            .as_ref()
            .and_then(|id| next.sections.get(id))
            .cloned();
        let outcome = apply(next, command)?;
        if let Some(s) = section.and_then(|id| next.sections.get_mut(&id)) {
            time::split_for_meter(s, old.as_ref());
            tidy(next);
        }
        Ok(outcome)
    }

    /// Fills short last bars in the sections an edit changed, unless
    /// [`Document::short_last_bars`] allows them.
    fn finish(&self, next: &mut Score) {
        if self.short_last_bars {
            return;
        }
        for (id, section) in &mut next.sections {
            if self.score.sections.get(id) != Some(section) {
                fill_last_bar(section);
            }
        }
    }

    /// The labels of every step Undo can revert, newest first.
    pub fn undo_labels(&self) -> Vec<&'static str> {
        self.undo.iter().rev().map(|s| s.label).collect()
    }

    /// The labels of every step Redo can apply again, next first.
    pub fn redo_labels(&self) -> Vec<&'static str> {
        self.redo.iter().rev().map(|s| s.label).collect()
    }

    /// Undoes `count` steps (the undo history list). Returns how many were
    /// undone.
    pub fn undo_many(&mut self, count: usize) -> usize {
        (0..count).take_while(|_| self.undo().is_some()).count()
    }

    /// Redoes `count` steps. Returns how many were redone.
    pub fn redo_many(&mut self, count: usize) -> usize {
        (0..count).take_while(|_| self.redo().is_some()).count()
    }

    /// Reverts the last command. Returns its label.
    pub fn undo(&mut self) -> Option<&'static str> {
        let step = self.undo.pop()?;
        let after = std::mem::replace(&mut self.score, step.before);
        self.redo.push(Step {
            label: step.label,
            before: after,
        });
        self.revision += 1;
        Some(step.label)
    }

    /// Applies the last undone command again. Returns its label.
    pub fn redo(&mut self) -> Option<&'static str> {
        let step = self.redo.pop()?;
        let before = std::mem::replace(&mut self.score, step.before);
        self.undo.push(Step {
            label: step.label,
            before,
        });
        self.revision += 1;
        Some(step.label)
    }
}
