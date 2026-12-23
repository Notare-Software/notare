//! The interface icons: Lucide outlines (ISC, `icons/lucide/`) for general
//! commands and Notare's own (`icons/notare/`) on the same grid. Musical
//! buttons use Bravura glyphs instead; see [`Glyph`].

use iced::widget::svg;

/// An icon, compiled into the binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Lucide `arrow-down`.
    ArrowDown,
    /// Lucide `arrow-left-right`.
    ArrowLeftRight,
    /// Lucide `arrow-up`.
    ArrowUp,
    /// Lucide `bug`.
    Bug,
    /// Lucide `check`.
    Check,
    /// Lucide `chevron-down`.
    ChevronDown,
    /// Lucide `chevron-up`.
    ChevronUp,
    /// Lucide `clipboard-paste`.
    ClipboardPaste,
    /// Lucide `copy`.
    Copy,
    /// Lucide `copy-plus`.
    CopyPlus,
    /// Lucide `drum`.
    Drum,
    /// Lucide `eye`.
    Eye,
    /// Lucide `file-input`.
    FileInput,
    /// Lucide `file-output`.
    FileOutput,
    /// Lucide `file-plus`.
    FilePlus,
    /// Lucide `file-text`.
    FileText,
    /// Lucide `folder-open`.
    FolderOpen,
    /// Lucide `gauge`.
    Gauge,
    /// Lucide `grip-horizontal`.
    GripHorizontal,
    /// Lucide `hand`.
    Hand,
    /// Lucide `info`.
    Info,
    /// Lucide `italic`.
    Italic,
    /// Lucide `keyboard`.
    Keyboard,
    /// Lucide `layout-template`.
    LayoutTemplate,
    /// Lucide `list-minus`.
    ListMinus,
    /// Lucide `list-plus`.
    ListPlus,
    /// Lucide `log-out`.
    LogOut,
    /// Lucide `mic-vocal`.
    MicVocal,
    /// Lucide `monitor`.
    Monitor,
    /// Lucide `moon`.
    Moon,
    /// Lucide `panel-left`.
    PanelLeft,
    /// Lucide `panel-right`.
    PanelRight,
    /// Lucide `panel-top`.
    PanelTop,
    /// Lucide `pencil`.
    Pencil,
    /// Lucide `piano`.
    Piano,
    /// Lucide `play`.
    Play,
    /// Lucide `plus`.
    Plus,
    /// Lucide `redo-2`.
    Redo2,
    /// Lucide `save`.
    Save,
    /// Lucide `save-all`.
    SaveAll,
    /// Lucide `scan`.
    Scan,
    /// Lucide `scissors`.
    Scissors,
    /// Lucide `search`.
    Search,
    /// Lucide `settings`.
    Settings,
    /// Lucide `skip-back`.
    SkipBack,
    /// Lucide `sliders-vertical`.
    SlidersVertical,
    /// Lucide `smartphone`.
    Smartphone,
    /// Lucide `square-dashed`.
    SquareDashed,
    /// Lucide `sun`.
    Sun,
    /// Lucide `sun-moon`.
    SunMoon,
    /// Lucide `tablet`.
    Tablet,
    /// Lucide `text-cursor-input`.
    TextCursorInput,
    /// Lucide `trash-2`.
    Trash2,
    /// Lucide `type`.
    Type,
    /// Lucide `undo-2`.
    Undo2,
    /// Lucide `x`.
    X,
    /// Lucide `zoom-in`.
    ZoomIn,
    /// Lucide `zoom-out`.
    ZoomOut,
    /// Notare `alternate-ending`.
    AlternateEnding,
    /// Notare `chord-diagram`.
    ChordDiagram,
    /// Notare `hairpin`.
    Hairpin,
    /// Notare `keypad`.
    Keypad,
    /// Notare `linked-repeat`.
    LinkedRepeat,
    /// Notare `make-independent`.
    MakeIndependent,
    /// Notare `panorama`.
    Panorama,
    /// Notare `section`.
    Section,
    /// Notare `shelf`.
    Shelf,
    /// Notare `slur`.
    Slur,
    /// Notare `transpose-section`.
    TransposeSection,
    /// Notare `wrapped`.
    Wrapped,
    MultiBarRest,
}

