//! The window's chrome state (ribbon, panels, Keypad, Command palette,
//! toasts, dialogs) and how a [`Cmd`] runs.
//!
//! Every command sends the messages the window already had, or applies the
//! engine command the old toolbar applied, so nothing about editing changed;
//! only how it is reached.

use std::time::{Duration, Instant};

use iced::{Point, Task, Vector};
use notare_engine::edit::{Command, EntryMode, TabView};
use notare_engine::input::Gallery;
use notare_theme::{Mode as ChromeMode, PageTheme};

use crate::app::{
    CueDraft, CueMessage, DiagramDraft, DiagramMessage, DrumMapDraft, DrumMessage, Editor,
    EntryAction, FileMessage, InputMessage, Message, Mode, OverlayMessage, Panel, PreviewMessage,
    ScoreMessage, SectionMessage, ZoomMessage,
};
use crate::board::BlockKind;
use crate::commands::{Cmd, When, duration};
use crate::keymaps;
use crate::style::{Density, Look};

/// The ribbon's tabs, in Sibelius order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    /// Clipboard, instruments, selection, undo.
    Home,
    /// Durations, accidentals, voices, ties.
    NoteInput,
    /// Key and time signatures, articulations, dynamics.
    Notations,
    /// Lyrics, Chord Symbols, Expression, Rehearsal Marks, tempo.
    Text,
    /// New sections, linked repeats, endings, transposition.
    Sections,
    /// Playback (Phase 3).
    Play,
    /// Edit or Preview, zoom, panels, theme.
    View,
}

impl Tab {
    /// Every tab, left to right.
    pub const ALL: [Tab; 7] = [
        Tab::Home,
        Tab::NoteInput,
        Tab::Notations,
        Tab::Text,
        Tab::Sections,
        Tab::Play,
        Tab::View,
    ];

    /// The tab's name.
    pub fn name(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::NoteInput => "Note Input",
            Tab::Notations => "Notations",
            Tab::Text => "Text",
            Tab::Sections => "Sections",
            Tab::Play => "Play",
            Tab::View => "View",
        }
    }
}

/// What a drag is moving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    /// The Keypad, from where it was.
    Keypad {
        /// Pointer at the start.
        from: Point,
        /// The Keypad's offset at the start.
        at: Vector,
    },
    /// The Arrangement panel's right edge.
    LeftPanel {
        /// Pointer x at the start.
        from: f32,
        /// Width at the start.
        width: f32,
    },
    /// The Inspector's left edge.
    RightPanel {
        /// Pointer x at the start.
        from: f32,
        /// Width at the start.
        width: f32,
    },
}

/// A message that shows for a few seconds above the status bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// Its id, for closing.
    pub id: u64,
    /// What it says.
    pub text: String,
    /// An error rather than a notice.
    pub error: bool,
    /// Offer Undo.
    pub undo: bool,
    /// When it goes.
    pub until: Instant,
}

/// What a list overlay offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListKind {
    /// Lines or instruments.
    Gallery(Gallery),
    /// Steps Undo can take back.
    Undo,
    /// Steps Redo can apply again.
    Redo,
    /// Deleting one of two endings: merge the other into its section, or
    /// delete both.
    LastEnding(String),
}

/// A short list to pick from: a gallery or the undo history.
#[derive(Debug, Clone, PartialEq)]
pub struct ListOverlay {
    /// What it lists.
    pub kind: ListKind,
    /// Its rows.
    pub items: Vec<String>,
    /// The highlighted row.
    pub selected: usize,
}

/// The Find bar (or the Go to bar box).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FindBar {
    /// What has been typed.
    pub query: String,
    /// Go to bar rather than Find.
    pub goto: bool,
    /// How many alternate endings to make, rather than Find.
    pub endings: bool,
}

/// The Command palette.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Palette {
    /// What has been typed.
    pub query: String,
    /// The highlighted row.
    pub selected: usize,
}

