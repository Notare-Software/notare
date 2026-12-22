//! The window's chrome state (ribbon, panels, Keypad, Command palette,
//! toasts, dialogs) and how a [`Cmd`] runs.
//!
//! Every command sends the messages the window already had, or applies the
//! engine command the old toolbar applied, so nothing about editing changed;
//! only how it is reached.

use std::time::{Duration, Instant};

use iced::{Point, Task, Vector};
use notare_engine::edit::{Command, EntryMode};
use notare_engine::input::{
    Gallery, KeyCode, KeyPress, Mods, PadKey, PadLayout as Layout, Profile,
};
use notare_theme::{Mode as ChromeMode, PageTheme};

use crate::app::{Editor, EntryAction, Message, Mode, Panel};
use crate::board::BlockKind;
use crate::commands::{Cmd, duration};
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
    /// Clefs, lines, keys, time signatures or instruments.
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
    /// A tuplet's ratio, rather than Find.
    pub tuplet: bool,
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

/// The Sibelius note input key a command runs, and the Keypad layout it
/// is on. These commands run as that key in every profile.
fn sibelius_key(cmd: Cmd) -> Option<(KeyPress, Option<Layout>)> {
    use Cmd::*;
    let k = |code: KeyCode, shift: bool, command: bool, alt: bool| {
        KeyPress::with(
            code,
            Mods {
                shift,
                command,
                alt,
            },
        )
    };
    let plain = |code| k(code, false, false, false);
    let pad = |d: u8, l: Layout| Some((plain(KeyCode::Pad(PadKey::Digit(d))), Some(l)));
    match cmd {
        Repeat => Some((plain(KeyCode::Letter('r')), None)),
        Respell => Some((plain(KeyCode::Enter), None)),
        Flip => Some((plain(KeyCode::Letter('x')), None)),
        SwapVoices => Some((k(KeyCode::Letter('v'), true, false, false), None)),
        MoveStaffUp => Some((k(KeyCode::Up, true, true, false), None)),
        MoveStaffDown => Some((k(KeyCode::Down, true, true, false), None)),
        Tuplet(n) => Some((k(KeyCode::Digit(n), false, true, false), None)),
        StickyTuplets => Some((k(KeyCode::Letter('k'), true, false, true), None)),
        Slur => Some((plain(KeyCode::Letter('s')), None)),
        Hairpin => Some((plain(KeyCode::Letter('h')), None)),
        Diminuendo => Some((k(KeyCode::Letter('h'), true, false, false), None)),
        Lines => Some((plain(KeyCode::Letter('l')), None)),
        Clef => Some((plain(KeyCode::Letter('q')), None)),
        AddBar => Some((k(KeyCode::Letter('b'), false, true, false), None)),
        InsertBar => Some((k(KeyCode::Letter('b'), true, true, false), None)),
        DeleteBars => Some((k(KeyCode::Backspace, false, true, false), None)),
        PadLayout(n) => Some((plain(KeyCode::F(n)), None)),
        NextPadLayout => Some((plain(KeyCode::Pad(PadKey::Plus)), None)),
        Duration(6) => pad(1, Layout::More),
        Duration(7) => pad(6, Layout::More),
        BarRest => pad(0, Layout::More),
        Appoggiatura => pad(8, Layout::More),
        DoubleDot => Some((plain(KeyCode::Pad(PadKey::Dot)), Some(Layout::More))),
        Marcato => pad(5, Layout::Articulations),
        Staccatissimo => pad(8, Layout::Articulations),
        Fermata => pad(6, Layout::Articulations),
        BreathMark => pad(1, Layout::Articulations),
        Caesura => pad(2, Layout::Articulations),
        _ => None,
    }
}

