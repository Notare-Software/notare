//! The messages the window sends to the editor.

use std::path::PathBuf;
use std::time::Instant;

use iced::Point;
use notare_engine::edit::InfoField;
use notare_engine::input::{KeyPress, Profile};
use notare_engine::templates::Template;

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

/// Every message the editor handles.
#[derive(Debug, Clone)]
pub enum Message {
    /// Mouse input on the canvas.
    Surface(SurfaceEvent),
    /// The window's scale factor.
    ScaleFactor(f32),
    /// A key the canvas did not take.
    Key(KeyPress),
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
    /// The open popover's field changed.
    TextInput(String),
    /// Return in the popover.
    TextSubmit,
    /// Close the popover.
    TextCancel,
    /// A row of the popover's list.
    PopoverPick(usize),
    /// Esc in a text field that floats over the window, which keeps the key
    /// to itself.
    FieldEscape,
    /// The modifier keys held.
    Modifiers(iced::keyboard::Modifiers),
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
