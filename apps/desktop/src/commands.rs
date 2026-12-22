//! Every command the window offers, in one table. The ribbon, the menus, the
//! context menus, the Keypad and the Command palette all read their names,
//! icons and shortcuts from here, so a tooltip always shows the shortcut that
//! is really bound in the chosen keyboard profile.
//!
//! Running a command sends the same messages the window sent before the
//! ribbon existed; no editing command changed (see [`crate::app::Editor::run`]).

use notare_engine::input::{KeyCode, KeyPress, Mods, PadKey, Profile};
use notare_engine::templates::Template;
use notare_model::{Articulation, Fraction};

use crate::icons::{Glyph, Icon};

/// A command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    // ---- File
    /// The Start page: new score from a template, open, recent files.
    Start,
    /// A new score from a template.
    New(Template),
    /// Open a file.
    Open,
    /// Save.
    Save,
    /// Save under a new name.
    SaveAs,
    /// Import MusicXML (Phase 3).
    Import,
    /// Export MusicXML or MIDI (Phase 3).
    Export,
    /// Title, composer and the rest, in the Score panel.
    ScoreInfo,
    /// Preferences.
    Preferences,
    /// Quit.
    Quit,

    // ---- Edit
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Cut the selected notes or bars.
    Cut,
    /// Copy the selected notes or bars.
    Copy,
    /// Paste at the selection or the caret.
    Paste,
    /// Paste as a linked repeat (Phase 3).
    PasteLinked,
    /// Select the section the caret or selection is in.
    SelectSection,
    /// Select every staff of the section, as a passage.
    SelectAll,
    /// The Find bar.
    Find,
    /// The next match of the Find bar's text.
    FindNext,
    /// Go to a bar of the selected section.
    GoToBar,
    /// The list of edits Undo can take back.
    UndoHistory,
    /// The list of edits Redo can apply again.
    RedoHistory,
    /// Clear the selection and stop note input.
    SelectNone,
    /// The Command palette.
    Palette,

    // ---- Instruments
    /// Add an instrument (pick it in the ribbon or the Score panel).
    AddInstrument,
    /// Remove the selected staff's instrument.
    RemoveInstrument,
    /// Move the selected staff's instrument up.
    InstrumentUp,
    /// Move the selected staff's instrument down.
    InstrumentDown,

    // ---- Note input
    /// Start or stop note input.
    NoteInput,
    /// Insert (on) or Overwrite (off).
    Insert,
    /// Show or hide the Keypad.
    Keypad,
    /// A duration: 0 whole, 1 half, 2 quarter, 3 eighth, 4 16th, 5 32nd,
    /// 6 64th, 7 breve, 8 128th.
    Duration(u8),
    /// Dot the duration.
    Dot,
    /// Double-dot the duration.
    DoubleDot,
    /// A rest.
    Rest,
    /// A rest filling the bar.
    BarRest,
    /// Natural.
    Natural,
    /// Sharp.
    Sharp,
    /// Flat.
    Flat,
    /// Raise the selected note a half step.
    HalfStepUp,
    /// Lower the selected note a half step.
    HalfStepDown,
    /// Voice 1 to 4 (0 to 3).
    Voice(u8),
    /// Triplet.
    Triplet,
    /// Another tuplet: 2 and 4 to 9 notes.
    Tuplet(u8),
    /// Sticky tuplets: each tuplet starts the next.
    StickyTuplets,
    /// Grace note (acciaccatura) before the selected note, or grace note entry.
    Grace,
    /// Unslashed grace note (appoggiatura).
    Appoggiatura,
    /// Repeat the selection after itself.
    Repeat,
    /// Respell the selected note enharmonically.
    Respell,
    /// Retype pitches over the existing rhythm.
    ReinputPitches,
    /// Flip stems and lines.
    Flip,
    /// Swap voices 1 and 2.
    SwapVoices,
    /// Move the selection to the staff above.
    MoveStaffUp,
    /// Move the selection to the staff below.
    MoveStaffDown,
    /// A Keypad layout: 7, 8 or 10 (its function key).
    PadLayout(u8),
    /// The next Keypad layout (keypad +).
    NextPadLayout,
    /// The laptop key set (number row as the Keypad).
    LaptopKeys,
    /// Let a section end in a short bar instead of filling it with rests.
    ShortLastBars,
    /// Tie.
    Tie,
    /// Sibelius keyboard profile.
    Sibelius,
    /// Finale keyboard profile, Full keyboard set.
    Finale,
    /// Finale keyboard profile, Laptop Set.
    FinaleLaptop,
    /// Finale: duration keys enter notes at the caret's height.
    DurationCommits,

    // ---- Notations
    /// Clefs (Phase 3).
    Clef,
    /// Key signature of the selected section.
    KeySignature,
    /// Time signature of the selected section.
    TimeSignature,
    /// Barlines (Phase 3).
    Barline,
    /// Accent.
    Accent,
    /// Staccato.
    Staccato,
    /// Tenuto.
    Tenuto,
    /// Marcato.
    Marcato,
    /// Staccatissimo.
    Staccatissimo,
    /// Fermata.
    Fermata,
    /// Breath mark.
    BreathMark,
    /// Caesura.
    Caesura,
    /// Slur from the selection.
    Slur,
    /// Crescendo hairpin from the selection.
    Hairpin,
    /// Diminuendo hairpin from the selection.
    Diminuendo,
    /// The line gallery.
    Lines,
    /// Add a bar at the end of the section.
    AddBar,
    /// Insert a bar before the selection.
    InsertBar,
    /// Delete the selected bars.
    DeleteBars,
    /// A dynamic, typed as Expression text.
    Dynamic,

    // ---- Text
    /// Lyrics.
    Lyrics,
    /// Chord Symbols.
    ChordSymbol,
    /// Expression text.
    Expression,
    /// Technique text.
    Technique,
    /// Rehearsal Mark.
    RehearsalMark,
    /// The selected section's tempo, in the Inspector.
    Tempo,
    /// Text styles (later).
    TextStyles,

    // ---- Sections
    /// A new section after the selected one.
    NewSection,
    /// A linked repeat of the selected section.
    LinkedRepeat,
    /// Duplicate the selected section.
    Duplicate,
    /// Turn a linked repeat into its own section.
    MakeIndependent,
    /// The next alternate ending.
    AlternateEnding,
    /// Turns the selected last bars into alternate endings.
    MakeEndings,
    /// Transpose the selected section up a half step.
    TransposeUp,
    /// Transpose the selected section down a half step.
    TransposeDown,
    /// Move the selected section earlier.
    SectionUp,
    /// Move the selected section later.
    SectionDown,
    /// Rename the selected section, in the Inspector.
    RenameSection,
    /// Collapse or expand the selected section.
    Collapse,
    /// Delete the selected arrangement entry.
    DeleteSection,
    /// Scroll to the Shelf.
    Shelf,

    // ---- Play (Phase 3)
    /// Play or pause.
    Play,
    /// Back to the start.
    Rewind,
    /// Mixer.
    Mixer,
    /// MIDI input device.
    MidiInput,

    // ---- View
    /// The editing board.
    EditMode,
    /// Preview: what the viewer draws on a device.
    PreviewMode,
    /// Concert pitch.
    ConcertPitch,
    /// Zoom in.
    ZoomIn,
    /// Zoom out.
    ZoomOut,
    /// Fit the selected section.
    Fit,
    /// Zoom to 100%.
    Zoom100,
    /// Preview in landscape: one long line (Panorama).
    Panorama,
    /// Preview in portrait: wrapped lines.
    Wrapped,
    /// Preview on a device: 0 phone, 1 tablet, 2 desktop.
    Device(u8),
    /// Show or hide the Arrangement panel.
    ArrangementPanel,
    /// Show or hide the Inspector.
    InspectorPanel,
    /// Hide every panel (or show them again).
    HidePanels,
    /// Collapse or expand the ribbon.
    Ribbon,
    /// Follow the system's light or dark setting.
    ThemeSystem,
    /// Light chrome.
    ThemeLight,
    /// Dark chrome.
    ThemeDark,
    /// White page.
    PageWhite,
    /// Dark page.
    PageDark,
    /// Sepia page.
    PageSepia,
    /// Compact density.
    Compact,

    // ---- Help
    /// Every command and its shortcut (the Command palette, unfiltered).
    Shortcuts,
    /// Report a bug on GitHub.
    ReportBug,
    /// About Notare.
    About,
}

