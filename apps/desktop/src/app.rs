//! The editor: state, messages and update. The window's widgets are in
//! [`crate::ui`].

use std::path::PathBuf;
use std::sync::Arc;

use std::time::Instant;

use iced::{Point, Size, Task, Vector};
use notare_engine::edit::{Command, Document, EntryMode, InfoField, Loc, LyricTarget, Outcome};
use notare_engine::input::{
    Caret, Effect, KeyCode, KeyPress, NoteInput, PadKey, Profile, TextRequest,
};
use notare_engine::templates::{self, Template};
use notare_model::{Fraction, Score, Syllabic, Tempo, TextType, TimeSignature};
use notare_vello::backend::Decision;

use crate::board::{self, Block, BlockKind, Board, BoardOptions};
use crate::commands::Cmd;
use crate::files;
use crate::painter::{Camera, Marks, PreviewPainter};
use crate::prefs::Preferences;
use crate::shell::{Drag, FindBar, ListKind, ListOverlay, PANEL_MAX, PANEL_MIN, Shell, Tab};
use crate::surface::SurfaceEvent;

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

/// Actions on the selected arrangement entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryAction {
    /// Add a linked repeat after it.
    LinkedRepeat,
    /// Copy it into a new section.
    Duplicate,
    /// Turn a linked repeat into its own section.
    MakeIndependent,
    /// Add the next alternate ending of its section.
    AddEnding,
    /// Remove it from the arrangement.
    Delete,
    /// Move it up.
    Up,
    /// Move it down.
    Down,
}

/// Text being typed into the score: lyrics, Chord Symbols and so on.
#[derive(Debug, Clone, PartialEq)]
pub struct TextEntry {
    /// What is being typed.
    pub kind: TextRequest,
    /// The text box's contents.
    pub value: String,
    /// Section id.
    pub section: String,
    /// The event the text goes on.
    pub event: String,
    /// For lyrics: the section's own line or a linked repeat's.
    pub target: LyricTarget,
    /// For lyrics: the last syllable ended with a hyphen.
    pub in_word: bool,
    /// What the box held when it last moved on. Keys typed before the box
    /// is drawn again arrive on top of it, and it is taken off.
    pub committed: String,
}

/// Preview settings.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewState {
    /// `None` for the full score, or a view or instrument id.
    pub target: Option<String>,
    /// Half steps.
    pub transpose: i32,
    /// Index into [`crate::painter::DEVICES`].
    pub device: usize,
    /// Landscape (Panorama) rather than portrait (Wrapped).
    pub landscape: bool,
    /// Scroll inside the device.
    pub scroll: Vector,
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
}

/// Every message the editor handles.
#[derive(Debug, Clone)]
pub enum Message {
    /// Mouse input on the canvas.
    Surface(SurfaceEvent),
    /// The window's scale factor.
    ScaleFactor(f32),
    /// A key the canvas did not take.
    Key(KeyPress),
    /// A Keypad button in the toolbar, as if its key were pressed.
    Keypad(KeyPress),
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Start or stop note input.
    ToggleInput,
    /// Voice 1 to 4.
    Voice(usize),
    /// Insert (true) or Overwrite.
    InsertMode(bool),
    /// Instrument pitch (true) or Concert Pitch.
    InstrumentPitch(bool),
    /// The key map.
    Profile(Profile),
    /// Edit or Preview.
    Mode(Mode),
    /// The left panel's tab.
    Panel(Panel),
    /// Preview target.
    PreviewTarget(Option<String>),
    /// Preview transpose by a half step.
    PreviewTranspose(i32),
    /// Preview device.
    PreviewDevice(usize),
    /// Preview orientation.
    PreviewLandscape(bool),
    /// Select an arrangement entry (and scroll to it).
    SelectEntry(usize),
    /// Act on the selected entry.
    Entry(EntryAction),
    /// The new section name field.
    NewSectionName(String),
    /// Add a section after the selected entry.
    AddSection,
    /// The section name field.
    SectionName(String),
    /// Apply the section name field.
    SubmitSectionName,
    /// Section key, in fifths.
    SectionKey(i8),
    /// Section time signature.
    SectionTime(u32, u32),
    /// The tempo fields.
    TempoBpm(String),
    /// The tempo text field.
    TempoText(String),
    /// Apply the tempo fields.
    SubmitTempo,
    /// Section pick-up as a fraction of a whole note (0 for none).
    SectionPickup(i64, i64),
    /// Transpose the selected section.
    TransposeSection(i32),
    /// Show or hide an instrument in the selected section.
    ToggleHidden(String),
    /// Collapse or expand the selected section.
    ToggleCollapsed,
    /// Score info.
    Info(InfoField, String),
    /// Add an instrument by name.
    AddInstrument(String),
    /// Remove an instrument.
    RemoveInstrument(String),
    /// The new view name field.
    NewViewName(String),
    /// Add a view with every instrument.
    AddView,
    /// Rename a view.
    RenameView(String, String),
    /// Add or remove an instrument from a view.
    ToggleViewInstrument(String, String),
    /// Delete a view.
    RemoveView(String),
    /// The text entry box changed.
    TextInput(String),
    /// Enter in the text entry box.
    TextSubmit,
    /// Close the text entry box.
    TextCancel,
    /// New score.
    New(Template),
    /// Open a file.
    Open,
    /// Save.
    Save,
    /// Save under a new name.
    SaveAs,
    /// Zoom by a factor.
    Zoom(f32),
    /// Fit the board's width.
    FitWidth,
    /// Force CPU rendering, next start.
    ForceCpu(bool),
    /// Show or hide About.
    About(bool),
    /// The smoke test's screenshot.
    Smoke(iced::window::Screenshot),
    /// A command from the ribbon, a menu, the Keypad or the palette.
    Run(Cmd),
    /// The ribbon's tab.
    RibbonTab(Tab),
    /// Select a block on the board (a section header).
    SelectBlock(usize),
    /// The Command palette's search field.
    PaletteQuery(String),
    /// Move the palette's highlight.
    PaletteMove(i32),
    /// Run the highlighted palette command.
    PaletteSubmit,
    /// Run a palette row.
    PalettePick(Cmd),
    /// Close the palette, a dialog, the Start page or a context menu.
    Dismiss,
    /// The Keypad's layout.
    KeypadLayout(notare_engine::input::PadLayout),
    /// Move the list overlay's highlight.
    ListMove(i32),
    /// Pick a row of the list overlay.
    ListPick(usize),
    /// Pick the highlighted row.
    ListSubmit,
    /// The Find bar's field.
    FindQuery(String),
    /// Enter in the Find bar.
    FindSubmit,
    /// Fit the selected section.
    FitSection,
    /// Start dragging the Keypad or a panel edge.
    DragStart(DragTarget),
    /// The pointer moved, window coordinates.
    Pointer(Point),
    /// The mouse button went up.
    DragEnd,
    /// Time passes (toasts expire).
    Tick(Instant),
    /// Close a toast.
    CloseToast(u64),
    /// Undo from a toast.
    ToastUndo(u64),
    /// The system's light or dark setting.
    SystemDark(bool),
    /// Open a recent file.
    OpenRecent(PathBuf),
}

