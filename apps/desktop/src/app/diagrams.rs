//! The Chord Diagram dialog.

use iced::Task;
use notare_engine::diagrams::{Shape, built_in, stored};
use notare_engine::edit::{Command, tuning_of};
use notare_engine::input::{KeyUse, Marking};
use notare_model::{Barre, ChordSymbol, Fraction, Instrument, Tuning};

use super::{DiagramMessage, Editor, Message};

/// How many frets the dialog's fretboard shows.
pub const FRETS: u8 = 5;
/// The highest fret it goes to.
const TOP_FRET: u8 = 20;

/// The Chord Diagram dialog: the shape as it will be when it is saved.
#[derive(Debug, Clone)]
pub struct DiagramDraft {
    /// The section and place of the Chord Symbol.
    pub at: (String, Fraction),
    /// The Chord Symbol.
    pub chord: ChordSymbol,
    /// The id of the instrument the shape is for.
    pub instrument: String,
    /// Its capo.
    pub capo: u8,
    /// The shapes to pick from, the one that is shown now first.
    pub shapes: Vec<Shape>,
    /// The shape being made.
    pub shape: Shape,
    /// The first fret of the fretboard.
    pub first: u8,
    /// Whether one finger lies across the strings at the lowest fret.
    pub barre: bool,
    /// Whether it is for every symbol of the chord.
    pub everywhere: bool,
    /// Why it could not be saved.
    pub error: Option<String>,
}

impl DiagramDraft {
    /// Shows a shape on the fretboard.
    fn show(&mut self, shape: Shape) {
        self.first = shape.window().0;
        self.barre = !shape.barres.is_empty();
        self.shape = shape;
        self.error = None;
    }

    /// The barre the shape can have: at its lowest fret, from the first to
    /// the last string pressed there. None when a string between them is
    /// open or not played.
    pub fn possible_barre(&self) -> Option<Barre> {
        let frets = &self.shape.frets;
        let fret = frets.iter().flatten().copied().filter(|f| *f > 0).min()?;
        let from = frets.iter().position(|f| *f == Some(fret))?;
        let to = frets.iter().rposition(|f| *f == Some(fret))?;
        let covered = frets[from..=to].iter().all(|f| f.is_some_and(|f| f > 0));
        (from < to && covered).then(|| Barre {
            fret,
            from: from as u8 + 1,
            to: to as u8 + 1,
            extra: Default::default(),
        })
    }

    /// Sets the fret of a string, from 0 for string 1.
    fn set(&mut self, string: usize, fret: Option<u8>) {
        let Some(now) = self.shape.frets.get_mut(string) else {
            return;
        };
        *now = fret;
        // The finger was for the fret it had.
        if let Some(finger) = self.shape.fingers.get_mut(string) {
            *finger = None;
        }
        if self.shape.fingers.iter().all(Option::is_none) {
            self.shape.fingers.clear();
        }
        self.error = None;
        self.lay_barre();
    }

    fn lay_barre(&mut self) {
        let barre = self.possible_barre().filter(|_| self.barre);
        self.shape.barres = barre.into_iter().collect();
    }
}

impl Editor {
    /// The instruments that show Chord Diagrams, with their tunings.
    pub fn diagram_instruments(&self) -> Vec<(&Instrument, &Tuning)> {
        let score = self.doc.score();
        let shown = score.instruments.iter().filter(|i| i.show_chord_diagrams);
        shown
            .filter_map(|i| Some((i, tuning_of(score, &i.staves.first()?.id)?)))
            .collect()
    }

    /// The Chord Symbol that is selected, or the one at the caret or the
    /// selected note, with its section.
    pub fn current_chord(&self) -> Option<(String, &ChordSymbol)> {
        let score = self.doc.score();
        let (section, at) = match &self.selected_mark {
            Some((section, Marking::Chord(at))) => (section.clone(), *at),
            Some(_) => return None,
            None => {
                let (loc, at) = self.input.position(score)?;
                (loc.section, at)
            }
        };
        let chords = &score.sections.get(&section)?.chord_symbols;
        let chord = chords.iter().find(|c| c.at == at && !c.no_chord)?;
        Some((section, chord))
    }