impl Icon {
    /// The SVG source.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Icon::ArrowDown => include_bytes!("../icons/lucide/arrow-down.svg"),
            Icon::ArrowLeftRight => {
                include_bytes!("../icons/lucide/arrow-left-right.svg")
            }
            Icon::ArrowUp => include_bytes!("../icons/lucide/arrow-up.svg"),
            Icon::Bug => include_bytes!("../icons/lucide/bug.svg"),
            Icon::Check => include_bytes!("../icons/lucide/check.svg"),
            Icon::ChevronDown => include_bytes!("../icons/lucide/chevron-down.svg"),
            Icon::ChevronUp => include_bytes!("../icons/lucide/chevron-up.svg"),
            Icon::ClipboardPaste => include_bytes!("../icons/lucide/clipboard-paste.svg"),
            Icon::Copy => include_bytes!("../icons/lucide/copy.svg"),
            Icon::CopyPlus => include_bytes!("../icons/lucide/copy-plus.svg"),
            Icon::Drum => include_bytes!("../icons/lucide/drum.svg"),
            Icon::Eye => include_bytes!("../icons/lucide/eye.svg"),
            Icon::FileInput => include_bytes!("../icons/lucide/file-input.svg"),
            Icon::FileOutput => include_bytes!("../icons/lucide/file-output.svg"),
            Icon::FilePlus => include_bytes!("../icons/lucide/file-plus.svg"),
            Icon::FileText => include_bytes!("../icons/lucide/file-text.svg"),
            Icon::FolderOpen => include_bytes!("../icons/lucide/folder-open.svg"),
            Icon::Gauge => include_bytes!("../icons/lucide/gauge.svg"),
            Icon::GripHorizontal => include_bytes!("../icons/lucide/grip-horizontal.svg"),
            Icon::Hand => include_bytes!("../icons/lucide/hand.svg"),
            Icon::Info => include_bytes!("../icons/lucide/info.svg"),
            Icon::Italic => include_bytes!("../icons/lucide/italic.svg"),
            Icon::Keyboard => include_bytes!("../icons/lucide/keyboard.svg"),
            Icon::LayoutTemplate => include_bytes!("../icons/lucide/layout-template.svg"),
            Icon::ListMinus => include_bytes!("../icons/lucide/list-minus.svg"),
            Icon::ListPlus => include_bytes!("../icons/lucide/list-plus.svg"),
            Icon::LogOut => include_bytes!("../icons/lucide/log-out.svg"),
            Icon::MicVocal => include_bytes!("../icons/lucide/mic-vocal.svg"),
            Icon::Monitor => include_bytes!("../icons/lucide/monitor.svg"),
            Icon::Moon => include_bytes!("../icons/lucide/moon.svg"),
            Icon::PanelLeft => include_bytes!("../icons/lucide/panel-left.svg"),
            Icon::PanelRight => include_bytes!("../icons/lucide/panel-right.svg"),
            Icon::PanelTop => include_bytes!("../icons/lucide/panel-top.svg"),
            Icon::Pencil => include_bytes!("../icons/lucide/pencil.svg"),
            Icon::Piano => include_bytes!("../icons/lucide/piano.svg"),
            Icon::Play => include_bytes!("../icons/lucide/play.svg"),
            Icon::Plus => include_bytes!("../icons/lucide/plus.svg"),
            Icon::Redo2 => include_bytes!("../icons/lucide/redo-2.svg"),
            Icon::Save => include_bytes!("../icons/lucide/save.svg"),
            Icon::SaveAll => include_bytes!("../icons/lucide/save-all.svg"),
            Icon::Scan => include_bytes!("../icons/lucide/scan.svg"),
            Icon::Scissors => include_bytes!("../icons/lucide/scissors.svg"),
            Icon::Search => include_bytes!("../icons/lucide/search.svg"),
            Icon::Settings => include_bytes!("../icons/lucide/settings.svg"),
            Icon::SkipBack => include_bytes!("../icons/lucide/skip-back.svg"),
            Icon::SlidersVertical => include_bytes!("../icons/lucide/sliders-vertical.svg"),
            Icon::Smartphone => include_bytes!("../icons/lucide/smartphone.svg"),
            Icon::SquareDashed => include_bytes!("../icons/lucide/square-dashed.svg"),
            Icon::Sun => include_bytes!("../icons/lucide/sun.svg"),
            Icon::SunMoon => include_bytes!("../icons/lucide/sun-moon.svg"),
            Icon::Tablet => include_bytes!("../icons/lucide/tablet.svg"),
            Icon::TextCursorInput => include_bytes!("../icons/lucide/text-cursor-input.svg"),
            Icon::Trash2 => include_bytes!("../icons/lucide/trash-2.svg"),
            Icon::Type => include_bytes!("../icons/lucide/type.svg"),
            Icon::Undo2 => include_bytes!("../icons/lucide/undo-2.svg"),
            Icon::X => include_bytes!("../icons/lucide/x.svg"),
            Icon::ZoomIn => include_bytes!("../icons/lucide/zoom-in.svg"),
            Icon::ZoomOut => include_bytes!("../icons/lucide/zoom-out.svg"),
            Icon::AlternateEnding => include_bytes!("../icons/notare/alternate-ending.svg"),
            Icon::ChordDiagram => include_bytes!("../icons/notare/chord-diagram.svg"),
            Icon::Hairpin => include_bytes!("../icons/notare/hairpin.svg"),
            Icon::Keypad => include_bytes!("../icons/notare/keypad.svg"),
            Icon::LinkedRepeat => include_bytes!("../icons/notare/linked-repeat.svg"),
            Icon::MakeIndependent => include_bytes!("../icons/notare/make-independent.svg"),
            Icon::Panorama => include_bytes!("../icons/notare/panorama.svg"),
            Icon::Section => include_bytes!("../icons/notare/section.svg"),
            Icon::Shelf => include_bytes!("../icons/notare/shelf.svg"),
            Icon::Slur => include_bytes!("../icons/notare/slur.svg"),
            Icon::TransposeSection => include_bytes!("../icons/notare/transpose-section.svg"),
            Icon::MultiBarRest => include_bytes!("../icons/notare/multi-bar-rest.svg"),
            Icon::Wrapped => include_bytes!("../icons/notare/wrapped.svg"),
        }
    }

    /// A handle for Iced's svg widget.
    pub fn handle(self) -> svg::Handle {
        svg::Handle::from_memory(self.bytes())
    }
}