/// The window's chrome.
#[derive(Debug, Clone)]
pub struct Shell {
    /// The ribbon's tab.
    pub tab: Tab,
    /// Showing the Start page instead of the board.
    pub start: bool,
    /// A gallery or the undo history, when open.
    pub list: Option<ListOverlay>,
    /// The Find bar, when open.
    pub find: Option<FindBar>,
    /// The last text searched for, for Find next.
    pub find_query: String,
    /// How many matches Find next has passed.
    pub find_index: usize,
    /// Panels hidden by Hide panels: (arrangement, inspector, Keypad).
    pub hidden_panels: Option<(bool, bool, bool)>,
    /// The Keypad's offset from its home in the canvas's lower right corner.
    pub keypad_at: Vector,
    /// The Command palette, when open.
    pub palette: Option<Palette>,
    /// Toasts, oldest first.
    pub toasts: Vec<Toast>,
    /// The id the next toast takes.
    pub next_toast: u64,
    /// Showing Preferences.
    pub preferences: bool,
    /// The Drum map dialog, when open.
    pub drum_map: Option<DrumMapDraft>,
    /// The Add Cue Notes dialog, when open.
    pub cues: Option<CueDraft>,
    /// The Chord Diagram dialog, when open.
    pub diagram: Option<DiagramDraft>,
    /// A right-click menu: where (window coordinates) and its commands, with
    /// `None` for a separator.
    pub context: Option<(Point, Vec<Option<Cmd>>)>,
    /// The pointer, window coordinates.
    pub pointer: Point,
    /// A drag in progress.
    pub drag: Option<Drag>,
    /// The system asks for dark chrome.
    pub system_dark: bool,
}

impl Default for Shell {
    fn default() -> Self {
        Shell {
            tab: Tab::NoteInput,
            start: false,
            list: None,
            find: None,
            find_query: String::new(),
            find_index: 0,
            hidden_panels: None,
            keypad_at: Vector::ZERO,
            palette: None,
            toasts: Vec::new(),
            next_toast: 0,
            preferences: false,
            drum_map: None,
            cues: None,
            diagram: None,
            context: None,
            pointer: Point::ORIGIN,
            drag: None,
            system_dark: false,
        }
    }
}

/// How long a toast stays.
pub const TOAST_TIME: Duration = Duration::from_secs(4);
/// Panel widths.
pub const PANEL_MIN: f32 = notare_theme::tokens::size::PANEL_MIN;
/// Panel widths.
pub const PANEL_MAX: f32 = notare_theme::tokens::size::PANEL_MAX;

impl Editor {
    /// The look: chrome, page and density from Preferences and the system.
    pub fn look(&self) -> Look {
        let mode = match self.prefs.theme.as_str() {
            "light" => ChromeMode::Light,
            "dark" => ChromeMode::Dark,
            _ if self.shell.system_dark => ChromeMode::Dark,
            _ => ChromeMode::Light,
        };
        let page = match self.prefs.page.as_str() {
            "dark" => PageTheme::Dark,
            "sepia" => PageTheme::Sepia,
            _ => PageTheme::Light,
        };
        let density = if self.prefs.compact {
            Density::Compact
        } else {
            Density::Regular
        };
        Look::new(mode, page, density)
    }

    /// Shows a notice, or an error, above the status bar.
    pub fn toast(&mut self, text: impl Into<String>, error: bool, undo: bool) {
        self.shell.next_toast += 1;
        let toast = Toast {
            id: self.shell.next_toast,
            text: text.into(),
            error,
            undo,
            until: Instant::now() + TOAST_TIME,
        };
        // One at a time is enough to read; a new one replaces the last.
        self.shell.toasts.retain(|t| t.error && !error);
        self.shell.toasts.push(toast);
    }

    /// The instrument of the staff with the caret or selection, as an index.
    fn current_instrument(&self) -> Option<usize> {
        let score = self.doc.score();
        let staff = self
            .input
            .cursor
            .caret
            .as_ref()
            .map(|c| c.loc.staff.clone())?;
        score
            .instruments
            .iter()
            .position(|i| i.staves.iter().any(|s| s.id == staff))
    }

    /// The staves of the instrument with the caret or selection, when it has
    /// strings.
    fn current_tab_view(&self) -> Option<TabView> {
        TabView::of(&self.doc.score().instruments[self.current_instrument()?])
    }

