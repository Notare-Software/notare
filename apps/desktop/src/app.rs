//! The editor: state, messages and update. The window's widgets are in
//! [`crate::ui`].

mod access;
mod camera;
mod cues;
mod diagrams;
mod drums;
mod file;
mod find;
mod keys;
mod marks;
mod message;
mod mouse;
mod overlay;
mod popover;
mod preview;
mod score;
mod sections;
mod selection;
mod window;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::{Point, Size, Task, Vector};
use notare_engine::edit::{Command, Document, Outcome};
use notare_engine::input::{Marking, NoteInput, Profile};
use notare_model::Score;
use notare_vello::backend::Decision;

use crate::board::{Block, Board, BoardOptions};
use crate::painter::Camera;
use crate::popovers::TextEntry;
use crate::prefs::Preferences;
use crate::shell::Shell;

pub use cues::{CueDraft, CueDrag};
pub use diagrams::{DiagramDraft, FRETS};
pub use drums::DrumMapDraft;
pub use message::{
    CueMessage, DiagramMessage, DragTarget, DrumMessage, EntryAction, FileMessage, InputMessage,
    Message, OverlayMessage, PopoverMessage, PreviewMessage, ScoreMessage, SectionMessage,
    WindowMessage, ZoomMessage,
};
pub use preview::PreviewState;

/// Editing the board or previewing what the viewer draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The section canvas.
    Edit,
    /// The viewer's layout in a device frame.
    Preview,
}

/// The left panel's tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// The arrangement list.
    Arrangement,
    /// Named views.
    Views,
    /// Score info and instruments.
    Score,
}

/// Text fields in the side panels, kept until submitted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Forms {
    /// Section name.
    pub name: String,
    /// Tempo in beats per minute.
    pub bpm: String,
    /// Tempo text.
    pub tempo_text: String,
    /// New section name.
    pub new_section: String,
    /// New view name.
    pub new_view: String,
    /// The strings being typed for an instrument, by its id.
    pub tuning: Option<(String, String)>,
}

/// The editor.
pub struct Editor {
    /// The score being edited.
    pub doc: Document,
    /// Music copied with Copy or Cut.
    pub clipboard: Option<notare_engine::input::Clip>,
    /// The file, if saved.
    pub path: Option<PathBuf>,
    /// The file is newer than this build.
    pub read_only: bool,
    /// Note input state.
    pub input: NoteInput,
    /// The canvas model.
    pub board: Arc<Board>,
    board_options: BoardOptions,
    board_revision: u64,
    /// Pan and zoom.
    pub camera: Camera,
    /// The canvas size, logical pixels.
    pub size: Size,
    /// Physical pixels per logical pixel.
    pub scale: f32,
    hover: Option<Point>,
    drag: Option<(Point, Vector)>,
    /// The end of a cue that the pointer holds.
    pub cue_drag: Option<CueDrag>,
    /// The selected arrangement entry or shelf block.
    pub selected_block: Option<usize>,
    /// Edit or Preview.
    pub mode: Mode,
    /// The left panel's tab.
    pub panel: Panel,
    /// Preview settings.
    pub preview: PreviewState,
    preview_cache: Option<(u64, PreviewState, Arc<notare_layout::DisplayList>, f32)>,
    /// The open popover.
    pub text_entry: Option<TextEntry>,
    /// A selected marking (text, line, clef or signature), and its section.
    pub selected_mark: Option<(String, Marking)>,
    /// The modifier keys held.
    pub modifiers: iced::keyboard::Modifiers,
    /// The last click, to tell a double-click.
    last_click: Option<(Instant, Point)>,
    /// The status bar.
    pub status: String,
    /// The renderer in use.
    pub renderer: Decision,
    /// Preferences.
    pub prefs: Preferences,
    /// Side panel fields.
    pub forms: Forms,
    /// Showing About.
    pub about: bool,
    /// The window's chrome: ribbon, panels, Keypad, palette, toasts.
    pub shell: Shell,
}