/// What [`Message::DragStart`] picks up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragTarget {
    /// The Keypad's title bar.
    Keypad,
    /// The Arrangement panel's edge.
    LeftPanel,
    /// The Inspector's edge.
    RightPanel,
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
    /// The selected arrangement entry or shelf block.
    pub selected_block: Option<usize>,
    /// Edit or Preview.
    pub mode: Mode,
    /// The left panel's tab.
    pub panel: Panel,
    /// Preview settings.
    pub preview: PreviewState,
    preview_cache: Option<(u64, PreviewState, Arc<notare_layout::DisplayList>, f32)>,
    /// Typing into the score.
    pub text_entry: Option<TextEntry>,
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
        let profile = match prefs.keyboard.as_str() {
            "finale" => Profile::FinaleSimple,
            "finale-laptop" => Profile::FinaleLaptop,
            _ => Profile::Sibelius,
        };
        let mut editor = Editor {
            clipboard: None,
            doc: {
                let mut doc = Document::new(score);
                doc.short_last_bars = prefs.short_last_bars;
                doc
            },
            path,
            read_only: false,
            input: {
                let mut input = NoteInput::default();
                input.profile = profile;
                input.laptop = prefs.laptop_keys;
                input.duration_commits = prefs.duration_commits;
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
            selected_block: None,
            mode: Mode::Edit,
            panel: Panel::Arrangement,
            preview: PreviewState {
                target: None,
                transpose: 0,
                device: 0,
                landscape: false,
                scroll: Vector::ZERO,
            },
            preview_cache: None,
            text_entry: None,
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

    fn clamp_camera(&mut self) {
        let s = self.camera.staff_space();
        let max_x = (self.board.width * s - self.size.width * 0.5).max(0.0);
        let max_y = (self.board.height * s - self.size.height * 0.5).max(0.0);
        self.camera.offset.x = self.camera.offset.x.clamp(0.0, max_x);
        self.camera.offset.y = self.camera.offset.y.clamp(0.0, max_y);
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

    fn select_block(&mut self, block: Option<usize>) {
        let before = self.selected_section().map(str::to_owned);
        self.selected_block = block.filter(|b| *b < self.board.blocks.len());
        // Selecting another section takes the caret (and note input) to its
        // start, so N and typing go where you are looking.
        let now = self.selected_section().map(str::to_owned);
        if now.is_some() && now != before {
            self.caret_to_section_start();
        }
        if let Some(section) = self
            .selected_section()
            .and_then(|id| self.doc.score().sections.get(id))
        {
            self.forms.name = section.name.clone();
            self.forms.bpm = section
                .tempo
                .as_ref()
                .map(|t| t.bpm.to_string())
                .unwrap_or_default();
            self.forms.tempo_text = section
                .tempo
                .as_ref()
                .and_then(|t| t.text.clone())
                .unwrap_or_default();
        }
    }

    /// The marks to draw: selection, caret, shadow note.
    pub fn marks(&self) -> Marks {
        let mut marks = Marks {
            block: self.selected_block,
            ..Default::default()
        };
        // The selected event, on the selected block when it shows that
        // section (a linked repeat), otherwise on the section's own block.
        if let Some((section, event)) = &self.input.selected {
            let block = self
                .selected_block
                .filter(|b| {
                    self.board.blocks[*b].section == *section
                        && self.board.blocks[*b].strip.is_some()
                })
                .or_else(|| self.board.block_of_section(section));
            if let Some(bi) = block
                && let Some(strip) = &self.board.blocks[bi].strip
                && let Some(ev) = strip.map.events.iter().find(|e| e.id == *event)
            {
                let voice = self
                    .doc
                    .score()
                    .sections
                    .get(section)
                    .and_then(|s| notare_engine::edit::find_event(s, event))
                    .map_or(0, |(_, v, _)| v);
                marks.events.push((bi, ev.clone(), voice));
            }
        }
        if let Some(r) = &self.input.range
            && let Some(bi) = self
                .selected_block
                .filter(|b| self.board.blocks[*b].section == r.section)
                .or_else(|| self.board.block_of_section(&r.section))
            && let Some(strip) = &self.board.blocks[bi].strip
        {
            let tops: Vec<f32> = strip
                .map
                .staves
                .iter()
                .filter(|s| r.staves.contains(&s.staff))
                .map(|s| s.top)
                .collect();
            if let (Some(top), Some(bottom), Some(left), Some(right)) = (
                tops.iter().copied().reduce(f32::min),
                tops.iter().copied().reduce(f32::max),
                board::x_of(&strip.map, r.from),
                board::x_of(&strip.map, r.to),
            ) {
                marks.ranges.push((
                    bi,
                    left - 0.5,
                    top - 1.0,
                    right.max(left + 1.0) - 0.3,
                    bottom + 5.0,
                ));
            }
        }
        if let Some(p) = self.hover {
            let (bx, by) = self.camera.to_board(p.x, p.y);
            marks.hover = self.board.hit(bx, by).map(|h| h.block);
        }
        marks.caret_dotted = self.input.reinput;
        if self.input.active {
            marks.input_block = self
                .input
                .caret
                .as_ref()
                .and_then(|c| self.board.block_of_section(&c.loc.section));
            if let Some(caret) = &self.input.caret
                && let Some(bi) = self.board.block_of_section(&caret.loc.section)
                && let Some(strip) = &self.board.blocks[bi].strip
            {
                let top = strip
                    .map
                    .staves
                    .iter()
                    .find(|s| s.staff == caret.loc.staff)
                    .map(|s| s.top);
                if let (Some(x), Some(top)) = (board::x_of(&strip.map, caret.at), top) {
                    marks.caret = Some((bi, x, top));
                }
            }
            if let Some(p) = self.hover
                && let Some((bi, x, y, _, _, _)) = self.mouse_target(p)
            {
                marks.shadow = Some((bi, x, y));
            }
        }
        marks
    }

    /// Where a mouse click in note input would put a note: (block, x, y of
    /// the notehead in the strip, caret, written pitch, staff clef).
    #[allow(clippy::type_complexity)]
    fn mouse_target(
        &self,
        p: Point,
    ) -> Option<(
        usize,
        f32,
        f32,
        Caret,
        notare_model::Pitch,
        notare_model::Clef,
    )> {
        let (bx, by) = self.camera.to_board(p.x, p.y);
        let hit = self.board.hit(bx, by)?;
        let block = &self.board.blocks[hit.block];
        if hit.header || !block.editable() {
            return None;
        }
        let strip = block.strip.as_ref()?;
        let staff = &strip.map.staves[hit.staff?];
        let bar = &strip.map.bars[hit.bar?];
        let step = self.input.value().min(bar.end - bar.start);
        // Past the end of the section's last bar: the note goes after it.
        let voice = self.input.caret.as_ref().map_or(0, |c| c.loc.voice);
        let mut at = if hit.local.0 >= bar.right && hit.bar? + 1 == strip.map.bars.len() {
            bar.end
        } else {
            board::snap(bar, hit.local.0, step)
        };
        // Over a tuplet, notes go on its members' places (a triplet's thirds
        // are not on the plain grid).
        if let Some(member) =
            self.tuplet_place(&block.section, &staff.staff, voice, bar, hit.local.0)
        {
            at = member;
        }
        let x = board::x_of(&strip.map, at)?;
        let pitch = board::pitch_at(staff.clef, hit.local.1 - staff.top);
        let y = staff.top + board::y_of(staff.clef, pitch);
        let caret = Caret {
            loc: Loc {
                section: block.section.clone(),
                staff: staff.staff.clone(),
                voice,
            },
            at,
            pitch: Some(pitch),
        };
        Some((hit.block, x, y, caret, pitch, staff.clef))
    }

    /// Moves the caret with an undo or redo on its staff and voice: after
    /// an undo, to where the undone music started (so a note typed next
    /// replaces it); after a redo, to where the redone music ends.
    fn follow_edit(&mut self, before: &notare_model::Score, redo: bool) {
        let Some(caret) = &self.input.caret else {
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
        if let Some(c) = &mut self.input.caret {
            c.at = at;
        }
    }

    /// The tuplet member place nearest `x`, when `x` is over a tuplet in
    /// this bar on the staff and voice.
    fn tuplet_place(
        &self,
        section: &str,
        staff: &str,
        voice: usize,
        bar: &notare_layout::BarBox,
        x: f32,
    ) -> Option<Fraction> {
        let content = self.doc.score().sections.get(section)?.staves.get(staff)?;
        let events = content.voices.get(voice)?;
        content.tuplets.iter().find_map(|t| {
            let a = events.iter().position(|e| e.id == t.from)?;
            let b = events.iter().position(|e| e.id == t.to)?;
            let members: Vec<Fraction> = events[a..=b]
                .iter()
                .filter(|e| e.grace.is_none())
                .map(|e| e.at)
                .collect();
            let (start, end) = (events[a].at, events[b].at + events[b].dur);
            if start < bar.start || end > bar.end || x < bar.x(start) || x >= bar.x(end) {
                return None;
            }
            members
                .into_iter()
                .min_by(|p, q| (bar.x(*p) - x).abs().total_cmp(&(bar.x(*q) - x).abs()))
        })
    }

    /// Handles a message.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        self.refresh_board();
        self.refresh_preview();
        task
    }

    pub(crate) fn apply(&mut self, command: Command) -> Option<Outcome> {
        if self.read_only {
            self.status = "This file is from a newer Notare and opens read-only".into();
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
            Message::ScaleFactor(s) => self.scale = s,
            Message::Key(key) | Message::Keypad(key) => return self.key(key),
            Message::Undo => {
                let before = self.doc.score().clone();
                if let Some(label) = self.doc.undo() {
                    self.input.forget_graces();
                    self.status = format!("Undid {label}");
                    self.follow_edit(&before, false);
                    self.fix_selection();
                }
            }
            Message::Redo => {
                let before = self.doc.score().clone();
                if let Some(label) = self.doc.redo() {
                    self.status = format!("Redid {label}");
                    self.follow_edit(&before, true);
                    self.fix_selection();
                }
            }
            Message::ToggleInput => {
                if self.input.profile == Profile::Sibelius {
                    return self.key(KeyPress::plain(KeyCode::Letter('n')));
                }
                // Finale Simple has no key for it (N is the natural sign):
                // start at the caret, or the selected section's start.
                if self.input.active {
                    self.input.stop();
                } else if let Some(caret) =
                    self.input.caret.clone().or_else(|| self.default_caret())
                {
                    self.input.start(caret);
                }
            }
            Message::Voice(v) => {
                if let Some(c) = &mut self.input.caret {
                    c.loc.voice = v;
                }
            }
            Message::InsertMode(on) => {
                self.input.mode = if on {
                    EntryMode::Insert
                } else {
                    EntryMode::Overwrite
                };
            }
            Message::InstrumentPitch(on) => {
                self.input.instrument_pitch = on;
                self.board_options.instrument_pitch = on;
                self.preview_cache = None;
            }
            Message::Profile(p) => {
                self.input.profile = p;
                self.prefs.keyboard = match p {
                    Profile::Sibelius => "sibelius".into(),
                    Profile::FinaleSimple => "finale".into(),
                    Profile::FinaleLaptop => "finale-laptop".into(),
                };
                self.status = match p {
                    Profile::Sibelius => String::new(),
                    Profile::FinaleSimple => "Finale keys, Full keyboard: durations are on the \
                         numeric keypad. Without one, choose Finale Laptop"
                        .into(),
                    Profile::FinaleLaptop => {
                        "Finale keys, Laptop Set: 0 to 8 choose durations, F2 to F8 add intervals"
                            .into()
                    }
                };
                self.save_prefs();
            }
            Message::Mode(m) => {
                self.mode = m;
                self.input.stop();
            }
            Message::Panel(p) => self.panel = p,
            Message::PreviewTarget(t) => self.preview.target = t,
            Message::PreviewTranspose(d) => {
                self.preview.transpose = (self.preview.transpose + d).clamp(-11, 11)
            }
            Message::PreviewDevice(d) => {
                self.preview.device = d;
                self.preview.scroll = Vector::ZERO;
            }
            Message::PreviewLandscape(l) => {
                self.preview.landscape = l;
                self.preview.scroll = Vector::ZERO;
            }
            Message::SelectEntry(i) => {
                if let Some(b) = self.board.block_of_entry(i) {
                    self.select_block(Some(b));
                    self.scroll_to_block(b);
                }
            }
            Message::Entry(action) => self.entry_action(action),
            Message::NewSectionName(s) => self.forms.new_section = s,
            Message::AddSection => {
                let name = if self.forms.new_section.trim().is_empty() {
                    format!("Section {}", self.doc.score().sections.len() + 1)
                } else {
                    self.forms.new_section.trim().to_owned()
                };
                let after = self.block().and_then(|b| b.entry);
                let after = after.or_else(|| self.doc.score().arrangement.len().checked_sub(1));
                if let Some(out) = self.apply(Command::AddSection { name, after }) {
                    self.forms.new_section.clear();
                    self.refresh_board();
                    if let Some(b) = out.entry.and_then(|e| self.board.block_of_entry(e)) {
                        self.select_block(Some(b));
                        self.scroll_to_block(b);
                        self.caret_to_section_start();
                    }
                }
            }
            Message::SectionName(s) => self.forms.name = s,
            Message::SubmitSectionName => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let name = self.forms.name.clone();
                    self.apply(Command::RenameSection { section, name });
                }
            }
            Message::SectionKey(fifths) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    self.apply(Command::SetKey { section, fifths });
                }
            }
            Message::SectionTime(beats, beat_type) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    self.apply(Command::SetTime {
                        section,
                        time: TimeSignature { beats, beat_type },
                    });
                }
            }
            Message::TempoBpm(s) => self.forms.bpm = s,
            Message::TempoText(s) => self.forms.tempo_text = s,
            Message::SubmitTempo => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let text =
                        Some(self.forms.tempo_text.trim().to_owned()).filter(|t| !t.is_empty());
                    let bpm: Option<f64> = self.forms.bpm.trim().parse().ok();
                    let tempo = match (bpm, &text) {
                        (None, None) => None,
                        _ => Some(Tempo {
                            text,
                            beat_unit: Fraction::new(1, 4),
                            bpm: bpm.unwrap_or(100.0),
                            metronome: Some(bpm.is_some()),
                            feel: None,
                            offset: None,
                            extra: Default::default(),
                        }),
                    };
                    self.apply(Command::SetTempo { section, tempo });
                }
            }
            Message::SectionPickup(num, den) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let pickup = (num > 0).then(|| Fraction::new(num, den));
                    if self.apply(Command::SetPickup { section, pickup }).is_some() {
                        self.refresh_board();
                        self.caret_to_section_start();
                    }
                }
            }
            Message::TransposeSection(semitones) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    self.apply(Command::TransposeSection {
                        section,
                        semitones,
                        flip: false,
                    });
                }
            }
            Message::ToggleHidden(inst) => {
                if let Some(section) = self.selected_section().map(str::to_owned) {
                    let mut hidden = self.doc.score().sections[&section]
                        .hidden_instruments
                        .clone();
                    if let Some(i) = hidden.iter().position(|h| *h == inst) {
                        hidden.remove(i);
                    } else {
                        hidden.push(inst);
                    }
                    self.apply(Command::SetHiddenInstruments {
                        section,
                        instruments: hidden,
                    });
                }
            }
            Message::ToggleCollapsed => {
                if let Some(section) = self.selected_section().map(str::to_owned)
                    && !self.board_options.collapsed.remove(&section)
                {
                    self.board_options.collapsed.insert(section);
                }
            }
            Message::Info(field, value) => {
                self.apply(Command::SetInfo {
                    field,
                    value: Some(value),
                });
            }
            Message::AddInstrument(name) => {
                if let Some(instrument) = templates::instrument(&name) {
                    self.apply(Command::AddInstrument { instrument });
                }
            }
            Message::RemoveInstrument(id) => {
                self.apply(Command::RemoveInstrument { id });
                self.input.caret = None;
                self.input.selected = None;
                self.input.stop();
            }
            Message::NewViewName(s) => self.forms.new_view = s,
            Message::AddView => {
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
            Message::RenameView(id, name) => {
                self.apply(Command::RenameView { id, name });
            }
            Message::ToggleViewInstrument(id, inst) => {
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
            Message::RemoveView(id) => {
                if self.preview.target.as_deref() == Some(&id) {
                    self.preview.target = None;
                }
                self.apply(Command::RemoveView { id });
            }
            Message::TextInput(value) => self.text_input(value),
            Message::TextSubmit => self.text_commit(true),
            Message::TextCancel => self.text_entry = None,
            Message::New(template) => {
                let score = templates::new_score(template, "Untitled");
                let shell = std::mem::take(&mut self.shell);
                *self = Editor::new(score, None, self.renderer.clone(), self.prefs.clone());
                self.shell = Shell {
                    start: false,
                    ..shell
                };
                self.status = format!("New {} score", template.name());
            }
            Message::Open => {
                if let Some(path) = files::pick_open() {
                    self.open(&path);
                }
            }
            Message::OpenRecent(path) => self.open(&path),
            Message::Run(cmd) => return self.run(cmd),
            Message::RibbonTab(tab) => {
                if self.shell.tab == tab {
                    // Clicking the open tab again collapses or expands the ribbon.
                    if self.prefs.ribbon_collapsed {
                        self.prefs.ribbon_collapsed = false;
                        self.save_prefs();
                    }
                }
                self.shell.tab = tab;
            }
            Message::SelectBlock(b) => {
                self.select_block(Some(b));
                self.scroll_to_block(b);
            }
            Message::PaletteQuery(q) => {
                if let Some(p) = &mut self.shell.palette {
                    p.query = q;
                    p.selected = 0;
                }
            }
            Message::PaletteMove(d) => {
                let n = crate::overlays::palette_matches(self).len();
                if let Some(p) = &mut self.shell.palette
                    && n > 0
                {
                    p.selected = (p.selected as i64 + i64::from(d)).rem_euclid(n as i64) as usize;
                }
            }
            Message::PaletteSubmit => {
                let matches = crate::overlays::palette_matches(self);
                let pick = self
                    .shell
                    .palette
                    .as_ref()
                    .and_then(|p| matches.get(p.selected).copied());
                if let Some(cmd) = pick {
                    return self.update(Message::PalettePick(cmd));
                }
            }
            Message::PalettePick(cmd) => {
                self.shell.palette = None;
                return self.run(cmd);
            }
            Message::Dismiss => {
                if self.shell.list.take().is_none()
                    && self.shell.find.take().is_none()
                    && self.shell.context.take().is_none()
                    && self.shell.palette.take().is_none()
                    && !std::mem::take(&mut self.shell.preferences)
                    && !std::mem::take(&mut self.about)
                {
                    self.shell.start = false;
                }
            }
            Message::KeypadLayout(layout) => self.input.layout = layout,
            Message::ListMove(d) => {
                if let Some(l) = &mut self.shell.list
                    && !l.items.is_empty()
                {
                    let n = l.items.len() as i64;
                    l.selected = (l.selected as i64 + i64::from(d)).rem_euclid(n) as usize;
                }
            }
            Message::ListSubmit => {
                if let Some(i) = self.shell.list.as_ref().map(|l| l.selected) {
                    return self.update(Message::ListPick(i));
                }
            }
            Message::ListPick(i) => {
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
            Message::FindQuery(q) => {
                if let Some(f) = &mut self.shell.find {
                    f.query = q;
                }
            }
            Message::FindSubmit => {
                let Some(f) = self.shell.find.clone() else {
                    return Task::none();
                };
                if f.tuplet {
                    match notare_engine::input::parse_ratio(&f.query) {
                        Some(ratio) => {
                            self.shell.find = None;
                            let effect = self.input.custom_tuplet(&mut self.doc, ratio);
                            return self.effect(effect);
                        }
                        None => self.status = "Type a ratio such as 5:4, or 5".into(),
                    }
                } else if f.endings {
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
            Message::FitSection => self.fit_section(),
            Message::DragStart(target) => {
                let p = self.shell.pointer;
                self.shell.drag = Some(match target {
                    DragTarget::Keypad => Drag::Keypad {
                        from: p,
                        at: self.shell.keypad_at,
                    },
                    DragTarget::LeftPanel => Drag::LeftPanel {
                        from: p.x,
                        width: self.prefs.arrangement_width,
                    },
                    DragTarget::RightPanel => Drag::RightPanel {
                        from: p.x,
                        width: self.prefs.inspector_width,
                    },
                });
            }
            Message::Pointer(p) => {
                self.shell.pointer = p;
                match self.shell.drag {
                    Some(Drag::Keypad { from, at }) => {
                        self.shell.keypad_at = at + Vector::new(from.x - p.x, from.y - p.y);
                    }
                    Some(Drag::LeftPanel { from, width }) => {
                        self.prefs.arrangement_width =
                            (width + p.x - from).clamp(PANEL_MIN, PANEL_MAX);
                    }
                    Some(Drag::RightPanel { from, width }) => {
                        self.prefs.inspector_width =
                            (width - (p.x - from)).clamp(PANEL_MIN, PANEL_MAX);
                    }
                    None => {}
                }
            }
            Message::DragEnd => {
                if let Some(drag) = self.shell.drag.take()
                    && !matches!(drag, Drag::Keypad { .. })
                {
                    self.save_prefs();
                }
            }
            Message::Tick(now) => self.shell.toasts.retain(|t| t.until > now),
            Message::CloseToast(id) => self.shell.toasts.retain(|t| t.id != id),
            Message::ToastUndo(id) => {
                self.shell.toasts.retain(|t| t.id != id);
                return self.update(Message::Undo);
            }
            Message::SystemDark(dark) => self.shell.system_dark = dark,
            Message::Save => return self.save(false),
            Message::SaveAs => return self.save(true),
            Message::Zoom(f) => {
                let anchor = Vector::new(self.size.width / 2.0, self.size.height / 2.0);
                self.zoom_at(anchor, f);
            }
            Message::FitWidth => {
                let s = (self.size.width / self.board.width.max(1.0)).clamp(4.0, 16.0);
                self.camera.zoom = s / crate::painter::BASE_STAFF_SPACE;
                self.camera.offset = Vector::ZERO;
            }
            Message::ForceCpu(on) => {
                self.prefs.force_cpu_rendering = on;
                self.save_prefs();
                self.status = "Force CPU rendering takes effect when Notare starts again".into();
            }
            Message::About(on) => self.about = on,
            Message::Smoke(shot) => return crate::smoke::finish(&shot, &self.renderer),
        }
        Task::none()
    }

    pub(crate) fn save_prefs(&mut self) {
        if let Err(e) = self.prefs.save() {
            self.status = format!("Could not save preferences: {e}");
        }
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

    fn save(&mut self, ask: bool) -> Task<Message> {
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

    /// After undo or redo: drop a selection that no longer exists.
    fn fix_selection(&mut self) {
        if let Some((section, event)) = &self.input.selected {
            let gone = self
                .doc
                .score()
                .sections
                .get(section)
                .is_none_or(|s| notare_engine::edit::find_event(s, event).is_none());
            if gone {
                self.input.selected = None;
            }
        }
        if let Some(c) = &self.input.caret
            && !self.doc.score().sections.contains_key(&c.loc.section)
        {
            self.input.caret = None;
            self.input.stop();
        }
    }

    fn entry_action(&mut self, action: EntryAction) {
        let Some(index) = self.block().and_then(|b| b.entry) else {
            self.status = "Select a section in the arrangement first".into();
            return;
        };
        let section = self.selected_section().unwrap_or_default().to_owned();
        let n = self.doc.score().arrangement.len();
        let command = match action {
            EntryAction::LinkedRepeat => Command::LinkedRepeat { index },
            EntryAction::Duplicate => Command::Duplicate { index },
            EntryAction::MakeIndependent => Command::MakeIndependent { index },
            EntryAction::AddEnding => {
                let base = self.doc.score().sections[&section]
                    .ending_of
                    .clone()
                    .unwrap_or(section);
                Command::AddAlternateEnding { section: base }
            }
            EntryAction::Delete => {
                let ending_of = self.doc.score().sections[&section].ending_of.clone();
                if let Some(base) = ending_of {
                    self.ask_delete_ending(&section, &base);
                    return;
                }
                Command::RemoveEntry { index }
            }
            EntryAction::Up if index > 0 => Command::MoveEntry {
                from: index,
                to: index - 1,
            },
            EntryAction::Down if index + 1 < n => Command::MoveEntry {
                from: index,
                to: index + 1,
            },
            EntryAction::Up | EntryAction::Down => return,
        };
        let delete = action == EntryAction::Delete;
        if let Some(out) = self.apply(command) {
            self.refresh_board();
            let entry = out
                .entry
                .or(if delete { index.checked_sub(1) } else { None });
            let block = entry.and_then(|e| self.board.block_of_entry(e));
            self.select_block(block);
            if delete {
                self.fix_selection();
            }
        }
    }

    fn scroll_to_block(&mut self, b: usize) {
        let block = &self.board.blocks[b];
        let (x, y) = self.camera.to_screen(block.x, block.y);
        if y < 0.0 || y > self.size.height * 0.7 {
            self.camera.offset.y += y - 20.0;
        }
        if x < 0.0 || x > self.size.width * 0.7 {
            self.camera.offset.x += x - 20.0;
        }
        self.clamp_camera();
    }

    /// Keeps the caret on screen while typing.
    fn follow_caret(&mut self) {
        let marks = self.marks();
        let Some((bi, x, top)) = marks.caret else {
            return;
        };
        let block = &self.board.blocks[bi];
        let (sx, sy) = block.strip_origin();
        let (px, py) = self.camera.to_screen(sx + x, sy + top);
        let margin = 80.0;
        if px > self.size.width - margin {
            self.camera.offset.x += px - self.size.width * 0.5;
        } else if px < margin && self.camera.offset.x > 0.0 {
            self.camera.offset.x += px - self.size.width * 0.3;
        }
        if py > self.size.height - margin || py < 20.0 {
            self.camera.offset.y += py - self.size.height * 0.3;
        }
        self.clamp_camera();
    }

    fn zoom_at(&mut self, anchor: Vector, factor: f32) {
        let old = self.camera.zoom;
        self.camera.zoom = (old * factor).clamp(0.3, 6.0);
        let k = self.camera.zoom / old;
        self.camera.offset = (self.camera.offset + anchor) * k - anchor;
        self.clamp_camera();
    }

    fn key(&mut self, key: KeyPress) -> Task<Message> {
        let m = key.mods;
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
        if let Some((_, cmd)) = crate::commands::profile_keys(profile)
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
        if self.blocked(key) {
            return Task::none();
        }
        // N with nothing selected starts at the selected section.
        if key.code == KeyCode::Letter('n')
            && !m.command
            && !m.shift
            && !m.alt
            && profile == Profile::Sibelius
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
        let bare = !m.alt && !m.command && !m.shift;
        let duration = match key.code {
            KeyCode::Pad(PadKey::Digit(1..=8)) => profile == Profile::FinaleSimple && bare,
            KeyCode::Digit(0..=8) => {
                (profile == Profile::FinaleLaptop && bare)
                    || (profile.is_finale() && m.alt && m.command && m.shift)
            }
            _ => false,
        };
        if duration
            && !self.input.active
            && self.input.selected.is_none()
            && let Some(caret) = self.input.caret.clone().or_else(|| self.default_caret())
        {
            self.input.start(caret);
        }
        let effect = self.input.key(&mut self.doc, key);
        self.effect(effect)
    }

    /// Keys refused where notes can't change: a linked repeat (only its
    /// lyrics are its own) and a read-only file.
    pub(crate) fn blocked(&mut self, key: KeyPress) -> bool {
        let navigation = matches!(
            key.code,
            KeyCode::Left | KeyCode::Right | KeyCode::Escape | KeyCode::Tab
        );
        if let Some(block) = self.block()
            && !block.editable()
            && (self.input.selected.is_some() || self.input.range.is_some())
        {
            let lyric = key.code == KeyCode::Letter('l') && key.mods.command;
            if !lyric && !navigation {
                self.status = "This is a linked repeat: its notes are the source's. Use Make independent to change them.".into();
                return true;
            }
        }
        if self.read_only && !navigation {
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
            Effect::TupletRatio => {
                self.shell.find = Some(FindBar {
                    query: "3:2".into(),
                    goto: false,
                    endings: false,
                    tuplet: true,
                });
                return iced::widget::operation::focus(crate::overlays::FIND_INPUT);
            }
            Effect::Request(kind) => {
                self.open_text(kind);
                if self.text_entry.is_some() {
                    return iced::widget::operation::focus(crate::ui::TEXT_ENTRY);
                }
            }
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

    /// Runs a Sibelius note input key for a command from the ribbon, a menu
    /// or the palette, in any profile, on the Keypad layout that has it.
    pub(crate) fn engine_key(
        &mut self,
        key: KeyPress,
        layout: Option<notare_engine::input::PadLayout>,
    ) -> Task<Message> {
        if self.mode == Mode::Preview || self.blocked(key) {
            return Task::none();
        }
        let (profile, laptop, before) = (self.input.profile, self.input.laptop, self.input.layout);
        self.input.profile = Profile::Sibelius;
        self.input.laptop = false;
        if let Some(l) = layout {
            self.input.layout = l;
        }
        let effect = self.input.key(&mut self.doc, key);
        self.input.profile = profile;
        self.input.laptop = laptop;
        if layout.is_some() {
            self.input.layout = before;
        }
        self.effect(effect)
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

    /// Opens the Find bar, or the Go to bar box.
    pub(crate) fn open_find(&mut self, goto: bool) -> Task<Message> {
        self.shell.find = Some(FindBar {
            query: if goto {
                String::new()
            } else {
                self.shell.find_query.clone()
            },
            goto,
            endings: false,
            tuplet: false,
        });
        iced::widget::operation::focus(crate::overlays::FIND_INPUT)
    }

    /// Selects the next match of the Find bar's text: section names,
    /// Rehearsal Marks, text, lyrics and Chord Symbols.
    pub(crate) fn find_next(&mut self) {
        let query = self.shell.find_query.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let matches = find_matches(self.doc.score(), &query);
        if matches.is_empty() {
            self.status = format!("No match for “{}”", self.shell.find_query.trim());
            return;
        }
        let i = self.shell.find_index % matches.len();
        self.shell.find_index = i + 1;
        let (section, event, what) = matches[i].clone();
        if let Some(b) = self.board.block_of_section(&section) {
            self.select_block(Some(b));
            self.scroll_to_block(b);
        }
        self.input.range = None;
        self.input.selected = event.map(|e| (section, e));
        self.status = format!("{what} ({} of {})", i + 1, matches.len());
    }

    /// Selects the first note of a bar of the selected section (bar 1 is
    /// the first full bar; a pick-up is bar 0).
    /// The bar selection Make alternate endings works on: the section and
    /// where the endings start, when the selection runs to the section's end
    /// in a section that can take endings.
    pub(crate) fn endings_range(&self) -> Option<(String, Fraction)> {
        let r = self.input.range.as_ref()?;
        let score = self.doc.score();
        let s = score.sections.get(&r.section)?;
        if s.ending_of.is_some()
            || score
                .sections
                .values()
                .any(|x| x.ending_of.as_deref() == Some(r.section.as_str()))
        {
            return None;
        }
        let bars = notare_engine::bars::section_bars(s);
        let last = bars.last()?;
        // The bar the selection starts in, and never the first bar.
        let start = bars.iter().rev().find(|b| b.start <= r.from)?.start;
        (r.to >= last.end() && start > Fraction::ZERO).then(|| (r.section.clone(), start))
    }

    /// Deleting an ending: with two, asks what becomes of the other one;
    /// with more, deletes it.
    fn ask_delete_ending(&mut self, ending: &str, base: &str) {
        let score = self.doc.score();
        let count = score
            .sections
            .values()
            .filter(|s| s.ending_of.as_deref() == Some(base))
            .count();
        if count != 2 {
            self.delete_ending(ending.to_owned(), true);
            return;
        }
        let other = score
            .sections
            .values()
            .find(|s| {
                s.ending_of.as_deref() == Some(base)
                    && s.ending_number != score.sections[ending].ending_number
            })
            .map_or_else(|| "the other ending".to_owned(), |s| s.name.clone());
        let base_name = score.sections[base].name.clone();
        self.shell.list = Some(ListOverlay {
            kind: ListKind::LastEnding(ending.to_owned()),
            items: vec![
                format!("Merge {other} into {base_name}"),
                "Delete both endings".into(),
            ],
            selected: 0,
        });
    }

    fn delete_ending(&mut self, section: String, merge_last: bool) {
        if let Some(out) = self.apply(Command::DeleteEnding {
            section,
            merge_last,
        }) {
            self.refresh_board();
            if let Some(b) = out.entry.and_then(|e| self.board.block_of_entry(e)) {
                self.select_block(Some(b));
                self.scroll_to_block(b);
            }
            self.status = "Deleted the ending".into();
        }
    }

    /// Asks how many alternate endings to make.
    pub(crate) fn open_endings_prompt(&mut self) -> Task<Message> {
        if self.endings_range().is_none() {
            self.status = "Select the section's last bars first".into();
            return Task::none();
        }
        self.shell.find = Some(FindBar {
            query: "2".into(),
            goto: false,
            endings: true,
            tuplet: false,
        });
        iced::widget::operation::focus(crate::overlays::FIND_INPUT)
    }

    /// Makes `count` alternate endings from the selected last bars.
    pub(crate) fn make_endings(&mut self, count: u32) {
        let Some((section, from)) = self.endings_range() else {
            return;
        };
        if let Some(out) = self.apply(Command::EndingsFromBars {
            section,
            from,
            count,
        }) {
            self.input.range = None;
            self.input.selected = None;
            self.refresh_board();
            if let Some(b) = out.entry.and_then(|e| self.board.block_of_entry(e)) {
                self.select_block(Some(b));
                self.scroll_to_block(b);
                self.caret_to_section_start();
            }
            self.status = format!(
                "Made {count} alternate ending{}",
                if count == 1 { "" } else { "s" }
            );
        }
    }

    fn go_to_bar(&mut self, number: &str) {
        let Ok(n) = number.parse::<usize>() else {
            self.status = "Type a bar number".into();
            return;
        };
        let Some(section_id) = self.selected_section().map(str::to_owned) else {
            return;
        };
        let score = self.doc.score();
        let section = &score.sections[&section_id];
        let bars = notare_engine::bars::section_bars(section);
        let pickup = bars.first().is_some_and(|b| b.pickup);
        let index = if pickup { n } else { n.saturating_sub(1) };
        let Some(bar) = bars.get(index) else {
            self.status = format!("This section has {} bars", bars.len() - usize::from(pickup));
            return;
        };
        let first = section
            .staves
            .values()
            .filter_map(|c| c.voices.first())
            .flatten()
            .filter(|e| e.grace.is_none() && e.at >= bar.start && e.at < bar.end())
            .min_by_key(|e| e.at)
            .map(|e| e.id.clone());
        self.input.range = None;
        self.input.selected = first.map(|e| (section_id.clone(), e));
        if let Some(b) = self.board.block_of_section(&section_id) {
            let strip = self.board.blocks[b].strip.as_ref();
            let x = strip.and_then(|s| board::x_of(&s.map, bar.start));
            if let Some(x) = x {
                let (sx, _) = self.board.blocks[b].strip_origin();
                let (px, _) = self.camera.to_screen(sx + x, 0.0);
                self.camera.offset.x += px - self.size.width * 0.3;
            }
            self.scroll_to_block(b);
        }
        self.status = format!("Bar {n}");
    }

    /// Fits the selected section in the window (Ctrl+0 in Sibelius).
    fn fit_section(&mut self) {
        let Some(b) = self.selected_block.or_else(|| {
            self.selected_section()
                .and_then(|s| self.board.block_of_section(s))
        }) else {
            return self.update_fit_width();
        };
        let block = &self.board.blocks[b];
        let (w, h) = (block.width.max(1.0), block.height.max(1.0));
        let space = ((self.size.width - 40.0) / w)
            .min((self.size.height - 40.0) / h)
            .clamp(3.0, 16.0);
        self.camera.zoom = space / crate::painter::BASE_STAFF_SPACE;
        let (bx, by) = (block.x, block.y);
        let s = self.camera.staff_space();
        self.camera.offset = Vector::new(bx * s - 20.0, by * s - 20.0);
        self.clamp_camera();
    }

    fn update_fit_width(&mut self) {
        let _ = self.update(Message::FitWidth);
    }

    /// Selects the whole section as a passage (Ctrl+A).
    pub(crate) fn select_all(&mut self) {
        let Some(section) = self
            .input
            .caret
            .as_ref()
            .map(|c| c.loc.section.clone())
            .or_else(|| self.input.selected.as_ref().map(|s| s.0.clone()))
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
        self.input.range = Some(notare_engine::input::Range {
            section,
            staves,
            from: Fraction::ZERO,
            to: notare_engine::bars::section_length(s),
        });
    }

    /// Points the caret at the start of the selected section (the pick-up,
    /// if it has one), moving note input there when it is on.
    fn caret_to_section_start(&mut self) {
        let Some(caret) = self.default_caret() else {
            return;
        };
        self.input.selected = None;
        self.input.range = None;
        if self.input.active {
            self.input.start(caret);
        } else {
            self.input.caret = Some(caret);
        }
    }

    /// The start of the selected section's first staff.
    fn default_caret(&self) -> Option<Caret> {
        let block = self
            .block()
            .filter(|b| b.editable())
            .or_else(|| self.board.blocks.iter().find(|b| b.editable()))?;
        let staff = block.strip.as_ref()?.map.staves.first()?.staff.clone();
        Some(Caret {
            loc: Loc {
                section: block.section.clone(),
                staff,
                voice: 0,
            },
            at: Fraction::ZERO,
            pitch: None,
        })
    }

    fn surface(&mut self, event: SurfaceEvent) -> Task<Message> {
        if self.mode == Mode::Preview {
            if let SurfaceEvent::Scrolled { dx, dy, .. } = event {
                self.preview.scroll.x =
                    (self.preview.scroll.x - dx - if self.preview.landscape { dy } else { 0.0 })
                        .max(0.0);
                if !self.preview.landscape {
                    self.preview.scroll.y = (self.preview.scroll.y - dy).max(0.0);
                }
            }
            if let SurfaceEvent::Resized(size) = event {
                self.size = size;
            }
            return Task::none();
        }
        match event {
            SurfaceEvent::Resized(size) => {
                self.size = size;
                self.clamp_camera();
            }
            SurfaceEvent::Scrolled {
                at,
                dx,
                dy,
                modifiers,
            } => {
                if modifiers.command() {
                    self.zoom_at(Vector::new(at.x, at.y), 1.0 + dy / 400.0);
                } else if modifiers.shift() {
                    self.camera.offset.x -= dy + dx;
                } else {
                    self.camera.offset.x -= dx;
                    self.camera.offset.y -= dy;
                }
                self.clamp_camera();
            }
            SurfaceEvent::Moved { at } => {
                if let Some((start, offset)) = self.drag {
                    self.camera.offset = offset - Vector::new(at.x - start.x, at.y - start.y);
                    self.clamp_camera();
                }
                self.hover = Some(at);
            }
            SurfaceEvent::Left => self.hover = None,
            SurfaceEvent::Pressed {
                at,
                button,
                modifiers,
            } => {
                if button == iced::mouse::Button::Middle {
                    self.drag = Some((at, self.camera.offset));
                } else if button == iced::mouse::Button::Left && modifiers.alt() {
                    self.shell.context = None;
                    self.alt_click(at);
                } else if button == iced::mouse::Button::Left {
                    self.shell.context = None;
                    self.click(at, modifiers.shift());
                } else if button == iced::mouse::Button::Right {
                    // Select what is under the pointer (outside note input,
                    // where a click would place a note), then offer its
                    // commands.
                    let (bx, by) = self.camera.to_board(at.x, at.y);
                    let hit = self.board.hit(bx, by);
                    let header = hit.as_ref().is_some_and(|h| h.header);
                    let event = hit.as_ref().is_some_and(|h| h.event.is_some());
                    // A right-click inside the bar selection keeps it, so
                    // its commands act on every selected bar.
                    if !self.input.active && !self.in_bar_selection(hit.as_ref()) {
                        self.click(at, false);
                    }
                    let items = self.context_commands(header, event);
                    self.shell.context = Some((self.shell.pointer, items));
                }
            }
            SurfaceEvent::Released { .. } => {
                self.drag = None;
                self.shell.drag = None;
            }
        }
        Task::none()
    }

    /// A pitch clicked on a staff line or space, with the Keypad's chosen
    /// accidental (used up) or the key signature's.
    fn spelled(&mut self, caret: &Caret, pitch: notare_model::Pitch) -> notare_model::Pitch {
        if let Some(alter) = self.input.accidental.take() {
            return notare_model::Pitch { alter, ..pitch };
        }
        let score = self.doc.score();
        let Some(section) = score.sections.get(&caret.loc.section) else {
            return pitch;
        };
        let fifths = self
            .input
            .shown_key(score, section, &caret.loc.staff, caret.at);
        notare_model::Pitch {
            alter: notare_engine::input::key_alter(fifths, pitch.step),
            ..pitch
        }
    }

    /// A click on the canvas.
    pub fn click(&mut self, at: Point, shift: bool) {
        let (bx, by) = self.camera.to_board(at.x, at.y);
        let Some(hit) = self.board.hit(bx, by) else {
            self.input.selected = None;
            return;
        };
        let block = self.board.blocks[hit.block].clone();
        if hit.header {
            if let BlockKind::LinkedRepeat { .. } = block.kind {
                let id = self.doc.score().arrangement[block.entry.expect("in arrangement")]
                    .id
                    .clone();
                if !self.board_options.expanded.remove(&id) {
                    self.board_options.expanded.insert(id);
                }
            }
            self.select_block(Some(hit.block));
            return;
        }
        self.select_block(Some(hit.block));
        // Mouse entry in note input. Like a typed letter, the note takes
        // the Keypad's accidental if one is chosen, otherwise the key's.
        if self.input.active && block.editable() {
            if let (Some(event), true) = (hit.event.as_ref().or(hit.column.as_ref()), shift) {
                // Shift-click adds the pitch to the chord under the pointer.
                if let Some((_, _, _, caret, pitch, _)) = self.mouse_target(at) {
                    let pitch = self.spelled(&caret, pitch);
                    let stored = self
                        .input
                        .to_stored(self.doc.score(), &caret.loc.staff, pitch);
                    self.apply(Command::AddPitch {
                        section: block.section.clone(),
                        event: event.clone(),
                        pitch: stored,
                    });
                }
                return;
            }
            if let Some((_, _, _, caret, pitch, _)) = self.mouse_target(at) {
                let pitch = self.spelled(&caret, pitch);
                let stored = self
                    .input
                    .to_stored(self.doc.score(), &caret.loc.staff, pitch);
                let dur = self.input.value();
                if let Some(out) = self.apply(Command::PlaceEvent {
                    loc: caret.loc.clone(),
                    at: caret.at,
                    dur,
                    pitches: vec![stored],
                    mode: self.input.mode,
                }) {
                    self.input.caret = Some(Caret {
                        at: out.next_at.unwrap_or(caret.at),
                        ..caret
                    });
                    self.input.selected = out.event;
                }
            }
            return;
        }
        // Otherwise select the event, or place the caret for note input.
        // Shift-click extends the selection to a passage.
        let strip = block.strip.as_ref().expect("not a header");
        self.input.chord_note = None;
        if shift
            && let Some(event) = &hit.event
            && let Some(range) = self.passage_to(&block.section, event)
        {
            self.input.range = Some(range);
            return;
        }
        // What a Shift-click in a bar extends from.
        let anchor = (self.input.range.take(), self.input.selected.clone());
        if let Some(event) = hit.event {
            self.input.selected = Some((block.section.clone(), event.clone()));
            if let Ok((loc, at)) =
                notare_engine::input::locate(self.doc.score(), &block.section, &event)
            {
                self.input.caret = Some(Caret {
                    loc,
                    at,
                    pitch: None,
                });
            }
        } else {
            self.input.selected = None;
            // A click in a bar's empty space selects the bar; Shift-click
            // extends a bar selection to it.
            if let (Some(s), Some(b)) = (hit.staff, hit.bar) {
                let bar = &strip.map.bars[b];
                let staff = strip.map.staves[s].staff.clone();
                self.input.range = Some(self.bar_range(
                    &anchor,
                    &block.section,
                    &staff,
                    bar.start,
                    bar.end,
                    shift,
                ));
            }
            if let (Some(s), Some(b)) = (hit.staff, hit.bar) {
                let bar = &strip.map.bars[b];
                let at = if hit.local.0 >= bar.right {
                    bar.end
                } else {
                    bar.start
                };
                self.input.caret = Some(Caret {
                    loc: Loc {
                        section: block.section.clone(),
                        staff: strip.map.staves[s].staff.clone(),
                        voice: self.input.caret.as_ref().map_or(0, |c| c.loc.voice),
                    },
                    at,
                    pitch: None,
                });
            }
        }
    }

    /// True when a hit falls inside the selected bars.
    fn in_bar_selection(&self, hit: Option<&crate::board::Hit>) -> bool {
        let (Some(hit), Some(r)) = (hit, &self.input.range) else {
            return false;
        };
        let Some(block) = self.board.blocks.get(hit.block) else {
            return false;
        };
        let (Some(strip), Some(s), Some(b)) = (block.strip.as_ref(), hit.staff, hit.bar) else {
            return false;
        };
        let bar = &strip.map.bars[b];
        block.section == r.section
            && r.staves.contains(&strip.map.staves[s].staff)
            && bar.start >= r.from
            && bar.start < r.to
    }

    /// The bar selection a click in a bar makes: the bar, or with Shift the
    /// passage from the current selection to it.
    fn bar_range(
        &self,
        anchor: &(
            Option<notare_engine::input::Range>,
            Option<(String, String)>,
        ),
        section: &str,
        staff: &str,
        from: Fraction,
        to: Fraction,
        shift: bool,
    ) -> notare_engine::input::Range {
        let one = notare_engine::input::Range {
            section: section.to_owned(),
            staves: vec![staff.to_owned()],
            from,
            to,
        };
        let anchor = match anchor {
            (Some(r), _) if shift && r.section == section => (
                r.staves.first().cloned(),
                r.staves.last().cloned(),
                r.from,
                r.to,
            ),
            (_, Some((sec, ev))) if shift && sec == section => {
                match notare_engine::input::locate(self.doc.score(), sec, ev) {
                    Ok((loc, at)) => (Some(loc.staff.clone()), Some(loc.staff), at, at),
                    Err(_) => return one,
                }
            }
            _ => return one,
        };
        let order: Vec<String> = self
            .doc
            .score()
            .instruments
            .iter()
            .flat_map(|i| i.staves.iter().map(|x| x.id.clone()))
            .collect();
        let pos = |id: &Option<String>| {
            id.as_ref()
                .and_then(|id| order.iter().position(|x| x == id))
        };
        let (Some(a), Some(b), Some(c)) = (
            pos(&anchor.0),
            pos(&anchor.1),
            order.iter().position(|x| x == staff),
        ) else {
            return one;
        };
        let (top, bottom) = (a.min(c), b.max(c));
        notare_engine::input::Range {
            section: section.to_owned(),
            staves: order[top..=bottom].to_vec(),
            from: anchor.2.min(from),
            to: anchor.3.max(to),
        }
    }

    /// Copy (and with `cut`, Cut): puts the selection on the clipboard.
    pub(crate) fn copy_selection(&mut self, cut: bool) {
        let Some(clip) = self.input.copy(&self.doc) else {
            self.status = "Select a note or a bar to copy".into();
            return;
        };
        self.clipboard = Some(clip);
        if cut {
            if self.input.range.is_some() {
                let effect = self.input.clear_passage(&mut self.doc);
                let _ = self.effect(effect.unwrap_or_else(|e| Effect::Status(e.to_string())));
            } else if let Some((section, event)) = self.input.selected.clone() {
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

    /// The passage from the selection (or the current passage) to an event,
    /// for Shift-click.
    fn passage_to(&self, section: &str, event: &str) -> Option<notare_engine::input::Range> {
        let score = self.doc.score();
        let s = score.sections.get(section)?;
        let (staff, v, i) = notare_engine::edit::find_event(s, event)?;
        let e = &s.staves[&staff].voices[v][i];
        let (anchor_staff, from, to) = match (&self.input.range, &self.input.selected) {
            (Some(r), _) if r.section == section => (r.staves.first()?.clone(), r.from, r.to),
            (_, Some((sec, sel))) if sec == section => {
                let (ast, av, ai) = notare_engine::edit::find_event(s, sel)?;
                let a = &s.staves[&ast].voices[av][ai];
                (ast, a.at, a.at + a.dur)
            }
            _ => return None,
        };
        let order: Vec<String> = score
            .instruments
            .iter()
            .flat_map(|i| i.staves.iter().map(|x| x.id.clone()))
            .collect();
        let a = order.iter().position(|x| *x == anchor_staff)?;
        let b = order.iter().position(|x| *x == staff)?;
        let staves = order[a.min(b)..=a.max(b)].to_vec();
        Some(notare_engine::input::Range {
            section: section.to_owned(),
            staves,
            from: from.min(e.at),
            to: to.max(e.at + e.dur),
        })
    }

    /// Alt+click: copies the selection to where the pointer is.
    fn alt_click(&mut self, at: Point) {
        if self.mode != Mode::Edit || self.read_only {
            return;
        }
        let (bx, by) = self.camera.to_board(at.x, at.y);
        let Some(hit) = self.board.hit(bx, by) else {
            return;
        };
        let block = &self.board.blocks[hit.block];
        if !block.editable() || hit.header {
            return;
        }
        let Some(strip) = block.strip.as_ref() else {
            return;
        };
        let target_at = if let Some(event) = &hit.event {
            notare_engine::input::locate(self.doc.score(), &block.section, event)
                .ok()
                .map(|(_, a)| a)
        } else {
            hit.bar.map(|b| strip.map.bars[b].start)
        };
        let (Some(s), Some(target_at)) = (hit.staff, target_at) else {
            return;
        };
        let voice = self
            .input
            .selected
            .as_ref()
            .and_then(|(sec, e)| notare_engine::input::locate(self.doc.score(), sec, e).ok())
            .map_or(0, |(l, _)| l.voice);
        let target = Caret {
            loc: Loc {
                section: block.section.clone(),
                staff: strip.map.staves[s].staff.clone(),
                voice,
            },
            at: target_at,
            pitch: None,
        };
        let effect = self.input.copy_to(&mut self.doc, &target);
        let _ = self.effect(effect);
    }

    // ---- Lyrics, Chord Symbols and text ----

    fn open_text(&mut self, kind: TextRequest) {
        let Some((section, event)) = self.input.selected.clone() else {
            self.status = "Select a note first".into();
            return;
        };
        // On an expanded linked repeat, lyrics go to that repeat.
        let target = match self.block() {
            Some(b) if b.section == section && matches!(b.kind, BlockKind::LinkedRepeat { .. }) => {
                let entry = b.entry.expect("in arrangement");
                LyricTarget::Entry(self.doc.score().arrangement[entry].id.clone())
            }
            _ => LyricTarget::Section(section.clone()),
        };
        if kind != TextRequest::Lyric && matches!(target, LyricTarget::Entry(_)) {
            self.status = "A linked repeat only has its own lyrics".into();
            return;
        }
        let value = match kind {
            TextRequest::RehearsalMark => {
                let n = self
                    .doc
                    .score()
                    .sections
                    .values()
                    .map(|s| s.rehearsal_marks.len())
                    .sum::<usize>();
                char::from(b'A' + (n % 26) as u8).to_string()
            }
            _ => String::new(),
        };
        self.input.stop();
        self.text_entry = Some(TextEntry {
            kind,
            value,
            section,
            event,
            target,
            in_word: false,
            committed: String::new(),
        });
    }

    fn text_input(&mut self, value: String) {
        let Some(entry) = &mut self.text_entry else {
            return;
        };
        let full = value.clone();
        let value = match value.strip_prefix(entry.committed.as_str()) {
            Some(rest) if !entry.committed.is_empty() => rest.to_owned(),
            _ => {
                entry.committed.clear();
                value
            }
        };
        let advance = match entry.kind {
            TextRequest::Lyric => value.ends_with(' ') || value.ends_with('-'),
            TextRequest::ChordSymbol => value.ends_with(' '),
            _ => false,
        };
        entry.value = value;
        if advance {
            self.text_commit(false);
            // Moved on: the box still shows `full` until it is drawn again.
            if let Some(entry) = &mut self.text_entry
                && entry.value.is_empty()
            {
                entry.committed = full;
            }
        }
    }

    /// Commits the text box. Lyrics and Chord Symbols move on to the next
    /// note unless `close`.
    fn text_commit(&mut self, close: bool) {
        let Some(entry) = self.text_entry.clone() else {
            return;
        };
        let raw = entry.value.clone();
        let hyphen = raw.ends_with('-');
        let text = raw.trim().trim_end_matches('-').trim().to_owned();
        let at = notare_engine::input::locate(self.doc.score(), &entry.section, &entry.event)
            .map(|(_, at)| at)
            .ok();
        let mut next_word = entry.in_word;
        let ok = match entry.kind {
            TextRequest::Lyric => {
                let syllabic = match (entry.in_word, hyphen) {
                    (false, false) => Syllabic::Single,
                    (false, true) => Syllabic::Begin,
                    (true, true) => Syllabic::Middle,
                    (true, false) => Syllabic::End,
                };
                next_word = hyphen;
                if text.is_empty() {
                    true
                } else {
                    self.apply(Command::SetLyric {
                        target: entry.target.clone(),
                        event: entry.event.clone(),
                        text: Some(text),
                        syllabic: Some(syllabic),
                        extend: false,
                    })
                    .is_some()
                }
            }
            TextRequest::ChordSymbol => {
                if text.is_empty() {
                    true
                } else if let Some(chord) = notare_engine::edit::parse_chord(&text) {
                    self.apply(Command::SetChordSymbol {
                        section: entry.section.clone(),
                        at: at.unwrap_or(Fraction::ZERO),
                        chord: Some(chord),
                    })
                    .is_some()
                } else {
                    self.status = format!("{text:?} is not a Chord Symbol (try C, Am7, F/A)");
                    false
                }
            }
            TextRequest::Expression | TextRequest::Technique => {
                let kind = if entry.kind == TextRequest::Expression {
                    TextType::Expression
                } else {
                    TextType::Technique
                };
                text.is_empty()
                    || self
                        .apply(Command::AddText {
                            section: entry.section.clone(),
                            event: entry.event.clone(),
                            kind,
                            text,
                        })
                        .is_some()
            }
            TextRequest::RehearsalMark => {
                let s = &self.doc.score().sections[&entry.section];
                let bar = notare_engine::edit::bar_at(s, at.unwrap_or(Fraction::ZERO)).0;
                self.apply(Command::SetRehearsalMark {
                    section: entry.section.clone(),
                    at: bar,
                    text: Some(text),
                })
                .is_some()
            }
        };
        if !ok {
            return;
        }
        let moves = matches!(entry.kind, TextRequest::Lyric | TextRequest::ChordSymbol);
        if close || !moves {
            self.text_entry = None;
            return;
        }
        // Move to the next note in the voice.
        let next = next_note(self.doc.score(), &entry.section, &entry.event);
        match next {
            Some(event) => {
                self.input.selected = Some((entry.section.clone(), event.clone()));
                self.text_entry = Some(TextEntry {
                    value: String::new(),
                    event,
                    in_word: next_word,
                    committed: String::new(),
                    ..entry
                });
            }
            None => self.text_entry = None,
        }
    }

    /// Lays out Preview again when the score or its settings changed.
    fn refresh_preview(&mut self) {
        if self.mode != Mode::Preview {
            return;
        }
        let (_, w, h) = crate::painter::DEVICES[self.preview.device];
        let device = if self.preview.landscape {
            (h, w)
        } else {
            (w, h)
        };
        let key = self.doc.revision();
        let fresh = matches!(&self.preview_cache, Some((k, p, _, _)) if *k == key && p.target == self.preview.target && p.transpose == self.preview.transpose && p.device == self.preview.device && p.landscape == self.preview.landscape);
        if !fresh {
            let options = notare_layout::Options {
                target: self.preview.target.clone(),
                transpose: self.preview.transpose,
                instrument_pitch: self.input.instrument_pitch,
                viewport: Some(notare_layout::Viewport {
                    width: device.0,
                    height: device.1,
                }),
                ..Default::default()
            };
            let layout = notare_layout::layout(self.doc.score(), &options);
            self.preview_cache = Some((
                key,
                self.preview.clone(),
                Arc::new(layout.display_list),
                layout.staff_space,
            ));
        }
    }

    /// The Preview painter, once Preview has been laid out.
    pub fn preview_painter(&self, palette: crate::painter::Palette) -> Option<PreviewPainter> {
        let (_, w, h) = crate::painter::DEVICES[self.preview.device];
        let device = if self.preview.landscape {
            (h, w)
        } else {
            (w, h)
        };
        let key = self.doc.revision();
        let (_, _, list, staff_space) = self.preview_cache.clone()?;
        Some(PreviewPainter {
            list,
            staff_space,
            device,
            scroll: self.preview.scroll,
            revision: key
                ^ (self.preview.device as u64) << 50
                ^ u64::from(self.preview.landscape) << 55
                ^ ((self.preview.transpose + 20) as u64 * 7919)
                ^ self
                    .preview
                    .target
                    .as_ref()
                    .map_or(0, |t| t.len() as u64 * 104_729),
            palette,
        })
    }

    /// The Keypad duration buttons send the Sibelius key.
    pub fn duration_key(&self, dur: Fraction) -> KeyPress {
        let sib = [
            (Fraction::new(1, 32), 1),
            (Fraction::new(1, 16), 2),
            (Fraction::new(1, 8), 3),
            (Fraction::new(1, 4), 4),
            (Fraction::new(1, 2), 5),
            (Fraction::new(1, 1), 6),
        ];
        let d = sib.iter().find(|(f, _)| *f == dur).map_or(4, |x| x.1);
        KeyPress::plain(KeyCode::Pad(PadKey::Digit(d)))
    }
}

/// The next note (not a rest or grace note) after an event in its voice.
fn next_note(score: &Score, section: &str, event: &str) -> Option<String> {
    let s = score.sections.get(section)?;
    let (staff, v, i) = notare_engine::edit::find_event(s, event)?;
    s.staves[&staff].voices[v][i + 1..]
        .iter()
        .find(|e| e.grace.is_none() && !e.notes.is_empty())
        .map(|e| e.id.clone())
}

/// Matches of a Find: (section id, event to select, what matched), in
/// arrangement order and then the Shelf. `query` is lower case.
pub(crate) fn find_matches(score: &Score, query: &str) -> Vec<(String, Option<String>, String)> {
    let mut order: Vec<String> = Vec::new();
    for e in &score.arrangement {
        if !order.contains(&e.section_id) {
            order.push(e.section_id.clone());
        }
    }
    for id in score.sections.keys() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    let hit = |text: &str| text.to_lowercase().contains(query);
    let mut out = Vec::new();
    for id in order {
        let Some(s) = score.sections.get(&id) else {
            continue;
        };
        let event_at = |at: Fraction| {
            s.staves
                .values()
                .filter_map(|c| c.voices.first())
                .flatten()
                .filter(|e| e.grace.is_none() && e.at >= at)
                .min_by_key(|e| e.at)
                .map(|e| e.id.clone())
        };
        let mut found: Vec<(Fraction, Option<String>, String)> = Vec::new();
        if hit(&s.name) {
            found.push((Fraction::ZERO, None, format!("Section {}", s.name)));
        }
        for m in &s.rehearsal_marks {
            if hit(&m.text) {
                found.push((m.at, event_at(m.at), format!("Rehearsal Mark {}", m.text)));
            }
        }
        for c in &s.chord_symbols {
            let text = notare_engine::edit::chord_text(c);
            if hit(&text) {
                found.push((c.at, event_at(c.at), format!("Chord Symbol {text}")));
            }
        }
        let at_of = |event: &str| {
            notare_engine::edit::find_event(s, event)
                .map(|(st, v, i)| s.staves[&st].voices[v][i].at)
                .unwrap_or(Fraction::ZERO)
        };
        for t in &s.texts {
            if hit(&t.text) {
                let at = t
                    .event
                    .as_deref()
                    .map(at_of)
                    .or(t.at)
                    .unwrap_or(Fraction::ZERO);
                let event = t.event.clone().or_else(|| event_at(at));
                found.push((at, event, format!("Text “{}”", t.text)));
            }
        }
        for l in &s.lyrics {
            if hit(&l.text) {
                found.push((
                    at_of(&l.event),
                    Some(l.event.clone()),
                    format!("Lyric “{}”", l.text),
                ));
            }
        }
        found.sort_by_key(|f| f.0);
        out.extend(found.into_iter().map(|(_, e, w)| (id.clone(), e, w)));
    }
    out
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