    /// Whether a command can run now. Commands a later phase adds are shown
    /// but never enabled.
    pub fn can(&self, cmd: Cmd) -> bool {
        if cmd.later().is_some() {
            return false;
        }
        let edit = self.mode == Mode::Edit;
        let section = self.selected_section().is_some();
        let selection = self.input.cursor.selected.is_some() || self.input.cursor.range.is_some();
        match cmd.when() {
            When::Always => true,
            When::Writable => !self.read_only,
            When::Edit => edit,
            When::EditAndSection => edit && section,
            When::EditAndSelection => edit && selection,
            When::Editing => self.editing(),
            When::Selection => self.editing() && selection,
            When::Place => self.editing() && (section || self.input.cursor.caret.is_some()),
            When::Section => self.editing() && section,
            When::Entry => self.editing() && self.block().and_then(|b| b.entry).is_some(),
            When::Own => self.can_by_own_rule(cmd),
        }
    }

    /// The commands with a rule of their own ([`When::Own`]).
    fn can_by_own_rule(&self, cmd: Cmd) -> bool {
        use Cmd::*;
        let edit = self.editing();
        let entry = self.block().and_then(|b| b.entry);
        match cmd {
            // An option of one key map.
            LaptopKeys => keymaps::of(self.input.prefs.profile)
                .options
                .iter()
                .any(|(c, _)| *c == cmd),
            Undo | UndoHistory => self.doc.undo_label().is_some(),
            Redo | RedoHistory => self.doc.redo_label().is_some(),
            RemoveInstrument => edit && self.current_instrument().is_some(),
            InstrumentUp => edit && self.current_instrument().is_some_and(|i| i > 0),
            InstrumentDown => {
                edit && self
                    .current_instrument()
                    .is_some_and(|i| i + 1 < self.doc.score().instruments.len())
            }
            ChordDiagram => {
                edit && !self.diagram_instruments().is_empty() && self.current_chord().is_some()
            }
            TabStaff | TabOnly | ChordDiagrams => edit && self.current_tab_view().is_some(),
            DrumMap => edit && self.input.kit(self.doc.score()).is_some(),
            StringUp | StringDown => {
                edit && self.current_tab_view().is_some() && self.input.cursor.selected.is_some()
            }
            SelectSection => {
                self.input.cursor.caret.is_some() || self.input.cursor.selected.is_some()
            }
            MakeEndings => edit && self.endings_range().is_some(),
            AddCueNotes => edit && self.can_give_cues(),
            Paste | PasteAsCue => {
                edit && self.clipboard.is_some()
                    && (self.input.cursor.range.is_some()
                        || self.input.cursor.selected.is_some()
                        || self.input.cursor.caret.is_some())
            }
            FindNext => !self.shell.find_query.is_empty(),
            // Ways of typing only Dorico has.
            ChordMode | PitchFirst => edit && self.input.prefs.profile.latches(),
            SectionUp => edit && entry.is_some_and(|e| e > 0),
            SectionDown => {
                edit && entry.is_some_and(|e| e + 1 < self.doc.score().arrangement.len())
            }
            MakeIndependent => {
                edit && matches!(
                    self.block().map(|b| &b.kind),
                    Some(BlockKind::LinkedRepeat { .. })
                )
            }
            Shelf => self.mode == Mode::Edit && self.board.shelf_y.is_some(),
            _ => {
                debug_assert!(false, "{cmd:?} has no rule for when it can run");
                false
            }
        }
    }