/// What a button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// An SVG icon.
    Icon(Icon),
    /// A Bravura glyph.
    Glyph(Glyph),
    /// Short text set as the icon (`C7`, `1`).
    Text(&'static str),
}

/// The duration [`Cmd::Duration`] stands for: 0 whole to 5 32nd, 6 64th,
/// 7 breve, 8 128th.
pub fn duration(d: u8) -> (Fraction, &'static str, Glyph) {
    match d {
        6 => (Fraction::new(1, 64), "64th note", Glyph::SIXTY_FOURTH),
        7 => (Fraction::new(2, 1), "Breve", Glyph::BREVE),
        8 => (
            Fraction::new(1, 128),
            "128th note",
            Glyph::HUNDRED_TWENTY_EIGHTH,
        ),
        0 => (Fraction::new(1, 1), "Whole note", Glyph::WHOLE),
        1 => (Fraction::new(1, 2), "Half note", Glyph::HALF),
        2 => (Fraction::new(1, 4), "Quarter note", Glyph::QUARTER),
        3 => (Fraction::new(1, 8), "Eighth note", Glyph::EIGHTH),
        4 => (Fraction::new(1, 16), "16th note", Glyph::SIXTEENTH),
        _ => (Fraction::new(1, 32), "32nd note", Glyph::THIRTY_SECOND),
    }
}

/// The command key's name on this platform.
pub const fn mod_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}

fn ctrl(key: &str) -> String {
    format!("{}{key}", mod_key())
}

fn ctrl_shift(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⇧⌘{key}")
    } else {
        format!("Ctrl+Shift+{key}")
    }
}

fn alt(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌥{key}")
    } else {
        format!("Alt+{key}")
    }
}

pub fn press(code: KeyCode, shift: bool, command: bool, alt: bool) -> KeyPress {
    KeyPress::with(
        code,
        Mods {
            shift,
            command,
            alt,
        },
    )
}

fn c(letter: char) -> KeyPress {
    press(KeyCode::Letter(letter), false, true, false)
}

