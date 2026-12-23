//! The table of commands: one line for each, with everything the window shows
//! and does about it.

use std::borrow::Cow;

use notare_engine::input::{Action, Gallery, NoteMark, PadLayout as Layout, Popover, tuplet_ratio};
use notare_model::{ArpeggioKind, Articulation, BeamMode, LineKind};

use super::{Cmd, duration};
use crate::icons::{Glyph, Icon};
use crate::keymaps;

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

/// When a command can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Always.
    Always,
    /// When the file can be saved over.
    Writable,
    /// In Edit, also for a file that opens read-only.
    Edit,
    /// In Edit with a section selected.
    EditAndSection,
    /// In Edit with music selected.
    EditAndSelection,
    /// When the score can change.
    Editing,
    /// When the score can change and music is selected.
    Selection,
    /// When the score can change and there is a caret or a section to do it
    /// in.
    Place,
    /// When the score can change and a section is selected.
    Section,
    /// When the score can change and the selected section is in the
    /// arrangement.
    Entry,
    /// By a rule of its own, in [`crate::app::Editor::can`].
    Own,
}

/// What running a command does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    /// Something in the window: [`crate::app::Editor::run`] has it.
    Window,
    /// A note input action.
    Action(Action),
    /// Opens a popover.
    Popover(Popover),
    /// Nothing yet: a later phase adds it. Why, as the tooltip says it.
    Later(&'static str),
}

/// Everything about a command.
struct Entry {
    name: Cow<'static, str>,
    label: Option<&'static str>,
    face: Face,
    when: When,
    does: Does,
    toggle: bool,
}

impl Entry {
    /// A command of the window, unless it is given something else to do.
    fn new(name: impl Into<Cow<'static, str>>, face: Face, when: When) -> Self {
        Entry {
            name: name.into(),
            label: None,
            face,
            when,
            does: Does::Window,
            toggle: false,
        }
    }

    /// A command that a later phase adds.
    fn later(name: &'static str, face: Face, why: &'static str) -> Self {
        Entry {
            does: Does::Later(why),
            ..Entry::new(name, face, When::Always)
        }
    }

    /// A shorter name for ribbon buttons.
    fn label(mut self, label: &'static str) -> Self {
        self.label = Some(label);
        self
    }

    /// Runs a note input action.
    fn action(mut self, action: Action) -> Self {
        self.does = Does::Action(action);
        self
    }

    /// Opens a popover.
    fn popover(mut self, popover: Popover) -> Self {
        self.does = Does::Popover(popover);
        self
    }

    /// Shows the Keypad layout with this key.
    fn pad_layout(self, key: u8) -> Self {
        match Layout::ALL.into_iter().find(|l| l.key() == key) {
            Some(layout) => self.action(Action::PadLayout(layout)),
            None => self,
        }
    }

    /// Its button shows whether it is on ([`crate::app::Editor::is_on`]).
    fn toggle(mut self) -> Self {
        self.toggle = true;
        self
    }
}