    /// Whether a toggle command is on.
    pub fn is_on(&self, cmd: Cmd) -> bool {
        use Cmd::*;
        if !cmd.is_toggle() {
            return false;
        }
        let input = &self.input;
        match cmd {
            NoteInput => input.active,
            Insert => input.mode == EntryMode::Insert,
            Keypad => self.prefs.keypad,
            TabStaff => matches!(self.current_tab_view(), Some(TabView::Both | TabView::Tab)),
            TabOnly => self.current_tab_view() == Some(TabView::Tab),
            ChordDiagrams => self
                .current_instrument()
                .is_some_and(|i| self.doc.score().instruments[i].show_chord_diagrams),
            Duration(d) => input.next.duration == duration(d).0,
            Dot => input.next.dots == 1,
            DoubleDot => input.next.dots == 2,
            Grace => input.next.grace == Some(notare_model::Grace::Acciaccatura),
            Appoggiatura => input.next.grace == Some(notare_model::Grace::Appoggiatura),
            StickyTuplets => input.next.sticky_tuplets,
            ReinputPitches => input.reinput,
            ForceDuration => self.doc.force_duration,
            ChordMode => input.dorico.chord_mode,
            PitchFirst => input.dorico.pitch_first,
            Rest => input.dorico.rest_mode,
            Accent | Staccato | Tenuto | Marcato | Staccatissimo | Stress | Unstress => {
                input.active
                    && cmd.action().is_some_and(|a| {
                        matches!(a, notare_engine::input::Action::Articulation(a)
                            if input.next.sticky_articulations.contains(&a))
                    })
            }
            LaptopKeys => input.prefs.laptop,
            ShortLastBars => self.doc.short_last_bars,
            PadLayout(n) => input.layout.key() == n,
            HidePanels => self.shell.hidden_panels.is_some(),
            Natural => input.shows_accidental(self.doc.score(), 0),
            Sharp => input.shows_accidental(self.doc.score(), 1),
            Flat => input.shows_accidental(self.doc.score(), -1),
            Voice(v) => input.cursor.caret.as_ref().map_or(0, |c| c.loc.voice) == usize::from(v),
            KeyMap(p) => input.prefs.profile == p,
            DurationCommits => input.prefs.duration_commits,
            EditMode => self.mode == Mode::Edit,
            PreviewMode => self.mode == Mode::Preview,
            ConcertPitch => !input.prefs.instrument_pitch,
            Panorama => self.mode == Mode::Preview && self.preview.landscape,
            Wrapped => self.mode == Mode::Preview && !self.preview.landscape,
            MultiBarRests => self.preview.multi_bar_rests,
            Device(d) => self.mode == Mode::Preview && self.preview.device == usize::from(d),
            ArrangementPanel => self.prefs.arrangement_panel,
            InspectorPanel => self.prefs.inspector_panel,
            Ribbon => self.prefs.ribbon_collapsed,
            ThemeSystem => !matches!(self.prefs.theme.as_str(), "light" | "dark"),
            ThemeLight => self.prefs.theme == "light",
            ThemeDark => self.prefs.theme == "dark",
            PageWhite => !matches!(self.prefs.page.as_str(), "dark" | "sepia"),
            PageDark => self.prefs.page == "dark",
            PageSepia => self.prefs.page == "sepia",
            Compact => self.prefs.compact,
            _ => {
                debug_assert!(false, "{cmd:?} does not say whether it is on");
                false
            }
        }
    }

