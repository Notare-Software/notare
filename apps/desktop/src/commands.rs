//! Every command the window offers. The ribbon, the menus, the context menus,
//! the Keypad and the Command palette all read their names, icons and
//! shortcuts from here, so a tooltip always shows the shortcut that is really
//! bound in the chosen keyboard profile.
//!
//! To add a command, add it to [`Cmd`] and [`Cmd::all`], and give it a line
//! in [`table`]: its name, its icon, when it can run and what it does.
//!
//! Note input commands run an engine action ([`Cmd::action`]), which works the
//! same in every key map; the rest send the window's own messages (see
//! [`crate::app::Editor::run`]). What each key map binds and shows is in
//! [`crate::keymaps`].

mod table;

use notare_engine::input::{KeyCode, KeyPress, Mods, PadKey, Profile};
use notare_engine::templates::Template;
use notare_model::Fraction;

use crate::icons::Glyph;
use crate::keymaps::{self, window_keys};

pub use table::{Face, When};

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
    /// Show the copied music as cue notes over the selected rests.
    PasteAsCue,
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
    /// Change the instrument of the selected staff's player, from here on or
    /// for the selected passage.
    ChangeInstrument,
    /// Remove the selected staff's instrument.
    RemoveInstrument,
    /// Move the selected staff's instrument up.
    InstrumentUp,
    /// Move the selected staff's instrument down.
    InstrumentDown,
    /// Add a tab staff to the selected guitar or bass, or remove it.
    TabStaff,
    /// Show the selected guitar or bass on a tab staff alone.
    TabOnly,
    /// Show Chord Diagrams on the selected guitar or ukulele.
    ChordDiagrams,
    /// Edit the selected percussion instrument's drums.
    DrumMap,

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
    /// A tuplet of any ratio, typed.
    TupletRatio,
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
    /// Write notes exactly as typed, rather than split to show the beats.
    ForceDuration,
    /// Dorico: letters stack into chords.
    ChordMode,
    /// Dorico: type the pitch, then its duration.
    PitchFirst,
    /// Add intervals or transpose, typed.
    NoteTools,
    /// Flip stems and lines.
    Flip,
    /// Swap voices 1 and 2.
    SwapVoices,
    /// Move the selection to the staff above.
    MoveStaffUp,
    /// Move the selection to the staff below.
    MoveStaffDown,
    /// Play the selected note on the next higher string.
    StringUp,
    /// Play the selected note on the next lower string.
    StringDown,
    /// A Keypad layout: 7 to 11 (its function key).
    PadLayout(u8),
    /// The next Keypad layout (keypad +).
    NextPadLayout,
    /// The laptop key set (number row as the Keypad).
    LaptopKeys,
    /// Let a section end in a short bar instead of filling it with rests.
    ShortLastBars,
    /// Tie.
    Tie,
    /// Put a tie on the other side of its notes.
    FlipTie,
    /// Let a tie curve the usual way again.
    AutomaticTie,
    /// A tie that leads to no note.
    LetRing,
    /// Notehead shapes, brackets and stems.
    Noteheads,
    /// The notehead in brackets.
    GhostNote,
    /// No stem.
    NoStem,
    /// Beam: 0 begins one, 1 joins the note before, 2 no beam.
    Beam(u8),
    /// Choose a key map.
    KeyMap(Profile),
    /// Finale: duration keys enter notes at the caret's height.
    DurationCommits,

    // ---- Notations
    /// Clefs and octave lines.
    Clef,
    /// Key signature of the selected section.
    KeySignature,
    /// Time signature of the selected section.
    TimeSignature,
    /// Barlines, and adding or deleting bars, typed.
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
    /// Stressed syllable or beat.
    Stress,
    /// Unstressed syllable or beat.
    Unstress,
    /// Slide up into the note.
    Scoop,
    /// Drop into the note.
    Plop,
    /// Drop off the note.
    Fall,
    /// Slide up off the note.
    Doit,
    /// Bows, mutes, harmonics and the other articulations.
    MoreArticulations,
    /// This many tremolo strokes, 1 to 5.
    Tremolo(u8),
    /// A tremolo between two notes.
    TremoloWithNext,
    /// A buzz roll.
    BuzzRoll,
    /// Tremolos, typed.
    Tremolos,
    /// Arpeggio sign: 0 plain, 1 up, 2 down, 3 a bracket.
    Arpeggio(u8),
    /// Fingering, typed.
    Fingering,
    /// A bar of any length, typed.
    IrregularBar,
    /// Slur from the selection.
    Slur,
    /// Trills and glissandos, typed.
    Ornaments,
    /// Fermatas, breath marks and caesuras, typed.
    Holds,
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
    /// Dynamics, hairpins and Expression text.
    Dynamic,

    // ---- Text
    /// Lyrics.
    Lyrics,
    /// Chord Symbols.
    ChordSymbol,
    /// Choose the selected Chord Symbol's diagram.
    ChordDiagram,
    /// Expression text.
    Expression,
    /// Technique text.
    Technique,
    /// Rehearsal Mark.
    RehearsalMark,
    /// A tempo mark, `rit.` or `accel.`.
    Tempo,
    /// Text above a staff.
    StaffText,
    /// Text above the top staff.
    SystemText,
    /// Cue notes over the selected rests, by the instrument to hear.
    Cue,
    /// The selected music as cue notes for the players ticked.
    AddCueNotes,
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
    /// Preview the part of one instrument with multi-bar rests.
    MultiBarRests,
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