impl Cmd {
    #[rustfmt::skip] // One line for each command, however long.
    #[expect(clippy::too_many_lines, reason = "one list")]
    fn entry(self) -> Entry {
        use Cmd::*;
        use Face::{Glyph as G, Icon as I, Text as T};
        match self {
            // ---- File
            Start => Entry::new("New score…", I(Icon::FilePlus), When::Always),
            New(t) => Entry::new(format!("New {} score", t.name()), I(Icon::FilePlus), When::Always),
            Open => Entry::new("Open…", I(Icon::FolderOpen), When::Always),
            Save => Entry::new("Save", I(Icon::Save), When::Writable),
            SaveAs => Entry::new("Save as…", I(Icon::SaveAll), When::Writable),
            Import => Entry::later("Import MusicXML…", I(Icon::FileInput), "MusicXML and MIDI arrive in Phase 3"),
            Export => Entry::later("Export…", I(Icon::FileOutput), "MusicXML and MIDI arrive in Phase 3"),
            ScoreInfo => Entry::new("Score info", I(Icon::FileText), When::Always),
            Preferences => Entry::new("Preferences…", I(Icon::Settings), When::Always),
            Quit => Entry::new("Quit", I(Icon::LogOut), When::Always),

            // ---- Edit
            Undo => Entry::new("Undo", I(Icon::Undo2), When::Own),
            Redo => Entry::new("Redo", I(Icon::Redo2), When::Own),
            Cut => Entry::new("Cut", I(Icon::Scissors), When::Selection),
            Copy => Entry::new("Copy", I(Icon::Copy), When::EditAndSelection),
            Paste => Entry::new("Paste", I(Icon::ClipboardPaste), When::Own),
            PasteLinked => Entry::later("Paste as linked repeat", I(Icon::LinkedRepeat), "Paste as a linked repeat arrives in Phase 3").label("Linked"),
            PasteAsCue => Entry::new("Paste as cue", I(Icon::ClipboardPaste), When::Own),
            SelectSection => Entry::new("Select section", I(Icon::SquareDashed), When::Own).label("Section"),
            SelectAll => Entry::new("Select all", I(Icon::SquareDashed), When::EditAndSection),
            Find => Entry::new("Find…", I(Icon::Search), When::Always),
            FindNext => Entry::new("Find next", I(Icon::Search), When::Own),
            GoToBar => Entry::new("Go to bar…", T("#"), When::EditAndSection),
            UndoHistory => Entry::new("Undo history…", I(Icon::Undo2), When::Own).label("History"),
            RedoHistory => Entry::new("Redo history…", I(Icon::Redo2), When::Own),
            SelectNone => Entry::new("Select none", I(Icon::X), When::Always).label("None"),
            Palette => Entry::new("Command palette", I(Icon::Search), When::Always).label("Search"),

            // ---- Instruments
            AddInstrument => Entry::new("Add instrument", I(Icon::ListPlus), When::Editing),
            ChangeInstrument => Entry::new("Change instrument…", I(Icon::ArrowLeftRight), When::Place).label("Change"),
            RemoveInstrument => Entry::new("Remove instrument", I(Icon::ListMinus), When::Own).label("Remove"),
            InstrumentUp => Entry::new("Move instrument up", I(Icon::ArrowUp), When::Own).label("Up"),
            InstrumentDown => Entry::new("Move instrument down", I(Icon::ArrowDown), When::Own).label("Down"),
            TabStaff => Entry::new("Tab staff", T("TAB"), When::Own).toggle(),
            ChordDiagrams => Entry::new("Show Chord Diagrams", I(Icon::ChordDiagram), When::Own).label("Chord Diagrams").toggle(),
            DrumMap => Entry::new("Edit drum map…", I(Icon::Drum), When::Own).label("Drum map"),
            TabOnly => Entry::new("Tab staff alone, without notation", T("TAB"), When::Own).label("Tab only").toggle(),

            // ---- Note input
            NoteInput => Entry::new("Note input", I(Icon::Pencil), When::Editing).toggle(),
            Insert => Entry::new("Insert", I(Icon::TextCursorInput), When::Editing).toggle(),
            Keypad => Entry::new("Keypad", I(Icon::Keypad), When::Edit).toggle(),
            Duration(d) => Entry::new(duration(d).1, G(duration(d).2), When::Editing).action(Action::Duration(duration(d).0)).toggle(),
            Dot => Entry::new("Dot", G(Glyph::DOT), When::Editing).action(Action::Dot).toggle(),
            DoubleDot => Entry::new("Double dot", T("··"), When::Editing).action(Action::DoubleDot).toggle(),
            Rest => Entry::new("Rest", G(Glyph::REST), When::Editing).action(Action::Rest).toggle(),
            BarRest => Entry::new("Bar rest", G(Glyph::BAR_REST), When::Editing).action(Action::BarRest),
            Natural => Entry::new("Natural", G(Glyph::NATURAL), When::Editing).action(Action::Accidental(0)).toggle(),
            Sharp => Entry::new("Sharp", G(Glyph::SHARP), When::Editing).action(Action::Accidental(1)).toggle(),
            Flat => Entry::new("Flat", G(Glyph::FLAT), When::Editing).action(Action::Accidental(-1)).toggle(),
            HalfStepUp => Entry::new("Raise a half step", T("½↑"), When::Selection).action(Action::HalfSteps(1)),
            HalfStepDown => Entry::new("Lower a half step", T("½↓"), When::Selection).action(Action::HalfSteps(-1)),
            Voice(v) => Entry::new(format!("Voice {}", v + 1), T(["1", "2", "3", "4"][usize::from(v.min(3))]), When::Editing).toggle(),
            Triplet => Entry::new("Triplet", G(Glyph::TRIPLET), When::Editing).action(Action::Tuplet(tuplet_ratio(3))),
            Tuplet(n) => Entry::new(format!("Tuplet of {n}"), T(["2", "3", "4", "5", "6", "7", "8", "9"][usize::from(n.clamp(2, 9)) - 2]), When::Editing).action(Action::Tuplet(tuplet_ratio(n))),
            TupletRatio => Entry::new("Other tuplet…", T("n:m"), When::Editing).popover(Popover::Tuplet),
            StickyTuplets => Entry::new("Sticky tuplets", G(Glyph::TRIPLET), When::Editing).action(Action::StickyTuplets).toggle(),
            Grace => Entry::new("Grace note", G(Glyph::GRACE), When::Editing).action(Action::Grace(notare_model::Grace::Acciaccatura)).toggle(),
            Appoggiatura => Entry::new("Appoggiatura", G(Glyph::APPOGGIATURA), When::Editing).action(Action::Grace(notare_model::Grace::Appoggiatura)).toggle(),
            Repeat => Entry::new("Repeat", T("R"), When::Selection).action(Action::Repeat),
            Respell => Entry::new("Respell enharmonically", T("♯♭"), When::Selection).label("Respell").action(Action::Respell),
            ReinputPitches => Entry::new("Re-input pitches (Lock duration)", I(Icon::TextCursorInput), When::Editing).label("Re-input").action(Action::ReinputPitches).toggle(),
            ForceDuration => Entry::new("Force Duration", T("!"), When::Editing).action(Action::ForceDuration).toggle(),
            ChordMode => Entry::new("Chord mode", T("Q"), When::Own).action(Action::ChordMode).toggle(),
            PitchFirst => Entry::new("Pitch before duration", T("K"), When::Own).action(Action::PitchFirst).toggle(),
            NoteTools => Entry::new("Add intervals or transpose…", T("+3"), When::Editing).label("Intervals").popover(Popover::NoteTools),
            Flip => Entry::new("Flip", T("⇅"), When::Selection).action(Action::Flip),
            SwapVoices => Entry::new("Swap voices 1 and 2", T("1⇄2"), When::Selection).label("Swap voices").action(Action::SwapVoices),
            MoveStaffUp => Entry::new("Move to staff above", I(Icon::ArrowUp), When::Selection).label("Staff above").action(Action::StaffUp),
            MoveStaffDown => Entry::new("Move to staff below", I(Icon::ArrowDown), When::Selection).label("Staff below").action(Action::StaffDown),
            StringUp => Entry::new("Play on the string above", I(Icon::ArrowUp), When::Own).label("String above").action(Action::StringUp),
            StringDown => Entry::new("Play on the string below", I(Icon::ArrowDown), When::Own).label("String below").action(Action::StringDown),
            PadLayout(7) => Entry::new("Keypad: common notes", T("F7"), When::Editing).pad_layout(7).toggle(),
            PadLayout(8) => Entry::new("Keypad: more notes", T("F8"), When::Editing).pad_layout(8).toggle(),
            PadLayout(9) => Entry::new("Keypad: beams and tremolos", T("F9"), When::Editing).pad_layout(9).toggle(),
            PadLayout(11) => Entry::new("Keypad: jazz articulations and arpeggios", T("F11"), When::Editing).pad_layout(11).toggle(),
            PadLayout(n) => Entry::new("Keypad: articulations", T("F10"), When::Editing).pad_layout(n).toggle(),
            NextPadLayout => Entry::new("Next Keypad layout", T("+"), When::Editing).action(Action::NextPadLayout),
            LaptopKeys => Entry::new("Laptop keys", I(Icon::Keyboard), When::Own).toggle(),
            ShortLastBars => Entry::new("Allow a short last bar", I(Icon::Settings), When::Always).toggle(),
            Tie => Entry::new("Tie", G(Glyph::TIE), When::Editing).action(Action::Tie),
            FlipTie => Entry::new("Flip tie", T("↕"), When::Selection).action(Action::FlipTies),
            AutomaticTie => Entry::new("Automatic tie direction", G(Glyph::TIE), When::Selection).label("Auto tie").action(Action::AutomaticTies),
            LetRing => Entry::new("Let ring", G(Glyph::TIE), When::Selection).action(Action::Mark(NoteMark::LetRing)),
            Noteheads => Entry::new("Noteheads…", G(Glyph::CROSS_HEAD), When::Selection).action(Action::Gallery(Gallery::Noteheads)),
            GhostNote => Entry::new("Notehead in brackets (ghost note)", T("(•)"), When::Selection).label("Ghost note").action(Action::Mark(NoteMark::Ghost)),
            NoStem => Entry::new("No stem", G(Glyph::STEMLESS), When::Selection).action(Action::Mark(NoteMark::NoStem)),
            Beam(0) => Entry::new("Begin a beam here", G(Glyph::BEAM_START), When::Selection).action(Action::Mark(NoteMark::Beam(BeamMode::Start))),
            Beam(1) => Entry::new("Join the beam from the note before", G(Glyph::BEAM_JOIN), When::Selection).label("Join beam").action(Action::Mark(NoteMark::Beam(BeamMode::Middle))),
            Beam(_) => Entry::new("No beam", G(Glyph::EIGHTH), When::Selection).action(Action::Mark(NoteMark::Beam(BeamMode::None))),
            KeyMap(p) => Entry::new(keymaps::of(p).name, I(Icon::Keyboard), When::Always).label(keymaps::of(p).label).toggle(),
            DurationCommits => Entry::new("Duration keys enter notes", I(Icon::Keyboard), When::Always).toggle(),

            // ---- Notations
            Clef => Entry::new("Clef", G(Glyph::TREBLE), When::Place).popover(Popover::Clef),
            KeySignature => Entry::new("Key signature", G(Glyph::SHARP), When::Place).popover(Popover::Key),
            TimeSignature => Entry::new("Time signature", G(Glyph::COMMON_TIME), When::Place).popover(Popover::Time),
            Barline => Entry::new("Bars and barlines…", G(Glyph::BARLINE), When::Place).label("Barlines").popover(Popover::Bars),
            Accent => Entry::new("Accent", G(Glyph::ACCENT), When::Editing).action(Action::Articulation(Articulation::Accent)).toggle(),
            Staccato => Entry::new("Staccato", G(Glyph::STACCATO), When::Editing).action(Action::Articulation(Articulation::Staccato)).toggle(),
            Tenuto => Entry::new("Tenuto", G(Glyph::TENUTO), When::Editing).action(Action::Articulation(Articulation::Tenuto)).toggle(),
            Marcato => Entry::new("Marcato", G(Glyph::MARCATO), When::Editing).action(Action::Articulation(Articulation::Marcato)).toggle(),
            Staccatissimo => Entry::new("Staccatissimo", G(Glyph::STACCATISSIMO), When::Editing).action(Action::Articulation(Articulation::Staccatissimo)).toggle(),
            Fermata => Entry::new("Fermata", G(Glyph::FERMATA), When::Editing).action(Action::Articulation(Articulation::Fermata)),
            BreathMark => Entry::new("Breath mark", G(Glyph::BREATH), When::Editing).action(Action::Articulation(Articulation::BreathMark)),
            Caesura => Entry::new("Caesura", G(Glyph::CAESURA), When::Editing).action(Action::Articulation(Articulation::Caesura)),
            Stress => Entry::new("Stressed note", G(Glyph::STRESS), When::Editing).label("Stress").action(Action::Articulation(Articulation::Stress)).toggle(),
            Unstress => Entry::new("Unstressed note", G(Glyph::UNSTRESS), When::Editing).label("Unstress").action(Action::Articulation(Articulation::Unstress)).toggle(),
            Scoop => Entry::new("Scoop", G(Glyph::SCOOP), When::Editing).action(Action::Articulation(Articulation::Scoop)),
            Plop => Entry::new("Plop", G(Glyph::PLOP), When::Editing).action(Action::Articulation(Articulation::Plop)),
            Fall => Entry::new("Fall", G(Glyph::FALL), When::Editing).action(Action::Articulation(Articulation::Fall)),
            Doit => Entry::new("Doit", G(Glyph::DOIT), When::Editing).action(Action::Articulation(Articulation::Doit)),
            MoreArticulations => Entry::new("More articulations…", G(Glyph::UP_BOW), When::Selection).label("More").action(Action::Gallery(Gallery::Articulations)),
            Tremolo(n) => {
                let strokes = [Glyph::TREMOLO_1, Glyph::TREMOLO_2, Glyph::TREMOLO_3, Glyph::TREMOLO_4, Glyph::TREMOLO_5];
                let name = if n == 1 { "Tremolo of 1 stroke".to_owned() } else { format!("Tremolo of {n} strokes") };
                Entry::new(name, G(strokes[usize::from(n.clamp(1, 5)) - 1]), When::Selection).action(Action::Mark(NoteMark::Strokes(n)))
            }
            TremoloWithNext => Entry::new("Tremolo with the next note", T("//"), When::Selection).label("With next").action(Action::Mark(NoteMark::TremoloWithNext)),
            BuzzRoll => Entry::new("Buzz roll", G(Glyph::BUZZ_ROLL), When::Selection).action(Action::Mark(NoteMark::Buzz)),
            Tremolos => Entry::new("Tremolo…", G(Glyph::TREMOLO_3), When::Editing).popover(Popover::Tremolos),
            Arpeggio(0) => Entry::new("Arpeggio", G(Glyph::ARPEGGIO), When::Selection).action(Action::Mark(NoteMark::Arpeggio(ArpeggioKind::Plain))),
            Arpeggio(1) => Entry::new("Arpeggio upwards", G(Glyph::ARPEGGIO_UP), When::Selection).action(Action::Mark(NoteMark::Arpeggio(ArpeggioKind::Up))),
            Arpeggio(2) => Entry::new("Arpeggio downwards", G(Glyph::ARPEGGIO_DOWN), When::Selection).action(Action::Mark(NoteMark::Arpeggio(ArpeggioKind::Down))),
            Arpeggio(_) => Entry::new("Not arpeggiated (bracket)", T("["), When::Selection).action(Action::Mark(NoteMark::Arpeggio(ArpeggioKind::Bracket))),
            Fingering => Entry::new("Fingering…", T("1 3"), When::Editing).popover(Popover::Fingerings),
            IrregularBar => Entry::new("Irregular bar…", T("3/8"), When::Place).popover(Popover::Bars),
            Slur => Entry::new("Slur", I(Icon::Slur), When::Selection).action(Action::Line(LineKind::Slur)),
            Ornaments => Entry::new("Ornaments…", T("tr"), When::Editing).popover(Popover::Ornaments),
            Holds => Entry::new("Holds and pauses…", G(Glyph::FERMATA), When::Editing).label("Holds").popover(Popover::Holds),
            Hairpin => Entry::new("Crescendo", I(Icon::Hairpin), When::Selection).label("Cresc.").action(Action::Line(LineKind::Crescendo)),
            Diminuendo => Entry::new("Diminuendo", I(Icon::Hairpin), When::Selection).label("Dim.").action(Action::Line(LineKind::Diminuendo)),
            Lines => Entry::new("Lines…", I(Icon::Hairpin), When::Selection).action(Action::Gallery(Gallery::Lines)),
            AddBar => Entry::new("Add bar at end", I(Icon::Plus), When::Place).action(Action::AddBar),
            InsertBar => Entry::new("Insert bar", I(Icon::ListPlus), When::Place).action(Action::InsertBar),
            DeleteBars => Entry::new("Delete bars", I(Icon::Trash2), When::Selection).action(Action::DeleteBars),
            Dynamic => Entry::new("Dynamic", G(Glyph::MEZZO_FORTE), When::Editing).popover(Popover::Dynamics),

            // ---- Text
            Lyrics => Entry::new("Lyrics", I(Icon::MicVocal), When::Editing).popover(Popover::Lyrics),
            ChordDiagram => Entry::new("Change Chord Diagram…", I(Icon::ChordDiagram), When::Own).label("Change diagram"),
            ChordSymbol => Entry::new("Chord Symbol", T("C7"), When::Editing).popover(Popover::Chords),
            Expression => Entry::new("Expression", I(Icon::Italic), When::Editing).popover(Popover::Dynamics),
            Technique => Entry::new("Technique", I(Icon::Hand), When::Editing).popover(Popover::Techniques),
            RehearsalMark => Entry::new("Rehearsal Mark", T("A"), When::Editing).label("Rehearsal").popover(Popover::RehearsalMark),
            Tempo => Entry::new("Tempo", I(Icon::Gauge), When::Place).popover(Popover::Tempo),
            StaffText => Entry::new("Staff text", I(Icon::Type), When::Place).popover(Popover::StaffText),
            SystemText => Entry::new("System text", I(Icon::Type), When::Place).popover(Popover::SystemText),
            Cue => Entry::new("Cue from instrument…", T("cue"), When::Place).label("Cue").popover(Popover::Cue),
            AddCueNotes => Entry::new("Add cue notes…", I(Icon::ListPlus), When::Own).label("Add to players"),
            TextStyles => Entry::later("Text styles", I(Icon::Type), "Text styles arrive with the page view in Phase 4"),

            // ---- Sections
            NewSection => Entry::new("New section", I(Icon::Section), When::Editing),
            LinkedRepeat => Entry::new("Linked repeat", I(Icon::LinkedRepeat), When::Entry),
            Duplicate => Entry::new("Duplicate", I(Icon::CopyPlus), When::Entry),
            MakeIndependent => Entry::new("Make independent", I(Icon::MakeIndependent), When::Own),
            AlternateEnding => Entry::new("Alternate ending", I(Icon::AlternateEnding), When::Entry),
            MakeEndings => Entry::new("Make alternate endings from bars", I(Icon::AlternateEnding), When::Own),
            TransposeUp => Entry::new("Transpose section up", I(Icon::TransposeSection), When::Section).label("Up"),
            TransposeDown => Entry::new("Transpose section down", I(Icon::TransposeSection), When::Section).label("Down"),
            SectionUp => Entry::new("Move section earlier", I(Icon::ArrowUp), When::Own).label("Earlier"),
            SectionDown => Entry::new("Move section later", I(Icon::ArrowDown), When::Own).label("Later"),
            RenameSection => Entry::new("Rename section", I(Icon::Pencil), When::Section).label("Rename"),
            Collapse => Entry::new("Collapse or expand section", I(Icon::ChevronUp), When::Section).label("Collapse"),
            DeleteSection => Entry::new("Delete section", I(Icon::Trash2), When::Entry).label("Delete"),
            Shelf => Entry::new("Go to Shelf", I(Icon::Shelf), When::Own).label("Shelf"),

            // ---- Play (Phase 3)
            Play => Entry::later("Play", I(Icon::Play), "Playback arrives in Phase 3"),
            Rewind => Entry::later("Back to start", I(Icon::SkipBack), "Playback arrives in Phase 3"),
            Mixer => Entry::later("Mixer", I(Icon::SlidersVertical), "Playback arrives in Phase 3"),
            MidiInput => Entry::later("MIDI input device", I(Icon::Piano), "Playback arrives in Phase 3").label("MIDI input"),

            // ---- View
            EditMode => Entry::new("Edit", I(Icon::Pencil), When::Always).toggle(),
            PreviewMode => Entry::new("Preview", I(Icon::Eye), When::Always).toggle(),
            ConcertPitch => Entry::new("Concert pitch", T("C"), When::Always).toggle(),
            ZoomIn => Entry::new("Zoom in", I(Icon::ZoomIn), When::Edit),
            ZoomOut => Entry::new("Zoom out", I(Icon::ZoomOut), When::Edit),
            Fit => Entry::new("Fit section", I(Icon::Scan), When::Edit).label("Fit"),
            Zoom100 => Entry::new("Zoom to 100%", T("1:1"), When::Edit).label("100%"),
            Panorama => Entry::new("Panorama (landscape)", I(Icon::Panorama), When::Always).label("Panorama").toggle(),
            Wrapped => Entry::new("Wrapped (portrait)", I(Icon::Wrapped), When::Always).label("Wrapped").toggle(),
            Device(0) => Entry::new("Phone", I(Icon::Smartphone), When::Always).toggle(),
            Device(1) => Entry::new("Tablet", I(Icon::Tablet), When::Always).toggle(),
            Device(_) => Entry::new("Desktop", I(Icon::Monitor), When::Always).toggle(),
            MultiBarRests => Entry::new("Multi-bar rests in parts", I(Icon::MultiBarRest), When::Always).label("Multi-bar rests").toggle(),
            ArrangementPanel => Entry::new("Arrangement panel", I(Icon::PanelLeft), When::Always).label("Arrangement").toggle(),
            InspectorPanel => Entry::new("Inspector", I(Icon::PanelRight), When::Always).toggle(),
            HidePanels => Entry::new("Hide panels", I(Icon::PanelTop), When::Always).label("Hide all").toggle(),
            Ribbon => Entry::new("Collapse ribbon", I(Icon::PanelTop), When::Always).label("Ribbon").toggle(),
            ThemeSystem => Entry::new("Theme: follow system", I(Icon::SunMoon), When::Always).label("System").toggle(),
            ThemeLight => Entry::new("Theme: light", I(Icon::Sun), When::Always).label("Light").toggle(),
            ThemeDark => Entry::new("Theme: dark", I(Icon::Moon), When::Always).label("Dark").toggle(),
            PageWhite => Entry::new("Page: white", I(Icon::FileText), When::Always).label("White").toggle(),
            PageDark => Entry::new("Page: dark", I(Icon::FileText), When::Always).label("Dark page").toggle(),
            PageSepia => Entry::new("Page: sepia", I(Icon::FileText), When::Always).label("Sepia").toggle(),
            Compact => Entry::new("Compact density", I(Icon::LayoutTemplate), When::Always).label("Compact").toggle(),

            // ---- Help
            Shortcuts => Entry::new("Keyboard shortcuts", I(Icon::Keyboard), When::Always),
            ReportBug => Entry::new("Report a bug", I(Icon::Bug), When::Always),
            About => Entry::new("About Notare", I(Icon::Info), When::Always),
        }
    }

    /// The command's name, as menus and the palette show it.
    pub fn name(self) -> String {
        self.entry().name.into_owned()
    }

    /// A short label for large ribbon buttons, where the full name is too long.
    pub fn label(self) -> String {
        let entry = self.entry();
        let label = entry
            .label
            .unwrap_or_else(|| entry.name.trim_end_matches('…'));
        label.to_owned()
    }

    /// What the command's button shows.
    pub fn face(self) -> Face {
        self.entry().face
    }

    /// When the command can run.
    pub fn when(self) -> When {
        self.entry().when
    }

    /// Whether the command's button shows that it is on.
    pub fn is_toggle(self) -> bool {
        self.entry().toggle
    }

    /// Why the command is not here yet, for commands a later phase adds.
    pub fn later(self) -> Option<&'static str> {
        match self.entry().does {
            Does::Later(why) => Some(why),
            _ => None,
        }
    }

    /// What a note input command asks the engine to do. The other commands
    /// are the window's ([`crate::app::Editor::run`]).
    pub fn action(self) -> Option<Action> {
        match self.entry().does {
            Does::Action(action) => Some(action),
            Does::Popover(popover) => Some(Action::Popover(popover)),
            Does::Window | Does::Later(_) => None,
        }
    }
}