    /// Runs a command from the ribbon, a menu, the Keypad or the palette.
    #[expect(clippy::too_many_lines, reason = "from before the limit")]
    pub fn run(&mut self, cmd: Cmd) -> Task<Message> {
        use Cmd::*;
        self.shell.context = None;
        // Anything but looking around or saving closes an open popover.
        if !matches!(cmd, Save | SaveAs | ZoomIn | ZoomOut | Zoom100 | Fit) {
            self.text_entry = None;
        }
        if let Some(why) = cmd.later() {
            self.toast(why, false, false);
            return Task::none();
        }
        if !self.can(cmd) {
            return Task::none();
        }
        if let Some(action) = cmd.action() {
            return self.act(action);
        }
        let message = match cmd {
            Start => {
                self.shell.start = true;
                return Task::none();
            }
            New(t) => Message::File(FileMessage::New(t)),
            Open => Message::File(FileMessage::Open),
            Save => Message::File(FileMessage::Save),
            SaveAs => Message::File(FileMessage::SaveAs),
            ScoreInfo => {
                self.prefs.arrangement_panel = true;
                self.panel = Panel::Score;
                return Task::none();
            }
            Preferences => {
                self.shell.preferences = true;
                return Task::none();
            }
            Quit => return iced::exit(),
            Undo => Message::Input(InputMessage::Undo),
            Redo => Message::Input(InputMessage::Redo),
            SelectSection => {
                let section = self
                    .input
                    .cursor
                    .caret
                    .as_ref()
                    .map(|c| c.loc.section.clone())
                    .or_else(|| self.input.cursor.selected.as_ref().map(|s| s.0.clone()));
                if let Some(b) = section.and_then(|s| self.board.block_of_section(&s)) {
                    self.input.stop();
                    self.input.cursor.selected = None;
                    return self.update(Message::Section(SectionMessage::SelectBlock(b)));
                }
                return Task::none();
            }
            SelectNone => {
                self.input.stop();
                self.input.cursor.deselect();
                return Task::none();
            }
            SelectAll => {
                self.select_all();
                return Task::none();
            }
            Find => return self.open_find(false),
            GoToBar => return self.open_find(true),
            MakeEndings => return self.open_endings_prompt(),
            FindNext => {
                self.find_next();
                return Task::none();
            }
            UndoHistory | RedoHistory => {
                self.open_history(cmd == RedoHistory);
                return Task::none();
            }
            LaptopKeys => {
                self.prefs.laptop_keys = !self.prefs.laptop_keys;
                self.input.prefs.laptop = self.prefs.laptop_keys;
                self.save_prefs();
                return Task::none();
            }
            DurationCommits => {
                self.prefs.duration_commits = !self.prefs.duration_commits;
                self.input.prefs.duration_commits = self.prefs.duration_commits;
                self.save_prefs();
                return Task::none();
            }
            ShortLastBars => {
                self.prefs.short_last_bars = !self.prefs.short_last_bars;
                self.doc.short_last_bars = self.prefs.short_last_bars;
                self.save_prefs();
                return Task::none();
            }
            HidePanels => {
                let prefs = &mut self.prefs;
                match self.shell.hidden_panels.take() {
                    Some((a, i, k)) => {
                        (prefs.arrangement_panel, prefs.inspector_panel, prefs.keypad) = (a, i, k);
                    }
                    None => {
                        self.shell.hidden_panels =
                            Some((prefs.arrangement_panel, prefs.inspector_panel, prefs.keypad));
                        (prefs.arrangement_panel, prefs.inspector_panel, prefs.keypad) =
                            (false, false, false);
                    }
                }
                self.save_prefs();
                return Task::none();
            }
            Zoom100 => {
                let anchor = Vector::new(self.size.width / 2.0, self.size.height / 2.0);
                let k = 1.0 / self.camera.zoom;
                self.camera.zoom = 1.0;
                self.camera.offset = (self.camera.offset + anchor) * k - anchor;
                return Task::none();
            }
            Palette | Shortcuts => {
                self.shell.palette = Some(crate::shell::Palette::default());
                return iced::widget::operation::focus(crate::overlays::PALETTE_INPUT);
            }
            AddInstrument => {
                return self.effect(notare_engine::input::Effect::Gallery(Gallery::Instruments));
            }
            ChangeInstrument => {
                let effect = self.input.instrument_changes(self.doc.score());
                return self.effect(effect);
            }
            RemoveInstrument => {
                let Some(i) = self.current_instrument() else {
                    return Task::none();
                };
                let inst = &self.doc.score().instruments[i];
                let (id, name) = (inst.id.clone(), inst.name.clone());
                let task = self.update(Message::Score(ScoreMessage::RemoveInstrument(id)));
                self.toast(format!("Removed {name}"), false, true);
                return task;
            }
            InstrumentUp | InstrumentDown => {
                let Some(from) = self.current_instrument() else {
                    return Task::none();
                };
                let to = if cmd == InstrumentUp {
                    from - 1
                } else {
                    from + 1
                };
                self.apply(Command::MoveInstrument { from, to });
                return Task::none();
            }
            TabStaff | TabOnly => {
                let Some(i) = self.current_instrument() else {
                    return Task::none();
                };
                let view = match (cmd, self.is_on(cmd)) {
                    (TabStaff, true) => TabView::Notation,
                    (TabOnly, false) => TabView::Tab,
                    _ => TabView::Both,
                };
                let id = self.doc.score().instruments[i].id.clone();
                Message::Score(ScoreMessage::Staves(id, view))
            }
            DrumMap => Message::Drums(DrumMessage::Edit),
            AddCueNotes => Message::Cues(CueMessage::Open),
            PasteAsCue => return self.paste_as_cue(),
            ChordDiagram => Message::Diagram(DiagramMessage::Edit),
            ChordDiagrams => {
                let Some(i) = self.current_instrument() else {
                    return Task::none();
                };
                let id = self.doc.score().instruments[i].id.clone();
                Message::Score(ScoreMessage::Diagrams(id, !self.is_on(cmd)))
            }
            NoteInput => Message::Input(InputMessage::Toggle),
            Insert => Message::Input(InputMessage::InsertMode(!self.is_on(Insert))),
            Keypad => {
                self.prefs.keypad = !self.prefs.keypad;
                self.save_prefs();
                return Task::none();
            }
            Voice(v) => Message::Input(InputMessage::Voice(usize::from(v))),
            KeyMap(p) => Message::Input(InputMessage::Profile(p)),
            RenameSection => {
                self.prefs.inspector_panel = true;
                self.status = format!("Set the {} in the Inspector", cmd.name().to_lowercase());
                return Task::none();
            }
            NewSection => Message::Section(SectionMessage::Add),
            LinkedRepeat => Message::Section(SectionMessage::Entry(EntryAction::LinkedRepeat)),
            Duplicate => Message::Section(SectionMessage::Entry(EntryAction::Duplicate)),
            MakeIndependent => {
                Message::Section(SectionMessage::Entry(EntryAction::MakeIndependent))
            }
            AlternateEnding => Message::Section(SectionMessage::Entry(EntryAction::AddEnding)),
            SectionUp => Message::Section(SectionMessage::Entry(EntryAction::Up)),
            SectionDown => Message::Section(SectionMessage::Entry(EntryAction::Down)),
            DeleteSection => {
                let name = self.block().map(|b| b.title.clone()).unwrap_or_default();
                let before = self.doc.revision();
                let task =
                    self.update(Message::Section(SectionMessage::Entry(EntryAction::Delete)));
                if self.doc.revision() != before {
                    self.toast(format!("Deleted {name}"), false, true);
                }
                return task;
            }
            TransposeUp => Message::Section(SectionMessage::Transpose(1)),
            TransposeDown => Message::Section(SectionMessage::Transpose(-1)),
            Collapse => Message::Section(SectionMessage::ToggleCollapsed),
            Shelf => {
                if let Some(y) = self.board.shelf_y {
                    let (_, sy) = self.camera.to_screen(0.0, y);
                    self.camera.offset.y += sy - 12.0;
                }
                return Task::none();
            }
            EditMode => Message::Mode(Mode::Edit),
            PreviewMode => Message::Mode(Mode::Preview),
            ConcertPitch => Message::Input(InputMessage::InstrumentPitch(
                !self.input.prefs.instrument_pitch,
            )),
            ZoomIn => Message::Zoom(ZoomMessage::By(1.25)),
            ZoomOut => Message::Zoom(ZoomMessage::By(0.8)),
            Fit => Message::Zoom(ZoomMessage::FitSection),
            Panorama | Wrapped | Device(_) | MultiBarRests => {
                if self.mode != Mode::Preview {
                    let _ = self.update(Message::Mode(Mode::Preview));
                }
                match cmd {
                    Panorama => Message::Preview(PreviewMessage::Landscape(true)),
                    Wrapped => Message::Preview(PreviewMessage::Landscape(false)),
                    Device(d) => Message::Preview(PreviewMessage::Device(usize::from(d))),
                    _ => Message::Preview(PreviewMessage::MultiBarRests(
                        !self.preview.multi_bar_rests,
                    )),
                }
            }
            ArrangementPanel | InspectorPanel | Ribbon | Compact => {
                let flag = match cmd {
                    ArrangementPanel => &mut self.prefs.arrangement_panel,
                    InspectorPanel => &mut self.prefs.inspector_panel,
                    Ribbon => &mut self.prefs.ribbon_collapsed,
                    _ => &mut self.prefs.compact,
                };
                *flag = !*flag;
                self.save_prefs();
                return Task::none();
            }
            ThemeSystem | ThemeLight | ThemeDark => {
                self.prefs.theme = match cmd {
                    ThemeLight => "light",
                    ThemeDark => "dark",
                    _ => "system",
                }
                .into();
                self.save_prefs();
                return Task::none();
            }
            PageWhite | PageDark | PageSepia => {
                self.prefs.page = match cmd {
                    PageDark => "dark",
                    PageSepia => "sepia",
                    _ => "white",
                }
                .into();
                self.save_prefs();
                return Task::none();
            }
            ReportBug => {
                open_url("https://github.com/Notare-Software/notare/issues/new");
                return Task::none();
            }
            About => Message::Overlay(OverlayMessage::About(true)),
            Copy | Cut => {
                self.copy_selection(cmd == Cut);
                return Task::none();
            }
            Paste => {
                self.paste();
                return Task::none();
            }
            Import | Export | PasteLinked | TextStyles | Play | Rewind | Mixer | MidiInput => {
                return Task::none();
            }
            // Run as actions above.
            Duration(_) | Dot | DoubleDot | Rest | BarRest | Natural | Sharp | Flat
            | HalfStepUp | HalfStepDown | Respell | Tie | Grace | Appoggiatura | Triplet
            | Tuplet(_) | StickyTuplets | Accent | Staccato | Tenuto | Marcato | Staccatissimo
            | Fermata | BreathMark | Caesura | Lyrics | ChordSymbol | Expression | Dynamic
            | Technique | RehearsalMark | Slur | Hairpin | Diminuendo | Lines | Clef | Repeat
            | Flip | SwapVoices | MoveStaffUp | MoveStaffDown | StringUp | StringDown | AddBar
            | InsertBar | DeleteBars | PadLayout(_) | NextPadLayout | ReinputPitches
            | ForceDuration | ChordMode | PitchFirst | KeySignature | TimeSignature | Tempo
            | Barline | Ornaments | Holds | StaffText | SystemText | Cue | NoteTools
            | TupletRatio | FlipTie | AutomaticTie | LetRing | Noteheads | GhostNote | NoStem
            | Beam(_) | Stress | Unstress | Scoop | Plop | Fall | Doit | MoreArticulations
            | Tremolo(_) | TremoloWithNext | BuzzRoll | Tremolos | Arpeggio(_) | Fingering
            | IrregularBar => {
                debug_assert!(false, "{cmd:?} has no action in the command table");
                return Task::none();
            }
        };
        self.update(message)
    }

