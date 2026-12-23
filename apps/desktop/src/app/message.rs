//! The messages the window sends to the editor.

use std::path::PathBuf;
use std::time::Instant;

use iced::Point;
use notare_engine::edit::{InfoField, TabView};
use notare_engine::input::{KeyPress, Profile};
use notare_engine::templates::Template;
use notare_model::{Notehead, StemDirection};

use super::{Mode, Panel};
use crate::commands::Cmd;
use crate::shell::Tab;
use crate::surface::SurfaceEvent;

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

/// Every message the editor handles, grouped by what it is about. Each group
/// is handled in one file of [`crate::app`].
#[derive(Debug, Clone)]
pub enum Message {
    /// Mouse input on the canvas.
    Surface(SurfaceEvent),
    /// A key the canvas did not take.
    Key(KeyPress),
    /// Edit or Preview.
    Mode(Mode),
    /// The smoke test's screenshot.
    Smoke(iced::window::Screenshot),
    /// A command from the ribbon, a menu, the Keypad or the palette.
    Run(Cmd),
    /// Files.
    File(FileMessage),
    /// Note input, its key map, and undo.
    Input(InputMessage),
    /// The arrangement and the selected section.
    Section(SectionMessage),
    /// Score info, instruments and views.
    Score(ScoreMessage),
    /// The Chord Diagram dialog.
    Diagram(DiagramMessage),
    /// The list of drums and the Drum map dialog.
    Drums(DrumMessage),
    /// The Add Cue Notes dialog.
    Cues(CueMessage),
    /// What Preview shows.
    Preview(PreviewMessage),
    /// The open popover.
    Popover(PopoverMessage),
    /// What floats over the window: the palette, lists, the Find bar and
    /// toasts.
    Overlay(OverlayMessage),
    /// Zoom.
    Zoom(ZoomMessage),
    /// The window: its panels, its size and the system it runs on.
    Window(WindowMessage),
}

/// Files.
#[derive(Debug, Clone)]
pub enum FileMessage {
    /// New score.
    New(Template),
    /// Open a file.
    Open,
    /// Open a recent file.
    OpenRecent(PathBuf),
    /// Save.
    Save,
    /// Save under a new name.
    SaveAs,
}

/// Note input, its key map, and undo.
#[derive(Debug, Clone)]
pub enum InputMessage {
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Start or stop note input.
    Toggle,
    /// Voice 1 to 4.
    Voice(usize),
    /// Insert (true) or Overwrite.
    InsertMode(bool),
    /// Instrument pitch (true) or Concert Pitch.
    InstrumentPitch(bool),
    /// The key map.
    Profile(Profile),
    /// The Keypad's layout.
    KeypadLayout(notare_engine::input::PadLayout),
}

/// The arrangement and the selected section.
#[derive(Debug, Clone)]
pub enum SectionMessage {
    /// Select an arrangement entry (and scroll to it).
    SelectEntry(usize),
    /// Select a block on the board (a section header).
    SelectBlock(usize),
    /// Act on the selected entry.
    Entry(EntryAction),
    /// The new section name field.
    NewName(String),
    /// Add a section after the selected entry.
    Add,
    /// The section name field.
    Name(String),
    /// Apply the section name field.
    SubmitName,
    /// Section key, in fifths.
    Key(i8),
    /// Section time signature.
    Time(u32, u32),
    /// The tempo fields.
    TempoBpm(String),
    /// The tempo text field.
    TempoText(String),
    /// Apply the tempo fields.
    SubmitTempo,
    /// Section pick-up as a fraction of a whole note (0 for none).
    Pickup(i64, i64),
    /// Transpose the selected section.
    Transpose(i32),
    /// Show or hide an instrument in the selected section.
    ToggleHidden(String),
    /// Collapse or expand the selected section.
    ToggleCollapsed,
}

/// Score info, instruments and views.
#[derive(Debug, Clone)]
pub enum ScoreMessage {
    /// Score info.
    Info(InfoField, String),
    /// Add an instrument by name.
    AddInstrument(String),
    /// Remove an instrument.
    RemoveInstrument(String),
    /// Show an instrument as notation, tab or both.
    Staves(String, TabView),
    /// Tune an instrument by its strings, from the lowest: `E2 A2 D3`.
    Tuning(String, String),
    /// The fret an instrument's capo is on.
    Capo(String, u8),
    /// The field for an instrument's strings changed.
    TuningText(String, String),
    /// Show or hide an instrument's Chord Diagrams.
    Diagrams(String, bool),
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
}

