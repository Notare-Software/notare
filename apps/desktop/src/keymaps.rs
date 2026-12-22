//! What the window shows for each key map: its name, its window keys, the
//! shortcuts in menus and tooltips, its Keypad and its preferences. What the
//! note input keys do is the engine's (`notare_engine::input`).
//!
//! A key map is one file here with a [`KeyMap`] in it, listed in [`of`].

use notare_engine::input::{KeyPress, PadLayout, Profile};

use crate::commands::Cmd;

mod dorico;
mod finale;
mod sibelius;

/// A picture of the numeric keypad: rows top to bottom (Num Lock, / * -;
/// 7 8 9 +; 4 5 6; 1 2 3 Enter; 0 .).
pub type Grid = [[Option<Cmd>; 4]; 5];

/// What the floating Keypad shows.
pub enum Keypad {
    /// One grid for each layout, with tabs to choose between them.
    Layouts(fn(PadLayout) -> Grid),
    /// One grid, with a caption where the tabs would be.
    Single(&'static str, fn() -> Grid),
}

/// A key map, as the window presents it.
pub struct KeyMap {
    /// The name on buttons and in the ribbon's list.
    pub label: &'static str,
    /// The command that chooses it, as the Command palette lists it.
    pub name: &'static str,
    /// The window keys it binds (panels, the palette, Find, Fit, the undo
    /// history). Note input keys are the engine's
    /// ([`notare_engine::input::NoteInput::key`]).
    pub window_keys: fn() -> Vec<(KeyPress, Cmd)>,
    /// The shortcut shown for a note input command, as the user types it.
    pub shortcut: fn(Cmd) -> Option<String>,
    /// The floating Keypad.
    pub keypad: Keypad,
    /// The status bar's words when it is chosen.
    pub chosen: &'static str,
    /// A line about it in Preferences.
    pub hint: Option<&'static str>,
    /// Options only it has: the command that turns each on or off, and its
    /// words in Preferences.
    pub options: &'static [(Cmd, &'static str)],
}

/// A profile's key map.
pub fn of(profile: Profile) -> &'static KeyMap {
    match profile {
        Profile::Sibelius => &sibelius::SIBELIUS,
        Profile::FinaleSimple => &finale::FULL,
        Profile::FinaleLaptop => &finale::LAPTOP,
        Profile::Dorico => &dorico::DORICO,
    }
}

/// The window keys a profile binds.
pub fn window_keys(profile: Profile) -> Vec<(KeyPress, Cmd)> {
    (of(profile).window_keys)()
}
