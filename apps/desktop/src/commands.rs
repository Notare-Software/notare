//! Every command the window offers, in one table. The ribbon, the menus, the
//! context menus, the Keypad and the Command palette all read their names,
//! icons and shortcuts from here, so a tooltip always shows the shortcut that
//! is really bound in the chosen keyboard profile.
//!
//! Running a command sends the same messages the window sent before the
//! ribbon existed; no editing command changed (see [`crate::app::Editor::run`]).

use notare_engine::input::Profile;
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
    /// Cut (Phase 3).
    Cut,
    /// Copy (Phase 3).
    Copy,
    /// Paste (Phase 3).
    Paste,
    /// Paste as a linked repeat (Phase 3).
    PasteLinked,
    /// Select the section the caret or selection is in.
    SelectSection,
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
    /// A duration: 0 whole, 1 half, 2 quarter, 3 eighth, 4 16th, 5 32nd.
    Duration(u8),
    /// Dot the duration.
    Dot,
    /// A rest.
    Rest,
    /// Natural.
    Natural,
    /// Sharp.
    Sharp,
    /// Flat.
    Flat,
    /// Voice 1 to 4 (0 to 3).
    Voice(u8),
    /// Triplet.
    Triplet,
    /// Grace note before the selected note.
    Grace,
    /// Tie.
    Tie,
    /// Sibelius keyboard profile.
    Sibelius,
    /// Finale Simple keyboard profile.
    Finale,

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
    /// Slur (Phase 3).
    Slur,
    /// Hairpin (Phase 3).
    Hairpin,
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
    /// Fit the board's width.
    Fit,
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