/// How a key press is written in menus and tooltips.
pub fn display(key: KeyPress) -> String {
    let name = match key.code {
        KeyCode::Letter(l) => l.to_ascii_uppercase().to_string(),
        KeyCode::Digit(d) => d.to_string(),
        KeyCode::Symbol(s) => s.to_string(),
        KeyCode::F(n) => format!("F{n}"),
        KeyCode::Pad(p) => format!(
            "Keypad {}",
            match p {
                PadKey::Digit(d) => d.to_string(),
                PadKey::Dot => ".".into(),
                PadKey::Enter => "Enter".into(),
                PadKey::Plus => "+".into(),
                PadKey::Minus => "-".into(),
                PadKey::Slash => "/".into(),
                PadKey::Star => "*".into(),
                PadKey::Equal => "=".into(),
            }
        ),
        KeyCode::Up => "Up".into(),
        KeyCode::Down => "Down".into(),
        KeyCode::Left => "Left".into(),
        KeyCode::Right => "Right".into(),
        KeyCode::PageUp => "Page Up".into(),
        KeyCode::PageDown => "Page Down".into(),
        KeyCode::Home => "Home".into(),
        KeyCode::End => "End".into(),
        KeyCode::Enter => "Return".into(),
        KeyCode::Escape => "Esc".into(),
        KeyCode::Delete => "Delete".into(),
        KeyCode::Backspace => "Backspace".into(),
        KeyCode::Tab => "Tab".into(),
    };
    let m = key.mods;
    if cfg!(target_os = "macos") {
        format!(
            "{}{}{}{name}",
            if m.alt { "⌥" } else { "" },
            if m.shift { "⇧" } else { "" },
            if m.command { "⌘" } else { "" },
        )
    } else {
        format!(
            "{}{}{}{name}",
            if m.command { "Ctrl+" } else { "" },
            if m.shift { "Shift+" } else { "" },
            if m.alt { "Alt+" } else { "" },
        )
    }
}

/// The keys every profile shares (the spec's app-wide list). A profile
/// binding wins over these; [`profile_keys`] never rebinds one of them to a
/// different command (a test checks).
pub fn app_wide() -> Vec<(KeyPress, Cmd)> {
    use Cmd::*;
    vec![
        (c('n'), Start),
        (c('o'), Open),
        (c('s'), Save),
        (press(KeyCode::Letter('s'), true, true, false), SaveAs),
        (c('q'), Quit),
        (c('z'), Undo),
        (c('y'), Redo),
        (c('x'), Cut),
        (c('c'), Copy),
        (c('v'), Paste),
        (c('a'), SelectAll),
        (press(KeyCode::Symbol('='), false, true, false), ZoomIn),
        (press(KeyCode::Symbol('+'), false, true, false), ZoomIn),
        (press(KeyCode::Symbol('-'), false, true, false), ZoomOut),
        (press(KeyCode::F(1), false, true, false), Ribbon),
    ]
}

/// The window keys a profile binds (panels, the palette, Find, Fit, the
/// undo history). Note input keys are the engine's
/// ([`notare_engine::input::NoteInput::key`]).
pub fn profile_keys(profile: Profile) -> Vec<(KeyPress, Cmd)> {
    use Cmd::*;
    match profile {
        Profile::Sibelius => vec![
            (press(KeyCode::Symbol(','), false, false, false), Palette),
            (
                press(KeyCode::Letter('n'), false, true, true),
                ArrangementPanel,
            ),
            (press(KeyCode::Letter('k'), false, true, true), Keypad),
            (
                press(KeyCode::Letter('i'), true, true, false),
                InspectorPanel,
            ),
            (press(KeyCode::Letter('x'), false, true, true), HidePanels),
            (c('f'), Find),
            (c('g'), FindNext),
            (press(KeyCode::Letter('g'), false, true, true), GoToBar),
            (press(KeyCode::Letter('z'), true, true, false), UndoHistory),
            (press(KeyCode::Letter('y'), true, true, false), RedoHistory),
            (press(KeyCode::Digit(0), false, true, false), Fit),
            (press(KeyCode::Digit(1), false, true, false), Zoom100),
            // Sibelius leaves Alt+E free.
            (press(KeyCode::Letter('e'), false, false, true), MakeEndings),
        ],
        Profile::FinaleSimple | Profile::FinaleLaptop => vec![
            (press(KeyCode::Letter('k'), true, true, false), Palette),
            (press(KeyCode::F(9), false, false, false), ArrangementPanel),
            (press(KeyCode::F(10), false, false, false), InspectorPanel),
            (press(KeyCode::Letter('p'), true, true, false), PreviewMode),
            (press(KeyCode::Letter('z'), true, true, false), UndoHistory),
        ],
    }
}