impl Editor {
    /// A new editor for a score.
    pub fn new(
        score: Score,
        path: Option<PathBuf>,
        renderer: Decision,
        prefs: Preferences,
    ) -> Self {
        let profile = Profile::from_id(&prefs.keyboard).unwrap_or_default();
        let mut editor = Editor {
            clipboard: None,
            doc: {
                let mut doc = Document::new(score);
                doc.short_last_bars = prefs.short_last_bars;
                doc.force_duration = prefs.force_duration;
                doc
            },
            path,
            read_only: false,
            input: {
                let mut input = NoteInput::default();
                input.prefs.profile = profile;
                input.prefs.laptop = prefs.laptop_keys;
                input.prefs.duration_commits = prefs.duration_commits;
                input
            },
            board: Arc::new(Board::default()),
            board_options: BoardOptions {
                instrument_pitch: true,
                ..Default::default()
            },
            board_revision: u64::MAX,
            camera: Camera::default(),
            size: Size::new(800.0, 600.0),
            scale: 1.0,
            hover: None,
            drag: None,
            cue_drag: None,
            selected_block: None,
            mode: Mode::Edit,
            panel: Panel::Arrangement,
            preview: PreviewState {
                target: None,
                transpose: 0,
                device: 0,
                landscape: false,
                multi_bar_rests: true,
                scroll: Vector::ZERO,
            },
            preview_cache: None,
            text_entry: None,
            selected_mark: None,
            modifiers: iced::keyboard::Modifiers::empty(),
            last_click: None,
            status: String::new(),
            renderer,
            prefs,
            forms: Forms::default(),
            about: false,
            shell: Shell::default(),
        };
        editor.refresh_board();
        editor.select_block(Some(0));
        editor
    }

    /// The window title.
    pub fn title(&self) -> String {
        let name = self
            .doc
            .score()
            .info
            .title
            .clone()
            .unwrap_or_else(|| "Untitled".into());
        let dirty = if self.doc.is_dirty() { "• " } else { "" };
        format!("{dirty}{name} - Notare")
    }

    /// A revision that changes with the board.
    pub fn revision(&self) -> u64 {
        self.board_revision
    }

    pub(crate) fn refresh_board(&mut self) {
        let rev = self.doc.revision().wrapping_mul(31)
            ^ u64::from(self.board_options.instrument_pitch)
            ^ (self.board_options.expanded.len() as u64) << 40
            ^ (self.board_options.collapsed.len() as u64) << 48;
        let rev = rev ^ hash_sets(&self.board_options);
        if rev == self.board_revision {
            return;
        }
        self.board = Arc::new(Board::new(self.doc.score(), &self.board_options));
        self.board_revision = rev;
        if let Some(b) = self.selected_block
            && b >= self.board.blocks.len()
        {
            self.selected_block = None;
        }
        self.clamp_camera();
    }

    /// The selected section's id, from the selected block.
    pub fn selected_section(&self) -> Option<&str> {
        self.selected_block
            .and_then(|b| self.board.blocks.get(b))
            .map(|b| b.section.as_str())
    }

    /// The selected block.
    pub fn block(&self) -> Option<&Block> {
        self.selected_block.and_then(|b| self.board.blocks.get(b))
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        // Its key, the ribbon and the palette all change it in the score.
        if self.doc.force_duration != self.prefs.force_duration {
            self.prefs.force_duration = self.doc.force_duration;
            self.save_prefs();
        }
        self.refresh_board();
        self.refresh_preview();
        task
    }

    pub(crate) fn apply(&mut self, command: Command) -> Option<Outcome> {
        if self.refuses_edits() {
            return None;
        }
        match self.doc.apply(command) {
            Ok(out) => {
                self.status.clear();
                Some(out)
            }
            Err(e) => {
                self.status = e.to_string();
                self.toast(e.to_string(), true, false);
                None
            }
        }
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(event) => return self.surface(event),
            Message::Key(key) => return self.key(key),
            Message::Mode(m) => {
                self.mode = m;
                self.input.stop();
            }
            Message::Smoke(shot) => return crate::smoke::finish(&shot, &self.renderer),
            Message::Run(cmd) => return self.run(cmd),
            Message::File(message) => return self.file_message(message),
            Message::Input(message) => return self.input_message(message),
            Message::Section(message) => return self.section_message(message),
            Message::Score(message) => return self.score_message(message),
            Message::Diagram(message) => return self.diagram_message(message),
            Message::Drums(message) => return self.drum_message(message),
            Message::Cues(message) => return self.cue_message(message),
            Message::Preview(message) => return self.preview_message(message),
            Message::Popover(message) => return self.popover_message(message),
            Message::Overlay(message) => return self.overlay_message(message),
            Message::Zoom(message) => return self.zoom_message(message),
            Message::Window(message) => return self.window_message(message),
        }
        Task::none()
    }

    pub(crate) fn save_prefs(&mut self) {
        if let Err(e) = self.prefs.save() {
            self.status = format!("Could not save preferences: {e}");
        }
    }
}

fn hash_sets(options: &BoardOptions) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut c: Vec<_> = options.collapsed.iter().collect();
    c.sort();
    c.hash(&mut h);
    let mut e: Vec<_> = options.expanded.iter().collect();
    e.sort();
    e.hash(&mut h);
    h.finish()
}