pub fn ctrl(key: &str) -> String {
    format!("{}{key}", mod_key())
}

pub fn ctrl_shift(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⇧⌘{key}")
    } else {
        format!("Ctrl+Shift+{key}")
    }
}

pub fn alt(key: &str) -> String {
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

pub fn c(letter: char) -> KeyPress {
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
        KeyCode::Space => "Space".into(),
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
/// binding wins over these; [`keymaps::KeyMap::window_keys`] never rebinds one of them to a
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

impl Cmd {
    /// Every command, in menu order: what the Command palette searches.
    #[expect(clippy::too_many_lines, reason = "one list")]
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
            PasteAsCue,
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
            ChangeInstrument,
            RemoveInstrument,
            InstrumentUp,
            InstrumentDown,
            TabStaff,
            TabOnly,
            ChordDiagrams,
            DrumMap,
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
            TupletRatio,
            StickyTuplets,
            Grace,
            Appoggiatura,
            Tie,
            FlipTie,
            AutomaticTie,
            LetRing,
            Noteheads,
            GhostNote,
            NoStem,
            Beam(0),
            Beam(1),
            Beam(2),
            Repeat,
            Respell,
            NoteTools,
            ReinputPitches,
            ForceDuration,
            ChordMode,
            PitchFirst,
            Flip,
            SwapVoices,
            MoveStaffUp,
            MoveStaffDown,
            StringUp,
            StringDown,
            PadLayout(7),
            PadLayout(8),
            PadLayout(9),
            PadLayout(10),
            PadLayout(11),
            NextPadLayout,
            LaptopKeys,
            ShortLastBars,
        ]);
        all.extend(Profile::ALL.map(KeyMap));
        all.extend([
            DurationCommits,
            Clef,
            KeySignature,
            TimeSignature,
            Barline,
            AddBar,
            InsertBar,
            IrregularBar,
            DeleteBars,
            Accent,
            Staccato,
            Tenuto,
            Marcato,
            Staccatissimo,
            Fermata,
            BreathMark,
            Caesura,
            Stress,
            Unstress,
            Scoop,
            Plop,
            Fall,
            Doit,
            MoreArticulations,
            Tremolo(1),
            Tremolo(2),
            Tremolo(3),
            Tremolo(4),
            Tremolo(5),
            TremoloWithNext,
            BuzzRoll,
            Tremolos,
            Arpeggio(0),
            Arpeggio(1),
            Arpeggio(2),
            Arpeggio(3),
            Fingering,
            Slur,
            Hairpin,
            Diminuendo,
            Lines,
            Ornaments,
            Holds,
            Dynamic,
            Lyrics,
            ChordSymbol,
            ChordDiagram,
            Expression,
            Technique,
            RehearsalMark,
            Tempo,
            StaffText,
            SystemText,
            Cue,
            AddCueNotes,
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
            MultiBarRests,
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

    /// The shortcut bound to the command in a keyboard profile, as the user
    /// types it.
    pub fn shortcut(self, profile: Profile) -> Option<String> {
        use Cmd::*;
        // Window keys come from the same tables the key handler reads.
        if let Some((k, _)) = window_keys(profile).into_iter().find(|(_, c)| *c == self) {
            return Some(display(k));
        }
        let shadowed = |k: &KeyPress| window_keys(profile).iter().any(|(p, _)| p == k);
        if let Some((k, _)) = app_wide()
            .into_iter()
            .find(|(k, c)| *c == self && !shadowed(k))
        {
            return Some(display(k));
        }
        if self == SelectNone {
            return Some("Esc".into());
        }
        (keymaps::of(profile).shortcut)(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notare_engine::input::{Action, Popover};

    #[test]
    fn every_command_has_a_name_and_no_shortcut_is_bound_twice() {
        let all = Cmd::all();
        let mut names = std::collections::HashSet::new();
        for c in &all {
            assert!(names.insert(c.name()), "{c:?} repeats a name");
        }
        // Every popover can be opened by name.
        for popover in Popover::ALL {
            assert!(
                all.iter()
                    .any(|c| c.action() == Some(Action::Popover(popover)))
            );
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

    /// `can` and `is_on` cover every command: they panic in a debug build
    /// for one the table gives a rule or a toggle that they do not know.
    #[test]
    fn every_command_says_when_it_can_run() {
        let ed = crate::gate::editor(Template::LeadSheet);
        for c in Cmd::all() {
            let on = ed.is_on(c);
            assert!(!on || c.is_toggle());
            assert!(!ed.can(c) || c.later().is_none());
        }
    }

    /// The spec: a profile may only bind an app-wide key to the same command,
    /// so any override is a deliberate, documented choice.
    #[test]
    fn profiles_never_rebind_an_app_wide_key() {
        for profile in Profile::ALL {
            for (key, cmd) in window_keys(profile) {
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
                input.prefs.profile = profile;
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
        let keys = window_keys(Profile::Sibelius);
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