impl Cmd {
    /// Every command, in menu order: what the Command palette searches.
    pub fn all() -> Vec<Cmd> {
        use Cmd::*;
        let mut all = vec![Start];
        all.extend(Template::ALL.iter().map(|t| New(*t)));
        all.extend([
            Open,
            Save,
            SaveAs,
            Import,
            Export,
            ScoreInfo,
            Preferences,
            Quit,
            Undo,
            Redo,
            Cut,
            Copy,
            Paste,
            PasteLinked,
            SelectSection,
            SelectAll,
            SelectNone,
            Find,
            FindNext,
            GoToBar,
            UndoHistory,
            RedoHistory,
            Palette,
            AddInstrument,
            RemoveInstrument,
            InstrumentUp,
            InstrumentDown,
            NoteInput,
            Insert,
            Keypad,
        ]);
        all.extend([7, 0, 1, 2, 3, 4, 5, 6, 8].map(Duration));
        all.extend([Dot, DoubleDot, Rest, BarRest, Natural, Sharp, Flat]);
        all.extend([HalfStepUp, HalfStepDown]);
        all.extend((0..4).map(Voice));
        all.push(Triplet);
        all.extend([2, 4, 5, 6, 7, 8, 9].map(Tuplet));
        all.extend([
            StickyTuplets,
            Grace,
            Appoggiatura,
            Tie,
            Repeat,
            Respell,
            ReinputPitches,
            Flip,
            SwapVoices,
            MoveStaffUp,
            MoveStaffDown,
            PadLayout(7),
            PadLayout(8),
            PadLayout(10),
            NextPadLayout,
            LaptopKeys,
            ShortLastBars,
            Sibelius,
            Finale,
            FinaleLaptop,
            DurationCommits,
            Clef,
            KeySignature,
            TimeSignature,
            Barline,
            AddBar,
            InsertBar,
            DeleteBars,
            Accent,
            Staccato,
            Tenuto,
            Marcato,
            Staccatissimo,
            Fermata,
            BreathMark,
            Caesura,
            Slur,
            Hairpin,
            Diminuendo,
            Lines,
            Dynamic,
            Lyrics,
            ChordSymbol,
            Expression,
            Technique,
            RehearsalMark,
            Tempo,
            TextStyles,
            NewSection,
            LinkedRepeat,
            Duplicate,
            MakeIndependent,
            AlternateEnding,
            MakeEndings,
            TransposeUp,
            TransposeDown,
            SectionUp,
            SectionDown,
            RenameSection,
            Collapse,
            DeleteSection,
            Shelf,
            Play,
            Rewind,
            Mixer,
            MidiInput,
            EditMode,
            PreviewMode,
            ConcertPitch,
            ZoomIn,
            ZoomOut,
            Fit,
            Zoom100,
            Panorama,
            Wrapped,
        ]);
        all.extend((0..3).map(Device));
        all.extend([
            ArrangementPanel,
            InspectorPanel,
            HidePanels,
            Ribbon,
            ThemeSystem,
            ThemeLight,
            ThemeDark,
            PageWhite,
            PageDark,
            PageSepia,
            Compact,
            Shortcuts,
            ReportBug,
            About,
        ]);
        all
    }

    /// The command's name, as menus and the palette show it.
    pub fn name(self) -> String {
        use Cmd::*;
        let s = match self {
            Start => "New score…",
            New(t) => return format!("New {} score", t.name()),
            Open => "Open…",
            Save => "Save",
            SaveAs => "Save as…",
            Import => "Import MusicXML…",
            Export => "Export…",
            ScoreInfo => "Score info",
            Preferences => "Preferences…",
            Quit => "Quit",
            Undo => "Undo",
            Redo => "Redo",
            Cut => "Cut",
            Copy => "Copy",
            Paste => "Paste",
            PasteLinked => "Paste as linked repeat",
            SelectSection => "Select section",
            SelectAll => "Select all",
            Find => "Find…",
            FindNext => "Find next",
            GoToBar => "Go to bar…",
            UndoHistory => "Undo history…",
            RedoHistory => "Redo history…",
            SelectNone => "Select none",
            Palette => "Command palette",
            AddInstrument => "Add instrument",
            RemoveInstrument => "Remove instrument",
            InstrumentUp => "Move instrument up",
            InstrumentDown => "Move instrument down",
            NoteInput => "Note input",
            Insert => "Insert",
            Keypad => "Keypad",
            Duration(d) => duration(d).1,
            Dot => "Dot",
            DoubleDot => "Double dot",
            Rest => "Rest",
            BarRest => "Bar rest",
            Natural => "Natural",
            Sharp => "Sharp",
            Flat => "Flat",
            HalfStepUp => "Raise a half step",
            HalfStepDown => "Lower a half step",
            Voice(v) => return format!("Voice {}", v + 1),
            Triplet => "Triplet",
            Tuplet(n) => return format!("Tuplet of {n}"),
            StickyTuplets => "Sticky tuplets",
            Grace => "Grace note",
            Appoggiatura => "Appoggiatura",
            Repeat => "Repeat",
            Respell => "Respell enharmonically",
            ReinputPitches => "Re-input pitches",
            Flip => "Flip",
            SwapVoices => "Swap voices 1 and 2",
            MoveStaffUp => "Move to staff above",
            MoveStaffDown => "Move to staff below",
            PadLayout(7) => "Keypad: common notes",
            PadLayout(8) => "Keypad: more notes",
            PadLayout(_) => "Keypad: articulations",
            NextPadLayout => "Next Keypad layout",
            LaptopKeys => "Laptop keys",
            ShortLastBars => "Allow a short last bar",
            Tie => "Tie",
            Sibelius => "Sibelius keys",
            Finale => "Finale keys, Full keyboard",
            FinaleLaptop => "Finale keys, Laptop Set",
            DurationCommits => "Duration keys enter notes",
            Clef => "Clef",
            KeySignature => "Key signature",
            TimeSignature => "Time signature",
            Barline => "Barline",
            Accent => "Accent",
            Staccato => "Staccato",
            Tenuto => "Tenuto",
            Marcato => "Marcato",
            Staccatissimo => "Staccatissimo",
            Fermata => "Fermata",
            BreathMark => "Breath mark",
            Caesura => "Caesura",
            Slur => "Slur",
            Hairpin => "Crescendo",
            Diminuendo => "Diminuendo",
            Lines => "Lines…",
            AddBar => "Add bar at end",
            InsertBar => "Insert bar",
            DeleteBars => "Delete bars",
            Dynamic => "Dynamic",
            Lyrics => "Lyrics",
            ChordSymbol => "Chord Symbol",
            Expression => "Expression",
            Technique => "Technique",
            RehearsalMark => "Rehearsal Mark",
            Tempo => "Tempo",
            TextStyles => "Text styles",
            NewSection => "New section",
            LinkedRepeat => "Linked repeat",
            Duplicate => "Duplicate",
            MakeIndependent => "Make independent",
            AlternateEnding => "Alternate ending",
            MakeEndings => "Make alternate endings from bars",
            TransposeUp => "Transpose section up",
            TransposeDown => "Transpose section down",
            SectionUp => "Move section earlier",
            SectionDown => "Move section later",
            RenameSection => "Rename section",
            Collapse => "Collapse or expand section",
            DeleteSection => "Delete section",
            Shelf => "Go to Shelf",
            Play => "Play",
            Rewind => "Back to start",
            Mixer => "Mixer",
            MidiInput => "MIDI input device",
            EditMode => "Edit",
            PreviewMode => "Preview",
            ConcertPitch => "Concert pitch",
            ZoomIn => "Zoom in",
            ZoomOut => "Zoom out",
            Fit => "Fit section",
            Zoom100 => "Zoom to 100%",
            Panorama => "Panorama (landscape)",
            Wrapped => "Wrapped (portrait)",
            Device(0) => "Phone",
            Device(1) => "Tablet",
            Device(_) => "Desktop",
            ArrangementPanel => "Arrangement panel",
            InspectorPanel => "Inspector",
            HidePanels => "Hide panels",
            Ribbon => "Collapse ribbon",
            ThemeSystem => "Theme: follow system",
            ThemeLight => "Theme: light",
            ThemeDark => "Theme: dark",
            PageWhite => "Page: white",
            PageDark => "Page: dark",
            PageSepia => "Page: sepia",
            Compact => "Compact density",
            Shortcuts => "Keyboard shortcuts",
            ReportBug => "Report a bug",
            About => "About Notare",
        };
        s.to_owned()
    }