    /// The commands a right-click offers for what is under the pointer.
    pub fn context_commands(&self, on_header: bool, on_event: bool) -> Vec<Option<Cmd>> {
        use Cmd::*;
        if self.mode == Mode::Preview {
            return vec![Some(EditMode), None, Some(Panorama), Some(Wrapped)];
        }
        if on_header {
            let mut items = vec![
                Some(RenameSection),
                Some(LinkedRepeat),
                Some(Duplicate),
                Some(AlternateEnding),
            ];
            if self.can(MakeIndependent) {
                items.push(Some(MakeIndependent));
            }
            items.extend([
                None,
                Some(TransposeUp),
                Some(TransposeDown),
                Some(Collapse),
                None,
                Some(DeleteSection),
            ]);
            return items;
        }
        // A right-click selects the Chord Symbol under it.
        if self.selected_mark.is_some() && self.can(ChordDiagram) {
            return vec![Some(ChordDiagram)];
        }
        let endings = self.can(MakeEndings).then_some(MakeEndings);
        if endings.is_some() {
            return vec![
                endings,
                None,
                Some(Copy),
                Some(Cut),
                Some(Paste),
                None,
                Some(DeleteBars),
            ];
        }
        if on_event {
            let mut items = vec![
                Some(Voice(0)),
                Some(Voice(1)),
                Some(Voice(2)),
                Some(Voice(3)),
                None,
                Some(Tie),
                Some(Accent),
                Some(Staccato),
                Some(MoreArticulations),
                Some(Noteheads),
                None,
                Some(Lyrics),
                Some(ChordSymbol),
                Some(Expression),
            ];
            // During note input a right-click selects nothing, so this would
            // delete the caret's bar, not the one under the pointer.
            if !self.input.active {
                items.extend([None, Some(DeleteBars)]);
            }
            return items;
        }
        if self.input.cursor.range.is_some() {
            return vec![
                Some(Cut),
                Some(Copy),
                Some(Paste),
                None,
                Some(InsertBar),
                Some(DeleteBars),
                None,
                Some(NewSection),
                Some(Duplicate),
                Some(DeleteSection),
                None,
                Some(Fit),
            ];
        }
        vec![
            Some(Paste),
            None,
            Some(NewSection),
            Some(Duplicate),
            Some(DeleteSection),
            None,
            Some(Fit),
            Some(ZoomIn),
            Some(ZoomOut),
        ]
    }
}

/// Opens a web page in the system browser.
pub fn open_url(url: &str) {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(url).spawn();
}
