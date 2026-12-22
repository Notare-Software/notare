//! The key maps to choose from, and the questions each one answers besides
//! what its keys do. Every `match` here names each profile, so the compiler
//! points at what a new key map has to decide.

use super::*;

/// Which key map is in use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
    /// Sibelius: N starts input, the numeric Keypad picks durations and
    /// accidentals, A to G type notes, 1 to 9 add intervals.
    #[default]
    Sibelius,
    /// Finale Simple Entry, Full keyboard: the numeric keypad picks
    /// durations, A to G type notes, 1 to 8 add intervals.
    FinaleSimple,
    /// Finale Simple Entry, Laptop Set: 0 to 8 pick durations and F2 to F8
    /// add intervals.
    FinaleLaptop,
}

/// What a key is for, as far as protecting music that can't change goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyUse {
    /// Moves the caret or the selection, or stops input.
    Navigates,
    /// Types lyrics, which a linked repeat has of its own.
    Lyrics,
    /// Anything else: it may change the music.
    Edits,
}

impl Profile {
    /// Every profile, in menu order.
    pub const ALL: [Profile; 3] = [
        Profile::Sibelius,
        Profile::FinaleSimple,
        Profile::FinaleLaptop,
    ];

    /// The profile's name in the preferences file. Never change one.
    pub fn id(self) -> &'static str {
        match self {
            Profile::Sibelius => "sibelius",
            Profile::FinaleSimple => "finale",
            Profile::FinaleLaptop => "finale-laptop",
        }
    }

    /// The profile with this [`Profile::id`].
    pub fn from_id(id: &str) -> Option<Profile> {
        Profile::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Whether accidentals, dots, grace notes and tuplets are chosen for the
    /// next note during input, as in Sibelius. Otherwise they change the
    /// note just typed, as in Finale.
    pub(super) fn marks_next_note(self) -> bool {
        match self {
            Profile::Sibelius => true,
            Profile::FinaleSimple | Profile::FinaleLaptop => false,
        }
    }

    /// The key that turns note input on and off, if the key map has one.
    pub fn input_key(self) -> Option<KeyPress> {
        match self {
            Profile::Sibelius => Some(KeyPress::plain(KeyCode::Letter('n'))),
            // N is the natural sign; choosing a duration starts input.
            Profile::FinaleSimple | Profile::FinaleLaptop => None,
        }
    }

    /// Whether a key turns note input on by itself and then does its own
    /// job, as Finale's duration keys do.
    pub fn starts_input(self, key: KeyPress) -> bool {
        let m = key.mods;
        let plain = !m.alt && !m.command && !m.shift;
        let all = m.alt && m.command && m.shift;
        match self {
            Profile::Sibelius => false,
            Profile::FinaleSimple => match key.code {
                KeyCode::Pad(PadKey::Digit(1..=8)) => plain,
                KeyCode::Digit(0..=8) => all,
                _ => false,
            },
            Profile::FinaleLaptop => matches!(key.code, KeyCode::Digit(0..=8)) && (plain || all),
        }
    }

    /// What a key is for, so the editor can refuse the ones that would
    /// change a linked repeat or a read-only file.
    pub fn key_use(self, key: KeyPress) -> KeyUse {
        use KeyCode::*;
        match key.code {
            Left | Right | Escape => return KeyUse::Navigates,
            Letter('l') if key.mods.command => return KeyUse::Lyrics,
            _ => {}
        }
        match self {
            // Tab selects the next object.
            Profile::Sibelius if key.code == Tab => KeyUse::Navigates,
            // Finale's Tab types a rest.
            Profile::Sibelius | Profile::FinaleSimple | Profile::FinaleLaptop => KeyUse::Edits,
        }
    }
}