    /// A short label for large ribbon buttons, where the full name is too long.
    pub fn label(self) -> String {
        use Cmd::*;
        match self {
            TransposeUp => "Up".into(),
            TransposeDown => "Down".into(),
            SectionUp => "Earlier".into(),
            SectionDown => "Later".into(),
            Collapse => "Collapse".into(),
            DeleteSection => "Delete".into(),
            Shelf => "Shelf".into(),
            InstrumentUp => "Up".into(),
            InstrumentDown => "Down".into(),
            RemoveInstrument => "Remove".into(),
            ZoomIn => "Zoom in".into(),
            ZoomOut => "Zoom out".into(),
            Fit => "Fit".into(),
            Zoom100 => "100%".into(),
            HidePanels => "Hide all".into(),
            SwapVoices => "Swap voices".into(),
            Respell => "Respell".into(),
            MoveStaffUp => "Staff above".into(),
            MoveStaffDown => "Staff below".into(),
            UndoHistory => "History".into(),
            RedoHistory => "Redo history".into(),
            Hairpin => "Cresc.".into(),
            Diminuendo => "Dim.".into(),
            Panorama => "Panorama".into(),
            Wrapped => "Wrapped".into(),
            ArrangementPanel => "Arrangement".into(),
            ThemeSystem => "System".into(),
            ThemeLight => "Light".into(),
            ThemeDark => "Dark".into(),
            PageWhite => "White".into(),
            PageDark => "Dark page".into(),
            PageSepia => "Sepia".into(),
            Compact => "Compact".into(),
            Ribbon => "Ribbon".into(),
            Sibelius => "Sibelius".into(),
            Finale => "Finale".into(),
            FinaleLaptop => "Finale Laptop".into(),
            RenameSection => "Rename".into(),
            SelectSection => "Section".into(),
            SelectNone => "None".into(),
            PasteLinked => "Linked".into(),
            MidiInput => "MIDI input".into(),
            Palette => "Search".into(),
            ScoreInfo => "Score info".into(),
            RehearsalMark => "Rehearsal".into(),
            ConcertPitch => "Concert pitch".into(),
            Duration(_) | Voice(_) => self.name(),
            _ => self.name().trim_end_matches('…').to_owned(),
        }
    }