/// The Chord Diagram dialog. Strings are counted from 0 for string 1.
#[derive(Debug, Clone)]
pub enum DiagramMessage {
    /// Open the dialog for the selected Chord Symbol.
    Edit,
    /// Make the shape for another instrument.
    Instrument(String),
    /// Pick one of the shapes offered.
    Pick(usize),
    /// Put a finger on a string at a fret, or take it off.
    Fret(usize, u8),
    /// Make a string open, or not played.
    Nut(usize),
    /// Move the fretboard up or down the neck.
    Neck(i8),
    /// Lay a finger across the lowest fret.
    Barre(bool),
    /// Use the shape for every symbol of the chord.
    Everywhere(bool),
    /// Save the shape and close the dialog.
    Save,
    /// Close the dialog and change nothing.
    Cancel,
}

/// The list of drums beside the canvas and the Drum map dialog. The numbers
/// are rows of the dialog.
#[derive(Debug, Clone)]
pub enum DrumMessage {
    /// Enter a drum at the caret.
    Enter(String),
    /// Open the dialog for the staff with the caret or selection.
    Edit,
    /// Add a drum.
    Add,
    /// Remove a drum.
    Remove(usize),
    /// Rename a drum.
    Name(usize, String),
    /// Write a drum on another line or space.
    Position(usize, i8),
    /// Change a drum's notehead; `None` is the usual one.
    Head(usize, Option<Notehead>),
    /// Change the way a drum's stem points; `None` is automatic.
    Stem(usize, Option<StemDirection>),
    /// Change a drum's General MIDI sound.
    Sound(usize, Option<u8>),
    /// Save the drum map and close the dialog.
    Save,
    /// Close the dialog and change nothing.
    Cancel,
}

/// The Add Cue Notes dialog.
#[derive(Debug, Clone)]
pub enum CueMessage {
    /// Open it for the selected music.
    Open,
    /// Tick a player, or take the tick off.
    Tick(usize, bool),
    /// Add the cues and close.
    Save,
    /// Close it.
    Cancel,
}

/// What Preview shows.
#[derive(Debug, Clone)]
pub enum PreviewMessage {
    /// Preview target.
    Target(Option<String>),
    /// Preview transpose by a half step.
    Transpose(i32),
    /// Preview device.
    Device(usize),
    /// Multi-bar rests in Preview.
    MultiBarRests(bool),
    /// Preview orientation.
    Landscape(bool),
}

/// The open popover.
#[derive(Debug, Clone)]
pub enum PopoverMessage {
    /// The open popover's field changed.
    Input(String),
    /// Return in the popover.
    Submit,
    /// Close the popover.
    Cancel,
    /// A row of the popover's list.
    Pick(usize),
}

/// What floats over the window: the palette, lists, the Find bar and
/// toasts.
#[derive(Debug, Clone)]
pub enum OverlayMessage {
    /// The Command palette's search field.
    PaletteQuery(String),
    /// Move the palette's highlight.
    PaletteMove(i32),
    /// Run the highlighted palette command.
    PaletteSubmit,
    /// Run a palette row.
    PalettePick(Cmd),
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
    /// Show or hide About.
    About(bool),
    /// Close the palette, a dialog, the Start page or a context menu.
    Dismiss,
    /// Esc in a text field that floats over the window, which keeps the key
    /// to itself.
    FieldEscape,
    /// Time passes (toasts expire).
    Tick(Instant),
    /// Close a toast.
    CloseToast(u64),
    /// Undo from a toast.
    ToastUndo(u64),
}

/// Zoom.
#[derive(Debug, Clone)]
pub enum ZoomMessage {
    /// Zoom by a factor.
    By(f32),
    /// Fit the board's width.
    FitWidth,
    /// Fit the selected section.
    FitSection,
}

/// The window: its panels, its size and the system it runs on.
#[derive(Debug, Clone)]
pub enum WindowMessage {
    /// The left panel's tab.
    Panel(Panel),
    /// The ribbon's tab.
    RibbonTab(Tab),
    /// Start dragging the Keypad or a panel edge.
    DragStart(DragTarget),
    /// The pointer moved, window coordinates.
    Pointer(Point),
    /// The mouse button went up.
    DragEnd,
    /// The window's scale factor.
    ScaleFactor(f32),
    /// The modifier keys held.
    Modifiers(iced::keyboard::Modifiers),
    /// The system's light or dark setting.
    SystemDark(bool),
    /// Force CPU rendering, next start.
    ForceCpu(bool),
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
