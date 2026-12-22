//! The editor: state, messages and update. The window's widgets are in
//! [`crate::ui`].

mod camera;
mod file;
mod find;
mod keys;
mod marks;
mod message;
mod mouse;
mod preview;
mod sections;
mod selection;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::{Point, Size, Task, Vector};
use notare_engine::edit::{Command, Document, EntryMode, Outcome};
use notare_engine::input::{Marking, NoteInput, Profile};
use notare_engine::templates;
use notare_model::{Fraction, Score, Tempo, TimeSignature};
use notare_vello::backend::Decision;

use crate::board::{Block, Board, BoardOptions};
use crate::painter::Camera;
use crate::popovers::{Step, TextEntry};
use crate::prefs::Preferences;
use crate::shell::{Drag, ListKind, PANEL_MAX, PANEL_MIN, Shell};
use crate::{files, keymaps};

pub use message::{DragTarget, EntryAction, Message};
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
            Message::Key(key) => return self.key(key),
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
                if let Some(key) = self.input.profile.input_key() {
                    return self.key(key);
                }
                // The key map has no key for it (Finale's N is the natural sign):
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
                self.input.articulation_key = None;
                self.prefs.keyboard = p.id().into();
                self.status = keymaps::of(p).chosen.into();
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
            Message::TextInput(value) => return self.text_input(value),
            Message::TextSubmit => return self.text_commit(Step::Close),
            Message::TextCancel => self.text_entry = None,
            Message::PopoverPick(i) => {
                self.choose(i);
                return self.text_commit(Step::Close);
            }
            Message::FieldEscape => {
                if self.text_entry.is_some() {
                    self.text_entry = None;
                } else if self.shell.palette.is_some() || self.shell.find.is_some() {
                    return self.update(Message::Dismiss);
                }
            }
            Message::Modifiers(m) => self.modifiers = m,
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
                if f.endings {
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