fn command_key(code: KeyCode) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            command: true,
            ..Default::default()
        },
    )
}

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

    /// The key a Keypad button stands for in the current key map.
    pub fn pad_key(&self, cmd: Cmd) -> Option<KeyPress> {
        let sib = self.input.profile == Profile::Sibelius;
        let code = match cmd {
            Cmd::Duration(d) => {
                return Some(self.duration_key(duration(d).0));
            }
            Cmd::Rest if sib => KeyCode::Pad(PadKey::Digit(0)),
            Cmd::Rest => KeyCode::Tab,
            Cmd::Dot if sib => KeyCode::Pad(PadKey::Dot),
            Cmd::Dot => KeyCode::Symbol('.'),
            Cmd::Tie if sib => KeyCode::Pad(PadKey::Enter),
            Cmd::Tie => KeyCode::Letter('t'),
            Cmd::Natural if sib => KeyCode::Pad(PadKey::Digit(7)),
            Cmd::Natural => KeyCode::Letter('n'),
            Cmd::Sharp if sib => KeyCode::Pad(PadKey::Digit(8)),
            Cmd::Sharp => return Some(self.accidental_key('=')),
            Cmd::Flat if sib => KeyCode::Pad(PadKey::Digit(9)),
            Cmd::Flat => return Some(self.accidental_key('-')),
            Cmd::Triplet if sib => return Some(command_key(KeyCode::Digit(3))),
            Cmd::Triplet => KeyCode::Digit(9),
            Cmd::Accent if sib => KeyCode::Pad(PadKey::Slash),
            Cmd::Staccato if sib => KeyCode::Pad(PadKey::Star),
            Cmd::Tenuto if sib => KeyCode::Pad(PadKey::Minus),
            Cmd::Grace if sib => KeyCode::Symbol(';'),
            Cmd::Grace => return Some(command_key(KeyCode::Letter('g'))),
            Cmd::Lyrics => return Some(command_key(KeyCode::Letter('l'))),
            Cmd::ChordSymbol => return Some(command_key(KeyCode::Letter('k'))),
            Cmd::Expression | Cmd::Dynamic => return Some(command_key(KeyCode::Letter('e'))),
            Cmd::Technique => return Some(command_key(KeyCode::Letter('t'))),
            Cmd::RehearsalMark => return Some(command_key(KeyCode::Letter('r'))),
            _ => return None,
        };
        Some(KeyPress::plain(code))
    }

    /// Finale's sharp (`=`) or flat (`-`) key; the Laptop Set adds Alt.
    fn accidental_key(&self, symbol: char) -> KeyPress {
        KeyPress::with(
            KeyCode::Symbol(symbol),
            Mods {
                alt: self.input.profile == Profile::FinaleLaptop,
                ..Default::default()
            },
        )
    }

    /// The instrument of the staff with the caret or selection, as an index.
    fn current_instrument(&self) -> Option<usize> {
        let score = self.doc.score();
        let staff = self.input.caret.as_ref().map(|c| c.loc.staff.clone())?;
        score
            .instruments
            .iter()
            .position(|i| i.staves.iter().any(|s| s.id == staff))
    }

    /// Whether a command can run now. Commands a later phase adds are shown
    /// but never enabled.
    pub fn can(&self, cmd: Cmd) -> bool {
        use Cmd::*;
        if cmd.later().is_some() {
            return false;
        }
        let edit = self.mode == Mode::Edit && !self.read_only;
        let entry = self.block().and_then(|b| b.entry).is_some();
        let section = self.selected_section().is_some();
        match cmd {
            Save | SaveAs => !self.read_only,
            // Finale has its own key sets.
            LaptopKeys => !self.input.profile.is_finale(),
            Undo => self.doc.undo_label().is_some(),
            Redo => self.doc.redo_label().is_some(),
            RemoveInstrument => edit && self.current_instrument().is_some(),
            InstrumentUp => edit && self.current_instrument().is_some_and(|i| i > 0),
            InstrumentDown => {
                edit && self
                    .current_instrument()
                    .is_some_and(|i| i + 1 < self.doc.score().instruments.len())
            }
            SelectSection => self.input.caret.is_some() || self.input.selected.is_some(),
            MakeEndings => edit && self.endings_range().is_some(),
            Copy => {
                self.mode == Mode::Edit
                    && (self.input.selected.is_some() || self.input.range.is_some())
            }
            Cut => edit && (self.input.selected.is_some() || self.input.range.is_some()),
            Paste => {
                edit && self.clipboard.is_some()
                    && (self.input.range.is_some()
                        || self.input.selected.is_some()
                        || self.input.caret.is_some())
            }
            SelectAll => self.mode == Mode::Edit && section,
            UndoHistory => self.doc.undo_label().is_some(),
            RedoHistory => self.doc.redo_label().is_some(),
            FindNext => !self.shell.find_query.is_empty(),
            GoToBar => self.mode == Mode::Edit && section,
            Repeat | Respell | Flip | SwapVoices | MoveStaffUp | MoveStaffDown | DeleteBars
            | HalfStepUp | HalfStepDown => {
                edit && (self.input.selected.is_some() || self.input.range.is_some())
            }
            Slur | Hairpin | Diminuendo | Lines => {
                edit && (self.input.selected.is_some() || self.input.range.is_some())
            }
            AddBar | InsertBar | Clef => edit && (section || self.input.caret.is_some()),
            Duration(_) | DoubleDot | BarRest | Appoggiatura | Tuplet(_) | StickyTuplets
            | ReinputPitches | Marcato | Staccatissimo | Fermata | BreathMark | Caesura
            | PadLayout(_) | NextPadLayout => edit,
            NoteInput | Insert | Dot | Rest | Natural | Sharp | Flat | Voice(_) | Triplet
            | Grace | Tie | Accent | Staccato | Tenuto | Dynamic | Lyrics | ChordSymbol
            | Expression | Technique | RehearsalMark => edit,
            Keypad => self.mode == Mode::Edit,
            AddInstrument | NewSection => edit,
            KeySignature | TimeSignature => edit && (section || self.input.caret.is_some()),
            Tempo | RenameSection | Collapse => edit && section,
            LinkedRepeat | Duplicate | AlternateEnding | DeleteSection => edit && entry,
            SectionUp => edit && self.block().and_then(|b| b.entry).is_some_and(|e| e > 0),
            SectionDown => {
                edit && self
                    .block()
                    .and_then(|b| b.entry)
                    .is_some_and(|e| e + 1 < self.doc.score().arrangement.len())
            }
            MakeIndependent => {
                edit && matches!(
                    self.block().map(|b| &b.kind),
                    Some(BlockKind::LinkedRepeat { .. })
                )
            }
            TransposeUp | TransposeDown => edit && section,
            Shelf => self.mode == Mode::Edit && self.board.shelf_y.is_some(),
            ZoomIn | ZoomOut | Fit | Zoom100 => self.mode == Mode::Edit,
            _ => true,
        }
    }

    /// Whether a toggle command is on.
    pub fn is_on(&self, cmd: Cmd) -> bool {
        use Cmd::*;
        let input = &self.input;
        match cmd {
            NoteInput => input.active,
            Insert => input.mode == EntryMode::Insert,
            Keypad => self.prefs.keypad,
            Duration(d) => input.duration == duration(d).0,
            Dot => input.dots == 1,
            DoubleDot => input.dots == 2,
            Grace => input.grace == Some(notare_model::Grace::Acciaccatura),
            Appoggiatura => input.grace == Some(notare_model::Grace::Appoggiatura),
            StickyTuplets => input.sticky_tuplets,
            ReinputPitches => input.reinput,
            LaptopKeys => input.laptop,
            ShortLastBars => self.doc.short_last_bars,
            PadLayout(n) => input.layout.key() == n,
            HidePanels => self.shell.hidden_panels.is_some(),
            Natural => input.accidental == Some(0),
            Sharp => input.accidental == Some(1),
            Flat => input.accidental == Some(-1),
            Voice(v) => input.caret.as_ref().map_or(0, |c| c.loc.voice) == usize::from(v),
            Sibelius => input.profile == Profile::Sibelius,
            Finale => input.profile == Profile::FinaleSimple,
            FinaleLaptop => input.profile == Profile::FinaleLaptop,
            DurationCommits => input.duration_commits,
            EditMode => self.mode == Mode::Edit,
            PreviewMode => self.mode == Mode::Preview,
            ConcertPitch => !input.instrument_pitch,
            Panorama => self.mode == Mode::Preview && self.preview.landscape,
            Wrapped => self.mode == Mode::Preview && !self.preview.landscape,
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
            _ => false,
        }
    }

    /// Runs a command from the ribbon, a menu, the Keypad or the palette.
    pub fn run(&mut self, cmd: Cmd) -> Task<Message> {
        use Cmd::*;
        self.shell.context = None;
        if let Some(why) = cmd.later() {
            self.toast(why, false, false);
            return Task::none();
        }
        if !self.can(cmd) {
            return Task::none();
        }
        if let Duration(d) = cmd
            && (d == 8 || self.input.profile.is_finale())
        {
            let bar = KeyPress::plain(KeyCode::Pad(PadKey::Digit(4)));
            if self.mode == Mode::Preview || self.blocked(bar) {
                return Task::none();
            }
            let effect = self.input.choose_duration(&mut self.doc, duration(d).0);
            return self.effect(effect);
        }
        if let Some((key, layout)) = sibelius_key(cmd) {
            return self.engine_key(key, layout);
        }
        let message = match cmd {
            Start => {
                self.shell.start = true;
                return Task::none();
            }
            New(t) => Message::New(t),
            Open => Message::Open,
            Save => Message::Save,
            SaveAs => Message::SaveAs,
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
            Undo => Message::Undo,
            Redo => Message::Redo,
            SelectSection => {
                let section = self
                    .input
                    .caret
                    .as_ref()
                    .map(|c| c.loc.section.clone())
                    .or_else(|| self.input.selected.as_ref().map(|s| s.0.clone()));
                if let Some(b) = section.and_then(|s| self.board.block_of_section(&s)) {
                    self.input.stop();
                    self.input.selected = None;
                    return self.update(Message::SelectBlock(b));
                }
                return Task::none();
            }
            SelectNone => {
                self.input.stop();
                self.input.selected = None;
                self.input.range = None;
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
            ReinputPitches => {
                self.input.reinput = !self.input.reinput;
                if self.input.reinput && !self.input.active {
                    return self.update(Message::ToggleInput);
                }
                return Task::none();
            }
            LaptopKeys => {
                self.prefs.laptop_keys = !self.prefs.laptop_keys;
                self.input.laptop = self.prefs.laptop_keys;
                self.save_prefs();
                return Task::none();
            }
            DurationCommits => {
                self.prefs.duration_commits = !self.prefs.duration_commits;
                self.input.duration_commits = self.prefs.duration_commits;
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
            AddInstrument | KeySignature | TimeSignature => {
                let g = match cmd {
                    AddInstrument => Gallery::Instruments,
                    KeySignature => Gallery::Keys,
                    _ => Gallery::Times,
                };
                return self.effect(notare_engine::input::Effect::Gallery(g));
            }
            RemoveInstrument => {
                let Some(i) = self.current_instrument() else {
                    return Task::none();
                };
                let inst = &self.doc.score().instruments[i];
                let (id, name) = (inst.id.clone(), inst.name.clone());
                let task = self.update(Message::RemoveInstrument(id));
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
            NoteInput => Message::ToggleInput,
            Insert => Message::InsertMode(!self.is_on(Insert)),
            Keypad => {
                self.prefs.keypad = !self.prefs.keypad;
                self.save_prefs();
                return Task::none();
            }
            Voice(v) => Message::Voice(usize::from(v)),
            Sibelius => Message::Profile(Profile::Sibelius),
            Finale => Message::Profile(Profile::FinaleSimple),
            FinaleLaptop => Message::Profile(Profile::FinaleLaptop),
            Accent | Staccato | Tenuto if self.input.profile.is_finale() => {
                // Finale's articulation keys come in twos; apply it directly.
                let Some((section, event)) = self.input.selected.clone() else {
                    self.status = "Select a note first".into();
                    return Task::none();
                };
                let articulation = cmd.articulation().expect("an articulation");
                if self
                    .apply(Command::ToggleArticulation {
                        section,
                        event,
                        articulation,
                    })
                    .is_some()
                {
                    self.refresh_board();
                }
                return Task::none();
            }
            HalfStepUp | HalfStepDown => {
                // Shift+Page Up and Down in the Sibelius map.
                let code = if cmd == HalfStepUp {
                    KeyCode::PageUp
                } else {
                    KeyCode::PageDown
                };
                let shift = Mods {
                    shift: true,
                    ..Default::default()
                };
                return self.engine_key(KeyPress::with(code, shift), None);
            }
            Duration(_) | Dot | Rest | Natural | Sharp | Flat | Triplet | Grace | Tie | Accent
            | Staccato | Tenuto | Dynamic | Lyrics | ChordSymbol | Expression | Technique
            | RehearsalMark => match self.pad_key(cmd) {
                Some(key) => Message::Keypad(key),
                None => return Task::none(),
            },
            Tempo | RenameSection => {
                self.prefs.inspector_panel = true;
                self.status = format!("Set the {} in the Inspector", cmd.name().to_lowercase());
                return Task::none();
            }
            NewSection => Message::AddSection,
            LinkedRepeat => Message::Entry(EntryAction::LinkedRepeat),
            Duplicate => Message::Entry(EntryAction::Duplicate),
            MakeIndependent => Message::Entry(EntryAction::MakeIndependent),
            AlternateEnding => Message::Entry(EntryAction::AddEnding),
            SectionUp => Message::Entry(EntryAction::Up),
            SectionDown => Message::Entry(EntryAction::Down),
            DeleteSection => {
                let name = self.block().map(|b| b.title.clone()).unwrap_or_default();
                let before = self.doc.revision();
                let task = self.update(Message::Entry(EntryAction::Delete));
                if self.doc.revision() != before {
                    self.toast(format!("Deleted {name}"), false, true);
                }
                return task;
            }
            TransposeUp => Message::TransposeSection(1),
            TransposeDown => Message::TransposeSection(-1),
            Collapse => Message::ToggleCollapsed,
            Shelf => {
                if let Some(y) = self.board.shelf_y {
                    let (_, sy) = self.camera.to_screen(0.0, y);
                    self.camera.offset.y += sy - 12.0;
                }
                return Task::none();
            }
            EditMode => Message::Mode(Mode::Edit),
            PreviewMode => Message::Mode(Mode::Preview),
            ConcertPitch => Message::InstrumentPitch(!self.input.instrument_pitch),
            ZoomIn => Message::Zoom(1.25),
            ZoomOut => Message::Zoom(0.8),
            Fit => Message::FitSection,
            Panorama | Wrapped | Device(_) => {
                if self.mode != Mode::Preview {
                    let _ = self.update(Message::Mode(Mode::Preview));
                }
                match cmd {
                    Panorama => Message::PreviewLandscape(true),
                    Wrapped => Message::PreviewLandscape(false),
                    Device(d) => Message::PreviewDevice(usize::from(d)),
                    _ => unreachable!(),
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
            About => Message::About(true),
            Copy | Cut => {
                self.copy_selection(cmd == Cut);
                return Task::none();
            }
            Paste => {
                self.paste();
                return Task::none();
            }
            Import | Export | PasteLinked | Barline | TextStyles | Play | Rewind | Mixer
            | MidiInput => return Task::none(),
            // Run as Sibelius keys above.
            Repeat | Respell | Flip | SwapVoices | MoveStaffUp | MoveStaffDown | Tuplet(_)
            | StickyTuplets | Appoggiatura | DoubleDot | BarRest | Marcato | Staccatissimo
            | Fermata | BreathMark | Caesura | PadLayout(_) | NextPadLayout | Slur | Hairpin
            | Diminuendo | Lines | Clef | AddBar | InsertBar | DeleteBars => return Task::none(),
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
            return vec![
                Some(Voice(0)),
                Some(Voice(1)),
                Some(Voice(2)),
                Some(Voice(3)),
                None,
                Some(Tie),
                Some(Accent),
                Some(Staccato),
                None,
                Some(Lyrics),
                Some(ChordSymbol),
                Some(Expression),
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

#[cfg(test)]
mod tests {
    use super::*;
    use notare_engine::input::TextRequest;

    #[test]
    fn text_requests_reach_the_engine_keys() {
        // The ribbon's text buttons press the shortcuts the engine binds.
        let ed = crate::gate::test_editor();
        for (cmd, kind) in [
            (Cmd::Lyrics, TextRequest::Lyric),
            (Cmd::ChordSymbol, TextRequest::ChordSymbol),
            (Cmd::Expression, TextRequest::Expression),
            (Cmd::Technique, TextRequest::Technique),
            (Cmd::RehearsalMark, TextRequest::RehearsalMark),
        ] {
            let key = ed.pad_key(cmd).expect("bound");
            assert!(key.mods.command, "{cmd:?} → {kind:?}");
        }
    }
}
