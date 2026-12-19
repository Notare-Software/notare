//! SMuFL code points used by the layout, and Chord Symbol text.
//!
//! Names follow the SMuFL glyph names (`noteheadBlack` becomes `NOTEHEAD_BLACK`).

#![allow(missing_docs)]

pub const G_CLEF: u32 = 0xE050;
pub const G_CLEF_8VB: u32 = 0xE052;
pub const C_CLEF: u32 = 0xE05C;
pub const F_CLEF: u32 = 0xE062;
pub const PERCUSSION_CLEF: u32 = 0xE069;

/// `timeSig0`; digits 1 to 9 follow it.
pub const TIME_SIG_0: u32 = 0xE080;

pub const NOTEHEAD_WHOLE: u32 = 0xE0A2;
pub const NOTEHEAD_HALF: u32 = 0xE0A3;
pub const NOTEHEAD_BLACK: u32 = 0xE0A4;

pub const AUGMENTATION_DOT: u32 = 0xE1E7;

pub const FLAG_8TH_UP: u32 = 0xE240;
pub const FLAG_8TH_DOWN: u32 = 0xE241;
pub const FLAG_16TH_UP: u32 = 0xE242;
pub const FLAG_16TH_DOWN: u32 = 0xE243;

pub const FLAT: u32 = 0xE260;
pub const NATURAL: u32 = 0xE261;
pub const SHARP: u32 = 0xE262;
pub const DOUBLE_SHARP: u32 = 0xE263;
pub const DOUBLE_FLAT: u32 = 0xE264;

pub const REST_WHOLE: u32 = 0xE4E3;
pub const REST_HALF: u32 = 0xE4E4;
pub const REST_QUARTER: u32 = 0xE4E5;
pub const REST_8TH: u32 = 0xE4E6;
pub const REST_16TH: u32 = 0xE4E7;

/// How a stored chord quality is written after the root.
pub fn chord_quality(quality: &str) -> &str {
    match quality {
        "maj" => "",
        "min" => "m",
        "min7" => "m7",
        "aug" => "+",
        other => other,
    }
}