    /// What the command's button shows.
    pub fn face(self) -> Face {
        use Cmd::*;
        use Face::{Glyph as G, Icon as I, Text as T};
        match self {
            Start | New(_) => I(Icon::FilePlus),
            Open => I(Icon::FolderOpen),
            Save => I(Icon::Save),
            SaveAs => I(Icon::SaveAll),
            Import => I(Icon::FileInput),
            Export => I(Icon::FileOutput),
            ScoreInfo => I(Icon::FileText),
            Preferences => I(Icon::Settings),
            Quit => I(Icon::LogOut),
            Undo => I(Icon::Undo2),
            Redo => I(Icon::Redo2),
            Cut => I(Icon::Scissors),
            Copy => I(Icon::Copy),
            Paste => I(Icon::ClipboardPaste),
            PasteLinked => I(Icon::LinkedRepeat),
            SelectSection | SelectAll => I(Icon::SquareDashed),
            Find | FindNext => I(Icon::Search),
            GoToBar => T("#"),
            UndoHistory => I(Icon::Undo2),
            RedoHistory => I(Icon::Redo2),
            SelectNone => I(Icon::X),
            Palette => I(Icon::Search),
            AddInstrument => I(Icon::ListPlus),
            RemoveInstrument => I(Icon::ListMinus),
            InstrumentUp => I(Icon::ArrowUp),
            InstrumentDown => I(Icon::ArrowDown),
            NoteInput => I(Icon::Pencil),
            Insert => I(Icon::TextCursorInput),
            Keypad => I(Icon::Keypad),
            Duration(d) => G(duration(d).2),
            Dot => G(Glyph::DOT),
            DoubleDot => T("··"),
            Rest => G(Glyph::REST),
            BarRest => G(Glyph::BAR_REST),
            Natural => G(Glyph::NATURAL),
            Sharp => G(Glyph::SHARP),
            Flat => G(Glyph::FLAT),
            HalfStepUp => T("½↑"),
            HalfStepDown => T("½↓"),
            Voice(0) => T("1"),
            Voice(1) => T("2"),
            Voice(2) => T("3"),
            Voice(_) => T("4"),
            Triplet => G(Glyph::TRIPLET),
            Tuplet(2) => T("2"),
            Tuplet(4) => T("4"),
            Tuplet(5) => T("5"),
            Tuplet(6) => T("6"),
            Tuplet(7) => T("7"),
            Tuplet(8) => T("8"),
            Tuplet(_) => T("9"),
            StickyTuplets => G(Glyph::TRIPLET),
            Grace => G(Glyph::GRACE),
            Appoggiatura => G(Glyph::APPOGGIATURA),
            Repeat => T("R"),
            Respell => T("♯♭"),
            ReinputPitches => I(Icon::TextCursorInput),
            Flip => T("⇅"),
            SwapVoices => T("1⇄2"),
            MoveStaffUp => I(Icon::ArrowUp),
            MoveStaffDown => I(Icon::ArrowDown),
            PadLayout(7) => T("F7"),
            PadLayout(8) => T("F8"),
            PadLayout(_) => T("F10"),
            NextPadLayout => T("+"),
            LaptopKeys => I(Icon::Keyboard),
            ShortLastBars => I(Icon::Settings),
            Tie => G(Glyph::TIE),
            Sibelius | Finale | FinaleLaptop | DurationCommits => I(Icon::Keyboard),
            Clef => G(Glyph::TREBLE),
            KeySignature => G(Glyph::SHARP),
            TimeSignature => G(Glyph::COMMON_TIME),
            Barline => G(Glyph::BARLINE),
            Accent => G(Glyph::ACCENT),
            Staccato => G(Glyph::STACCATO),
            Tenuto => G(Glyph::TENUTO),
            Marcato => G(Glyph::MARCATO),
            Staccatissimo => G(Glyph::STACCATISSIMO),
            Fermata => G(Glyph::FERMATA),
            BreathMark => G(Glyph::BREATH),
            Caesura => G(Glyph::CAESURA),
            Slur => I(Icon::Slur),
            Hairpin | Diminuendo | Lines => I(Icon::Hairpin),
            AddBar => I(Icon::Plus),
            InsertBar => I(Icon::ListPlus),
            DeleteBars => I(Icon::Trash2),
            Dynamic => G(Glyph::MEZZO_FORTE),
            Lyrics => I(Icon::MicVocal),
            ChordSymbol => T("C7"),
            Expression => I(Icon::Italic),
            Technique => I(Icon::Hand),
            RehearsalMark => T("A"),
            Tempo => I(Icon::Gauge),
            TextStyles => I(Icon::Type),
            NewSection => I(Icon::Section),
            LinkedRepeat => I(Icon::LinkedRepeat),
            Duplicate => I(Icon::CopyPlus),
            MakeIndependent => I(Icon::MakeIndependent),
            AlternateEnding | MakeEndings => I(Icon::AlternateEnding),
            TransposeUp | TransposeDown => I(Icon::TransposeSection),
            SectionUp => I(Icon::ArrowUp),
            SectionDown => I(Icon::ArrowDown),
            RenameSection => I(Icon::Pencil),
            Collapse => I(Icon::ChevronUp),
            DeleteSection => I(Icon::Trash2),
            Shelf => I(Icon::Shelf),
            Play => I(Icon::Play),
            Rewind => I(Icon::SkipBack),
            Mixer => I(Icon::SlidersVertical),
            MidiInput => I(Icon::Piano),
            EditMode => I(Icon::Pencil),
            PreviewMode => I(Icon::Eye),
            ConcertPitch => T("C"),
            ZoomIn => I(Icon::ZoomIn),
            ZoomOut => I(Icon::ZoomOut),
            Fit => I(Icon::Scan),
            Zoom100 => T("1:1"),
            Panorama => I(Icon::Panorama),
            Wrapped => I(Icon::Wrapped),
            Device(0) => I(Icon::Smartphone),
            Device(1) => I(Icon::Tablet),
            Device(_) => I(Icon::Monitor),
            ArrangementPanel => I(Icon::PanelLeft),
            InspectorPanel => I(Icon::PanelRight),
            HidePanels => I(Icon::PanelTop),
            Ribbon => I(Icon::PanelTop),
            ThemeSystem => I(Icon::SunMoon),
            ThemeLight => I(Icon::Sun),
            ThemeDark => I(Icon::Moon),
            PageWhite | PageDark | PageSepia => I(Icon::FileText),
            Compact => I(Icon::LayoutTemplate),
            Shortcuts => I(Icon::Keyboard),
            ReportBug => I(Icon::Bug),
            About => I(Icon::Info),
        }
    }

