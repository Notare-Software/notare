//! Score info, instruments and views.

use iced::Task;
use notare_engine::edit::{Command, tuning_of};
use notare_engine::{templates, tunings};
use notare_model::Tuning;

use super::{Editor, Message, ScoreMessage};

impl Editor {
    /// An instrument's tuning.
    fn tuning(&self, instrument: &str) -> Option<&Tuning> {
        let score = self.doc.score();
        let i = score.instruments.iter().find(|i| i.id == instrument)?;
        tuning_of(score, &i.staves.first()?.id)
    }

    /// Handles a message about score info, instruments or views.
    pub(super) fn score_message(&mut self, message: ScoreMessage) -> Task<Message> {
        match message {
            ScoreMessage::Info(field, value) => {
                self.apply(Command::SetInfo {
                    field,
                    value: Some(value),
                });
            }
            ScoreMessage::AddInstrument(name) => {
                if let Some(instrument) = templates::instrument(&name) {
                    self.apply(Command::AddInstrument { instrument });
                }
            }
            ScoreMessage::RemoveInstrument(id) => {
                self.apply(Command::RemoveInstrument { id });
                self.input.cursor.caret = None;
                self.input.cursor.selected = None;
                self.input.stop();
            }
            ScoreMessage::Staves(instrument, view) => {
                self.apply(Command::SetTabView { instrument, view });
            }
            ScoreMessage::Diagrams(instrument, on) => {
                self.apply(Command::SetChordDiagrams { instrument, on });
            }
            ScoreMessage::TuningText(id, text) => self.forms.tuning = Some((id, text)),
            ScoreMessage::Tuning(id, text) => match tunings::parse(&text) {
                Some(tuning) => {
                    let capo = self.tuning(&id).map_or(0, |t| t.capo);
                    let tuning = Tuning { capo, ..tuning };
                    let command = Command::SetTuning {
                        instrument: id,
                        tuning,
                    };
                    if self.apply(command).is_some() {
                        self.forms.tuning = None;
                    }
                }
                None => {
                    self.status =
                        "Type each string as a note with its octave: E2 A2 D3 G3 B3 E4".into();
                }
            },
            ScoreMessage::Capo(id, capo) => {
                if let Some(tuning) = self.tuning(&id).cloned() {
                    self.apply(Command::SetTuning {
                        instrument: id,
                        tuning: Tuning { capo, ..tuning },
                    });
                }
            }
            ScoreMessage::NewViewName(s) => self.forms.new_view = s,
            ScoreMessage::AddView => {
                let name = if self.forms.new_view.trim().is_empty() {
                    format!("View {}", self.doc.score().views.len() + 1)
                } else {
                    self.forms.new_view.trim().to_owned()
                };
                let instruments = self
                    .doc
                    .score()
                    .instruments
                    .iter()
                    .map(|i| i.id.clone())
                    .collect();
                if self.apply(Command::AddView { name, instruments }).is_some() {
                    self.forms.new_view.clear();
                }
            }
            ScoreMessage::RenameView(id, name) => {
                self.apply(Command::RenameView { id, name });
            }
            ScoreMessage::ToggleViewInstrument(id, inst) => {
                if let Some(view) = self.doc.score().views.iter().find(|v| v.id == id) {
                    let mut instruments = view.instruments.clone();
                    if let Some(i) = instruments.iter().position(|x| *x == inst) {
                        instruments.remove(i);
                    } else {
                        instruments.push(inst);
                    }
                    self.apply(Command::SetViewInstruments { id, instruments });
                }
            }
            ScoreMessage::RemoveView(id) => {
                if self.preview.target.as_deref() == Some(&id) {
                    self.preview.target = None;
                }
                self.apply(Command::RemoveView { id });
            }
        }
        Task::none()
    }
}