/// The duration [`Cmd::Duration`] stands for: 0 whole to 5 32nd.
pub fn duration(d: u8) -> (Fraction, &'static str, Glyph) {
    match d {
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
            SelectNone,
            Palette,
            AddInstrument,
            RemoveInstrument,
            InstrumentUp,
            InstrumentDown,
            NoteInput,
            Insert,
            Keypad,
        ]);
        all.extend((0..6).map(Duration));
        all.extend([Dot, Rest, Natural, Sharp, Flat]);
        all.extend((0..4).map(Voice));
        all.extend([
            Triplet,
            Grace,
            Tie,
            Sibelius,
            Finale,
            Clef,
            KeySignature,
            TimeSignature,
            Barline,
            Accent,
            Staccato,
            Tenuto,
            Slur,
            Hairpin,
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
            Panorama,
            Wrapped,
        ]);
        all.extend((0..3).map(Device));
        all.extend([
            ArrangementPanel,
            InspectorPanel,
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
            Rest => "Rest",
            Natural => "Natural",
            Sharp => "Sharp",
            Flat => "Flat",
            Voice(v) => return format!("Voice {}", v + 1),
            Triplet => "Triplet",
            Grace => "Grace note",
            Tie => "Tie",
            Sibelius => "Sibelius keys",
            Finale => "Finale Simple keys",
            Clef => "Clef",
            KeySignature => "Key signature",
            TimeSignature => "Time signature",
            Barline => "Barline",
            Accent => "Accent",
            Staccato => "Staccato",
            Tenuto => "Tenuto",
            Slur => "Slur",
            Hairpin => "Hairpin",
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
            Fit => "Fit width",
            Panorama => "Panorama (landscape)",
            Wrapped => "Wrapped (portrait)",
            Device(0) => "Phone",
            Device(1) => "Tablet",
            Device(_) => "Desktop",
            ArrangementPanel => "Arrangement panel",
            InspectorPanel => "Inspector",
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
            SelectSection => I(Icon::SquareDashed),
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
            Rest => G(Glyph::REST),
            Natural => G(Glyph::NATURAL),
            Sharp => G(Glyph::SHARP),
            Flat => G(Glyph::FLAT),
            Voice(0) => T("1"),
            Voice(1) => T("2"),
            Voice(2) => T("3"),
            Voice(_) => T("4"),
            Triplet => G(Glyph::TRIPLET),
            Grace => G(Glyph::GRACE),
            Tie => G(Glyph::TIE),
            Sibelius | Finale => I(Icon::Keyboard),
            Clef => G(Glyph::TREBLE),
            KeySignature => G(Glyph::SHARP),
            TimeSignature => G(Glyph::COMMON_TIME),
            Barline => G(Glyph::BARLINE),
            Accent => G(Glyph::ACCENT),
            Staccato => G(Glyph::STACCATO),
            Tenuto => G(Glyph::TENUTO),
            Slur => I(Icon::Slur),
            Hairpin => I(Icon::Hairpin),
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
            AlternateEnding => I(Icon::AlternateEnding),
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
            Panorama => I(Icon::Panorama),
            Wrapped => I(Icon::Wrapped),
            Device(0) => I(Icon::Smartphone),
            Device(1) => I(Icon::Tablet),
            Device(_) => I(Icon::Monitor),
            ArrangementPanel => I(Icon::PanelLeft),
            InspectorPanel => I(Icon::PanelRight),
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
            Cut | Copy | Paste | PasteLinked => Some("Copy and paste arrive in Phase 3"),
            Clef | Barline => Some("Clef and barline changes arrive in Phase 3"),
            Slur | Hairpin => Some("Slurs and hairpins by mouse arrive in Phase 3"),
            TextStyles => Some("Text styles arrive with the page view in Phase 4"),
            Play | Rewind | Mixer | MidiInput => Some("Playback arrives in Phase 3"),
            _ => None,
        }
    }

    /// The shortcut bound to the command in a keyboard profile, as the user
    /// types it.
    pub fn shortcut(self, profile: Profile) -> Option<String> {
        use Cmd::*;
        let sib = profile == Profile::Sibelius;
        Some(match self {
            Start => ctrl("N"),
            Open => ctrl("O"),
            Save => ctrl("S"),
            SaveAs => ctrl_shift("S"),
            Quit => ctrl("Q"),
            Undo => ctrl("Z"),
            Redo => ctrl("Y"),
            SelectNone => "Esc".into(),
            // Ctrl+K is Chord Symbols in both key maps, as in Sibelius.
            Palette => ctrl_shift("K"),
            NoteInput if sib => "N".into(),
            NoteInput => "Enter".into(),
            Duration(d) if sib => format!("Keypad {}", 6 - d),
            Duration(d) => format!("{}", 7 - d),
            Dot if sib => "Keypad .".into(),
            Dot => ".".into(),
            Rest if sib => "Keypad 0".into(),
            Rest => "0".into(),
            Natural if sib => "Keypad 7".into(),
            Natural => "N".into(),
            Sharp if sib => "Keypad 8".into(),
            Sharp => "+".into(),
            Flat if sib => "Keypad 9".into(),
            Flat => "-".into(),
            Voice(v) => alt(&(v + 1).to_string()),
            Triplet if sib => ctrl("3"),
            Triplet => "9".into(),
            Grace => ctrl("G"),
            Tie if sib => "Keypad Enter".into(),
            Tie => "T".into(),
            Accent if sib => "Keypad /".into(),
            Staccato if sib => "Keypad *".into(),
            Tenuto if sib => "Keypad -".into(),
            Lyrics => ctrl("L"),
            ChordSymbol => ctrl("K"),
            Expression | Dynamic => ctrl("E"),
            Technique => ctrl("T"),
            RehearsalMark => ctrl("R"),
            PreviewMode | EditMode => ctrl_shift("P"),
            ZoomIn => ctrl("="),
            ZoomOut => ctrl("-"),
            ArrangementPanel => "F9".into(),
            InspectorPanel => "F10".into(),
            Ribbon => ctrl("F1"),
            _ => return None,
        })
    }

    /// The articulation an articulation command toggles.
    pub fn articulation(self) -> Option<Articulation> {
        match self {
            Cmd::Accent => Some(Articulation::Accent),
            Cmd::Staccato => Some(Articulation::Staccato),
            Cmd::Tenuto => Some(Articulation::Tenuto),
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
        for profile in [Profile::Sibelius, Profile::FinaleSimple] {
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
}