    /// Why the command is not here yet, for commands a later phase adds.
    pub fn later(self) -> Option<&'static str> {
        use Cmd::*;
        match self {
            Import | Export => Some("MusicXML and MIDI arrive in Phase 3"),
            PasteLinked => Some("Paste as a linked repeat arrives in Phase 3"),
            Barline => Some("Barline changes arrive in Phase 3"),
            TextStyles => Some("Text styles arrive with the page view in Phase 4"),
            Play | Rewind | Mixer | MidiInput => Some("Playback arrives in Phase 3"),
            _ => None,
        }
    }

    /// The shortcut bound to the command in a keyboard profile, as the user
    /// types it.
    pub fn shortcut(self, profile: Profile) -> Option<String> {
        use Cmd::*;
        // Window keys come from the same tables the key handler reads.
        if let Some((k, _)) = profile_keys(profile).into_iter().find(|(_, c)| *c == self) {
            return Some(display(k));
        }
        let shadowed = |k: &KeyPress| profile_keys(profile).iter().any(|(p, _)| p == k);
        if let Some((k, _)) = app_wide()
            .into_iter()
            .find(|(k, c)| *c == self && !shadowed(k))
        {
            return Some(display(k));
        }
        let sib = profile == Profile::Sibelius;
        let laptop = profile == Profile::FinaleLaptop;
        if !sib && let Some(s) = self.finale_shortcut(laptop) {
            return Some(s);
        }
        let mac = cfg!(target_os = "macos");
        let f8 = |key: &str| format!("F8, Keypad {key}");
        let f10 = |key: &str| format!("F10, Keypad {key}");
        Some(match self {
            SelectNone => "Esc".into(),
            NoteInput if sib => "N".into(),
            NoteInput => display(press(KeyCode::Enter, false, false, false)),
            Duration(6) if sib => f8("1"),
            Duration(7) if sib => f8("6"),
            Duration(d @ 0..=5) if sib => format!("Keypad {}", 6 - d),
            Dot if sib => "Keypad .".into(),
            Dot => ".".into(),
            DoubleDot if sib => f8("."),
            Rest if sib => "Keypad 0".into(),
            BarRest if sib => f8("0"),
            Natural if sib => "Keypad 7".into(),
            Natural => "N".into(),
            Sharp if sib => "Keypad 8".into(),
            Flat if sib => "Keypad 9".into(),
            Voice(v) if sib => alt(&(v + 1).to_string()),
            Triplet if sib => ctrl("3"),
            Triplet => "9".into(),
            Tuplet(n) if sib => ctrl(&n.to_string()),
            StickyTuplets if sib => display(press(KeyCode::Letter('k'), true, false, true)),
            Grace if sib => ";".into(),
            Grace => ctrl("G"),
            Appoggiatura if sib => f8("8"),
            Appoggiatura => display(press(KeyCode::Letter('g'), false, true, true)),
            Tie if sib => "Keypad Enter".into(),
            Tie => "T".into(),
            Repeat if sib => "R".into(),
            Respell if sib => "Return".into(),
            Flip if sib => "X".into(),
            SwapVoices if sib => display(press(KeyCode::Letter('v'), true, false, false)),
            MoveStaffUp if sib => ctrl_shift("Up"),
            MoveStaffDown if sib => ctrl_shift("Down"),
            PadLayout(n) if sib => format!("F{n}"),
            NextPadLayout if sib => "Keypad +".into(),
            Accent if sib && mac => "Keypad =".into(),
            Accent if sib => "Keypad /".into(),
            Staccato if sib && mac => "Keypad /".into(),
            Staccato if sib => "Keypad *".into(),
            Tenuto if sib && mac => "Keypad *".into(),
            Tenuto if sib => "Keypad -".into(),
            Marcato if sib => f10("5"),
            Staccatissimo if sib => f10("8"),
            Fermata if sib => f10("6"),
            BreathMark if sib => f10("1"),
            Caesura if sib => f10("2"),
            Slur if sib => "S".into(),
            Hairpin if sib => "H".into(),
            Diminuendo if sib => display(press(KeyCode::Letter('h'), true, false, false)),
            Lines if sib => "L".into(),
            Clef if sib => "Q".into(),
            KeySignature if sib => "K".into(),
            TimeSignature if sib => "T".into(),
            AddInstrument if sib => "I".into(),
            AddBar if sib => ctrl("B"),
            InsertBar if sib => ctrl_shift("B"),
            DeleteBars if sib => ctrl("Backspace"),
            Lyrics => ctrl("L"),
            ChordSymbol => ctrl("K"),
            Expression | Dynamic => ctrl("E"),
            Technique => ctrl("T"),
            RehearsalMark => ctrl("R"),
            EditMode if !sib => ctrl_shift("P"),
            _ => return None,
        })
    }

    /// The keys of Finale's two sets (see `docs/phase-2.7.md`).
    fn finale_shortcut(self, laptop: bool) -> Option<String> {
        use Cmd::*;
        let of = |code, shift, command, alt| display(press(code, shift, command, alt));
        let sign = |symbol| of(KeyCode::Symbol(symbol), false, false, laptop);
        let half = |symbol, pad| {
            if laptop {
                KeyCode::Symbol(symbol)
            } else {
                KeyCode::Pad(pad)
            }
        };
        let digit = |d| {
            if laptop {
                KeyCode::Digit(d)
            } else {
                KeyCode::Pad(PadKey::Digit(d))
            }
        };
        let articulation = |letter| {
            if laptop {
                format!("`, then {letter}")
            } else {
                format!("{}, then {letter}", alt("A"))
            }
        };
        Some(match self {
            Duration(7) => of(digit(8), false, false, false),
            Duration(8) if laptop => of(KeyCode::Digit(0), false, false, false),
            Duration(8) => of(KeyCode::Digit(0), true, true, true),
            Duration(d) => of(digit(7 - d), false, false, false),
            Rest if laptop => "Tab".into(),
            Rest => "Keypad 0".into(),
            Sharp => sign('='),
            Flat => sign('-'),
            HalfStepUp => of(half('=', PadKey::Plus), false, false, false),
            HalfStepDown => of(half('-', PadKey::Minus), false, false, false),
            Voice(v) => of(KeyCode::Digit(v + 1), true, false, true),
            Respell => alt("E"),
            Flip => "L".into(),
            Accent => articulation("A"),
            Staccato => articulation("S"),
            Tenuto => articulation("T"),
            Clef => alt("C"),
            KeySignature => alt("K"),
            TimeSignature => alt("T"),
            _ => return None,
        })
    }

    /// The articulation an articulation command toggles.
    pub fn articulation(self) -> Option<Articulation> {
        match self {
            Cmd::Accent => Some(Articulation::Accent),
            Cmd::Staccato => Some(Articulation::Staccato),
            Cmd::Tenuto => Some(Articulation::Tenuto),
            Cmd::Marcato => Some(Articulation::Marcato),
            Cmd::Staccatissimo => Some(Articulation::Staccatissimo),
            Cmd::Fermata => Some(Articulation::Fermata),
            Cmd::BreathMark => Some(Articulation::BreathMark),
            Cmd::Caesura => Some(Articulation::Caesura),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_a_name_and_no_shortcut_is_bound_twice() {
        let all = Cmd::all();
        let mut names = std::collections::HashSet::new();
        for c in &all {
            assert!(names.insert(c.name()), "{c:?} repeats a name");
        }
        for profile in Profile::ALL {
            let mut seen = std::collections::HashMap::<String, Cmd>::new();
            for c in &all {
                if let Some(s) = c.shortcut(profile)
                    && let Some(other) = seen.insert(s.clone(), *c)
                {
                    // Commands that are one action under two names.
                    let same = matches!(
                        (other, *c),
                        (Cmd::Expression, Cmd::Dynamic)
                            | (Cmd::Dynamic, Cmd::Expression)
                            | (Cmd::EditMode, Cmd::PreviewMode)
                            | (Cmd::PreviewMode, Cmd::EditMode)
                    );
                    assert!(same, "{s} bound to {other:?} and {c:?} ({profile:?})");
                }
            }
        }
    }

    /// The spec: a profile may only bind an app-wide key to the same command,
    /// so any override is a deliberate, documented choice.
    #[test]
    fn profiles_never_rebind_an_app_wide_key() {
        for profile in Profile::ALL {
            for (key, cmd) in profile_keys(profile) {
                if let Some((_, wide)) = app_wide().into_iter().find(|(k, _)| *k == key) {
                    assert_eq!(wide, cmd, "{} in {profile:?}", display(key));
                }
            }
        }
    }

    /// The note input keys never take an app-wide key either.
    #[test]
    fn note_input_leaves_the_app_wide_keys_alone() {
        use notare_engine::edit::Document;
        use notare_engine::input::{Effect, NoteInput};
        use notare_engine::templates::{Template, new_score};
        for profile in Profile::ALL {
            for (key, _) in app_wide() {
                let mut doc = Document::new(new_score(Template::LeadSheet, "T"));
                let mut input = NoteInput::default();
                input.profile = profile;
                let section = doc.score().arrangement[0].section_id.clone();
                input.start(notare_engine::input::Caret {
                    loc: notare_engine::edit::Loc {
                        section,
                        staff: "s-voice".into(),
                        voice: 0,
                    },
                    at: Fraction::ZERO,
                    pitch: None,
                });
                assert_eq!(
                    input.key(&mut doc, key),
                    Effect::Unhandled,
                    "{} in {profile:?}",
                    display(key)
                );
            }
        }
    }

    #[test]
    fn sibelius_window_keys() {
        let keys = profile_keys(Profile::Sibelius);
        let find = |cmd| keys.iter().find(|(_, c)| *c == cmd).map(|(k, _)| *k);
        assert_eq!(find(Cmd::Palette).unwrap().code, KeyCode::Symbol(','));
        assert!(
            find(Cmd::PreviewMode).is_none(),
            "Edit or Preview has no key"
        );
        assert!(keys.iter().all(|(k, _)| k.code != KeyCode::F(9)));
        assert_eq!(
            Cmd::UndoHistory.shortcut(Profile::Sibelius),
            Some(display(find(Cmd::UndoHistory).unwrap()))
        );
    }
}