    /// Handles a message from the Chord Diagram dialog.
    pub(super) fn diagram_message(&mut self, message: DiagramMessage) -> Task<Message> {
        if matches!(message, DiagramMessage::Edit) {
            if !self.blocked(KeyUse::Edits) {
                // The instrument with the caret, when it shows diagrams.
                let staff = self.input.cursor.caret.as_ref().map(|c| &c.loc.staff);
                let has = |i: &Instrument| i.staves.iter().any(|s| Some(&s.id) == staff);
                let all = self.diagram_instruments();
                let found = all.iter().find(|(i, _)| has(i)).or(all.first());
                let id = found.map(|(i, _)| i.id.clone());
                self.shell.diagram = id.and_then(|id| self.diagram_draft(&id));
            }
            return Task::none();
        }
        if let DiagramMessage::Instrument(id) = message {
            let everywhere = self.shell.diagram.as_ref().map(|d| d.everywhere);
            if let Some(mut draft) = self.diagram_draft(&id) {
                draft.everywhere = everywhere.unwrap_or(true);
                self.shell.diagram = Some(draft);
            }
            return Task::none();
        }
        let Some(draft) = &mut self.shell.diagram else {
            return Task::none();
        };
        match message {
            DiagramMessage::Pick(i) => {
                if let Some(shape) = draft.shapes.get(i).cloned() {
                    draft.show(shape);
                }
            }
            DiagramMessage::Fret(string, fret) => {
                let now = draft.shape.frets.get(string).copied().flatten();
                // A second click takes the finger off.
                draft.set(string, Some(if now == Some(fret) { 0 } else { fret }));
            }
            DiagramMessage::Nut(string) => {
                let now = draft.shape.frets.get(string).copied().flatten();
                draft.set(string, (now != Some(0)).then_some(0));
            }
            DiagramMessage::Neck(by) => {
                let first = draft.first.saturating_add_signed(by);
                draft.first = first.clamp(1, TOP_FRET - FRETS + 1);
            }
            DiagramMessage::Barre(on) => {
                draft.barre = on;
                draft.lay_barre();
            }
            DiagramMessage::Everywhere(on) => draft.everywhere = on,
            DiagramMessage::Save => self.save_diagram(),
            DiagramMessage::Cancel => self.shell.diagram = None,
            DiagramMessage::Edit | DiagramMessage::Instrument(_) => {}
        }
        Task::none()
    }

    fn diagram_draft(&self, instrument: &str) -> Option<DiagramDraft> {
        let score = self.doc.score();
        // The dialog keeps its chord when the instrument changes.
        let (section, chord) = match &self.shell.diagram {
            Some(draft) => (draft.at.0.clone(), draft.chord.clone()),
            None => {
                let (section, chord) = self.current_chord()?;
                (section, chord.clone())
            }
        };
        let all = self.diagram_instruments();
        let (_, tuning) = all.into_iter().find(|(i, _)| i.id == instrument)?;
        let mut shapes: Vec<Shape> = Vec::new();
        let own = stored(score, &chord, tuning).map(Shape::of);
        for shape in own.chain(built_in(&chord, tuning)) {
            if !shapes.contains(&shape) {
                shapes.push(shape);
            }
        }
        let mut draft = DiagramDraft {
            at: (section, chord.at),
            instrument: instrument.to_owned(),
            capo: tuning.capo,
            shape: Shape::default(),
            first: 1,
            barre: false,
            everywhere: chord.diagram.is_none(),
            error: None,
            chord,
            shapes,
        };
        let open = || Shape {
            frets: vec![Some(0); tuning.strings.len()],
            ..Default::default()
        };
        draft.show(draft.shapes.first().cloned().unwrap_or_else(open));
        Some(draft)
    }

    /// Saves the dialog's shape. It stays open when something is wrong.
    fn save_diagram(&mut self) {
        let Some(draft) = self.shell.diagram.clone() else {
            return;
        };
        let (section, at) = draft.at;
        let done = self.doc.apply(Command::SetChordDiagram {
            section,
            at,
            instrument: draft.instrument,
            shape: Some(draft.shape),
            everywhere: draft.everywhere,
        });
        match done {
            Ok(_) => {
                self.shell.diagram = None;
                self.status.clear();
                self.refresh_board();
            }
            Err(e) => {
                if let Some(draft) = &mut self.shell.diagram {
                    draft.error = Some(e.to_string());
                }
            }
        }
    }
}