/// A Bravura (SMuFL) glyph used as a button face, so the button shows exactly
/// what the score will draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Glyph(pub char);

impl Glyph {
    /// Whole note.
    pub const WHOLE: Glyph = Glyph('\u{E1D2}');
    /// Half note, stem up.
    pub const HALF: Glyph = Glyph('\u{E1D3}');
    /// Quarter note, stem up.
    pub const QUARTER: Glyph = Glyph('\u{E1D5}');
    /// Eighth note, stem up.
    pub const EIGHTH: Glyph = Glyph('\u{E1D7}');
    /// 16th note, stem up.
    pub const SIXTEENTH: Glyph = Glyph('\u{E1D9}');
    /// 32nd note, stem up.
    pub const THIRTY_SECOND: Glyph = Glyph('\u{E1DB}');
    /// Augmentation dot.
    pub const DOT: Glyph = Glyph('\u{E1E7}');
    /// Quarter rest.
    pub const REST: Glyph = Glyph('\u{E4E5}');
    /// Natural.
    pub const NATURAL: Glyph = Glyph('\u{E261}');
    /// Sharp.
    pub const SHARP: Glyph = Glyph('\u{E262}');
    /// Flat.
    pub const FLAT: Glyph = Glyph('\u{E260}');
    /// Tie (text-based tie between two notes).
    pub const TIE: Glyph = Glyph('\u{E1FD}');
    /// Triplet bracket number.
    pub const TRIPLET: Glyph = Glyph('\u{E883}');
    /// Acciaccatura, stem up.
    pub const GRACE: Glyph = Glyph('\u{E560}');
    /// Accent above.
    pub const ACCENT: Glyph = Glyph('\u{E4A0}');
    /// Staccato above.
    pub const STACCATO: Glyph = Glyph('\u{E4A2}');
    /// Tenuto above.
    pub const TENUTO: Glyph = Glyph('\u{E4A4}');
    /// Treble clef.
    pub const TREBLE: Glyph = Glyph('\u{E050}');
    /// Common time.
    pub const COMMON_TIME: Glyph = Glyph('\u{E08A}');
    /// Single barline.
    pub const BARLINE: Glyph = Glyph('\u{E030}');
    /// mf.
    pub const MEZZO_FORTE: Glyph = Glyph('\u{E52D}');
    /// 64th note.
    pub const SIXTY_FOURTH: Glyph = Glyph('\u{E1DD}');
    /// 128th note.
    pub const HUNDRED_TWENTY_EIGHTH: Glyph = Glyph('\u{E1DF}');
    /// Breve.
    pub const BREVE: Glyph = Glyph('\u{E1D0}');
    /// Whole (bar) rest.
    pub const BAR_REST: Glyph = Glyph('\u{E4E3}');
    /// Appoggiatura (unslashed grace note).
    pub const APPOGGIATURA: Glyph = Glyph('\u{E562}');
    /// Marcato.
    pub const MARCATO: Glyph = Glyph('\u{E4AC}');
    /// Staccatissimo.
    pub const STACCATISSIMO: Glyph = Glyph('\u{E4A6}');
    /// Fermata.
    pub const FERMATA: Glyph = Glyph('\u{E4C0}');
    /// Breath mark.
    pub const BREATH: Glyph = Glyph('\u{E4CE}');
    /// Caesura.
    pub const CAESURA: Glyph = Glyph('\u{E4D1}');

    /// Cross notehead.
    pub const CROSS_HEAD: Glyph = Glyph('\u{E0A9}');
    /// A notehead alone.
    pub const STEMLESS: Glyph = Glyph('\u{E0A4}');
    /// A beam that begins.
    pub const BEAM_START: Glyph = Glyph('\u{E1F3}');
    /// A beam that goes on.
    pub const BEAM_JOIN: Glyph = Glyph('\u{E1F8}');
    /// Stressed.
    pub const STRESS: Glyph = Glyph('\u{E4B6}');
    /// Unstressed.
    pub const UNSTRESS: Glyph = Glyph('\u{E4B8}');
    /// Up-bow.
    pub const UP_BOW: Glyph = Glyph('\u{E612}');
    /// Tremolo, one stroke.
    pub const TREMOLO_1: Glyph = Glyph('\u{E220}');
    /// Tremolo, two strokes.
    pub const TREMOLO_2: Glyph = Glyph('\u{E221}');
    /// Tremolo, three strokes.
    pub const TREMOLO_3: Glyph = Glyph('\u{E222}');
    /// Tremolo, four strokes.
    pub const TREMOLO_4: Glyph = Glyph('\u{E223}');
    /// Tremolo, five strokes.
    pub const TREMOLO_5: Glyph = Glyph('\u{E224}');
    /// Buzz roll.
    pub const BUZZ_ROLL: Glyph = Glyph('\u{E22A}');
    /// Scoop.
    pub const SCOOP: Glyph = Glyph('\u{E5D0}');
    /// Plop.
    pub const PLOP: Glyph = Glyph('\u{E5E0}');
    /// Fall.
    pub const FALL: Glyph = Glyph('\u{E5D7}');
    /// Doit.
    pub const DOIT: Glyph = Glyph('\u{E5D4}');
    /// Arpeggio.
    pub const ARPEGGIO: Glyph = Glyph('\u{E63C}');
    /// Arpeggio upwards.
    pub const ARPEGGIO_UP: Glyph = Glyph('\u{E634}');
    /// Arpeggio downwards.
    pub const ARPEGGIO_DOWN: Glyph = Glyph('\u{E635}');

    /// How large the glyph is drawn relative to a button face, so that
    /// small marks (dots, articulations) read and tall ones (clefs, barlines)
    /// fit.
    pub fn scale(self) -> f32 {
        match self {
            Glyph::DOT | Glyph::STACCATO => 2.2,
            Glyph::ACCENT | Glyph::TENUTO | Glyph::STACCATISSIMO | Glyph::MARCATO => 1.5,
            Glyph::STRESS | Glyph::UNSTRESS | Glyph::UP_BOW => 1.5,
            Glyph::BREATH | Glyph::CAESURA => 1.2,
            Glyph::TIE => 1.4,
            Glyph::TREBLE => 0.5,
            Glyph::BARLINE => 0.55,
            Glyph::COMMON_TIME | Glyph::SHARP | Glyph::FLAT | Glyph::NATURAL => 0.9,
            Glyph::REST => 1.1,
            Glyph::WHOLE => 1.3,
            _ => 1.0,
        }
    }
}

/// The Notare logo files from `design/logo/`, drawn in their own colors.
pub mod brand {
    use iced::widget::svg;

    /// The N mark, flat version for small sizes.
    pub fn mark() -> svg::Handle {
        svg::Handle::from_memory(
            include_bytes!("../../../design/logo/notare-logo-n-small.svg").as_slice(),
        )
    }

    /// The full logo for light or dark backgrounds.
    pub fn logo(dark: bool) -> svg::Handle {
        if dark {
            svg::Handle::from_memory(
                include_bytes!("../../../design/logo/notare-logo-dark.svg").as_slice(),
            )
        } else {
            svg::Handle::from_memory(
                include_bytes!("../../../design/logo/notare-logo.svg").as_slice(),
            )
        }
    }

    /// The window icon (the Linux 512 px PNG).
    pub fn window_icon() -> Option<iced::window::Icon> {
        iced::window::icon::from_file_data(
            include_bytes!("../../../design/icons/linux/notare-512.png"),
            None,
        )
        .ok()
    }
}
