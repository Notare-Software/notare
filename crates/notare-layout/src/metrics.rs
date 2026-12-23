//! Font metrics the layout needs, generated from the bundled fonts by
//! `scripts/gen-metrics.py`. Do not edit by hand.
//!
//! Bravura values are in staff spaces at the normal size; Inter advances are
//! in em units (multiply by the font size).

#![allow(missing_docs)]

/// A SMuFL glyph: code point, advance width and bounding box (staff spaces, y up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphMetrics {
    pub codepoint: u32,
    pub advance: f32,
    /// South-west corner: (x, y), y up from the baseline.
    pub sw: (f32, f32),
    /// North-east corner.
    pub ne: (f32, f32),
}

pub const G_CLEF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE050,
    advance: 2.684,
    sw: (0.0, -2.632),
    ne: (2.684, 4.392),
};
pub const G_CLEF_8VA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE053,
    advance: 2.684,
    sw: (0.0, -2.632),
    ne: (2.684, 5.28),
};
pub const G_CLEF_8VB: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE052,
    advance: 2.656,
    sw: (0.0, -3.512),
    ne: (2.684, 4.392),
};
pub const C_CLEF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE05C,
    advance: 2.796,
    sw: (0.0, -2.024),
    ne: (2.796, 2.024),
};
pub const F_CLEF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE062,
    advance: 2.736,
    sw: (-0.02, -2.54),
    ne: (2.736, 1.048),
};
pub const F_CLEF_8VA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE065,
    advance: 2.736,
    sw: (-0.02, -2.54),
    ne: (2.736, 1.98),
};
pub const F_CLEF_8VB: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE064,
    advance: 2.736,
    sw: (-0.02, -2.976),
    ne: (2.736, 1.048),
};
pub const PERCUSSION_CLEF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE069,
    advance: 1.528,
    sw: (0.0, -1.0),
    ne: (1.528, 1.0),
};
pub const TAB_CLEF_6: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE06D,
    advance: 1.636,
    sw: (-0.012, -2.992),
    ne: (1.632, 3.056),
};
pub const TAB_CLEF_4: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE06E,
    advance: 1.084,
    sw: (-0.012, -2.032),
    ne: (1.088, 2.016),
};
pub const TIME_SIG_0: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE080,
    advance: 1.88,
    sw: (0.08, -1.0),
    ne: (1.8, 1.004),
};
pub const TIME_SIG_1: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE081,
    advance: 1.336,
    sw: (0.08, -1.0),
    ne: (1.256, 1.004),
};
pub const TIME_SIG_2: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE082,
    advance: 1.784,
    sw: (0.08, -1.028),
    ne: (1.704, 1.016),
};
pub const TIME_SIG_3: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE083,
    advance: 1.684,
    sw: (0.08, -1.004),
    ne: (1.604, 0.996),
};
pub const TIME_SIG_4: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE084,
    advance: 1.88,
    sw: (0.08, -1.0),
    ne: (1.8, 1.004),
};
pub const TIME_SIG_5: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE085,
    advance: 1.612,
    sw: (0.08, -1.004),
    ne: (1.532, 0.984),
};
pub const TIME_SIG_6: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE086,
    advance: 1.736,
    sw: (0.08, -0.996),
    ne: (1.656, 1.004),
};
pub const TIME_SIG_7: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE087,
    advance: 1.764,
    sw: (0.08, -1.0),
    ne: (1.684, 0.996),
};
pub const TIME_SIG_8: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE088,
    advance: 1.744,
    sw: (0.08, -1.036),
    ne: (1.664, 1.036),
};
pub const TIME_SIG_9: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE089,
    advance: 1.736,
    sw: (0.08, -0.996),
    ne: (1.656, 1.004),
};
pub const NOTEHEAD_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A0,
    advance: 2.396,
    sw: (0.0, -0.62),
    ne: (2.396, 0.62),
};
pub const NOTEHEAD_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A2,
    advance: 1.688,
    sw: (0.0, -0.5),
    ne: (1.688, 0.5),
};
pub const NOTEHEAD_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A3,
    advance: 1.18,
    sw: (0.0, -0.5),
    ne: (1.18, 0.5),
};
pub const NOTEHEAD_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A4,
    advance: 1.18,
    sw: (0.0, -0.5),
    ne: (1.18, 0.5),
};
pub const SLASH_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE102,
    advance: 3.92,
    sw: (0.0, -1.0),
    ne: (3.92, 1.0),
};
pub const SLASH_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE103,
    advance: 3.12,
    sw: (0.0, -1.0),
    ne: (3.12, 1.0),
};
pub const SLASH_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE101,
    advance: 2.124,
    sw: (0.0, -1.0),
    ne: (2.12, 1.0),
};
pub const AUGMENTATION_DOT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE1E7,
    advance: 0.4,
    sw: (0.0, -0.2),
    ne: (0.4, 0.2),
};
pub const FLAG_8TH_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE240,
    advance: 1.056,
    sw: (0.0, -3.24),
    ne: (1.056, 0.036),
};
pub const FLAG_8TH_DOWN: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE241,
    advance: 1.224,
    sw: (0.0, -0.056),
    ne: (1.224, 3.232),
};
pub const FLAG_16TH_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE242,
    advance: 1.116,
    sw: (0.0, -3.252),
    ne: (1.116, 0.008),
};
pub const FLAG_16TH_DOWN: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE243,
    advance: 1.168,
    sw: (0.0, -0.036),
    ne: (1.164, 3.248026),
};
pub const FLAG_32ND_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE244,
    advance: 1.048,
    sw: (0.0, -3.248),
    ne: (1.044, 0.596),
};
pub const FLAG_32ND_DOWN: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE245,
    advance: 1.096,
    sw: (0.0, -0.688),
    ne: (1.092, 3.248),
};
pub const FLAG_64TH_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE246,
    advance: 1.048,
    sw: (0.0, -3.248),
    ne: (1.044, 1.388),
};
pub const FLAG_64TH_DOWN: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE247,
    advance: 1.1,
    sw: (0.0, -1.504),
    ne: (1.092, 3.248),
};
pub const FLAG_128TH_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE248,
    advance: 1.036,
    sw: (0.0, -3.248),
    ne: (1.044, 2.132),
};
pub const FLAG_128TH_DOWN: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE249,
    advance: 1.1,
    sw: (0.0, -2.32),
    ne: (1.092, 3.248),
};
pub const FLAT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE260,
    advance: 0.904,
    sw: (0.0, -0.7),
    ne: (0.904, 1.756),
};
pub const NATURAL: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE261,
    advance: 0.672,
    sw: (0.0, -1.34),
    ne: (0.672, 1.364),
};
pub const SHARP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE262,
    advance: 0.996,
    sw: (0.0, -1.392),
    ne: (0.996, 1.4),
};
pub const DOUBLE_SHARP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE263,
    advance: 1.0,
    sw: (0.0, -0.5),
    ne: (0.988, 0.508),
};
pub const DOUBLE_FLAT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE264,
    advance: 1.652,
    sw: (0.0, -0.7),
    ne: (1.644, 1.748),
};
pub const PAREN_LEFT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE26A,
    advance: 0.564,
    sw: (0.0, -0.992),
    ne: (0.564, 0.988),
};
pub const PAREN_RIGHT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE26B,
    advance: 0.564,
    sw: (0.0, -0.992),
    ne: (0.564, 0.988),
};
pub const REST_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E2,
    advance: 0.504,
    sw: (0.0, 0.0),
    ne: (0.5, 1.0),
};
pub const REST_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E3,
    advance: 1.132,
    sw: (0.0, -0.54),
    ne: (1.128, 0.036),
};
pub const REST_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E4,
    advance: 1.132,
    sw: (0.0, -0.008),
    ne: (1.128, 0.568),
};
pub const REST_QUARTER: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E5,
    advance: 1.08,
    sw: (0.004, -1.5),
    ne: (1.08, 1.492),
};
pub const REST_8TH: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E6,
    advance: 1.0,
    sw: (0.0, -1.004),
    ne: (0.988, 0.696),
};
pub const REST_16TH: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E7,
    advance: 1.28,
    sw: (0.0, -2.0),
    ne: (1.28, 0.716),
};
pub const REST_32ND: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E8,
    advance: 1.452,
    sw: (0.0, -2.0),
    ne: (1.452, 1.704),
};
pub const REST_64TH: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4E9,
    advance: 1.696,
    sw: (0.0, -3.012),
    ne: (1.692, 1.72),
};
pub const REST_128TH: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4EA,
    advance: 1.94,
    sw: (0.0, -3.0),
    ne: (1.94, 2.756),
};
pub const ACCENT_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A0,
    advance: 1.356,
    sw: (0.0, 0.004),
    ne: (1.356, 0.98),
};
pub const ACCENT_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A1,
    advance: 1.356,
    sw: (0.0, -0.976),
    ne: (1.356, 0.0),
};
pub const STACCATO_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A2,
    advance: 0.336,
    sw: (0.0, 0.0),
    ne: (0.336, 0.336),
};
pub const STACCATO_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A3,
    advance: 0.336,
    sw: (0.0, -0.336),
    ne: (0.336, 0.0),
};
pub const TENUTO_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A4,
    advance: 1.352,
    sw: (-0.004, 0.0),
    ne: (1.352, 0.192),
};
pub const TENUTO_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A5,
    advance: 1.352,
    sw: (-0.004, -0.192),
    ne: (1.352, 0.0),
};
pub const STACCATISSIMO_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A6,
    advance: 0.408,
    sw: (0.004, -0.008),
    ne: (0.4, 1.172),
};
pub const STACCATISSIMO_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4A7,
    advance: 0.408,
    sw: (0.004, -1.18),
    ne: (0.4, 0.0),
};
pub const MARCATO_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4AC,
    advance: 0.944,
    sw: (-0.004, -0.004),
    ne: (0.94, 1.012),
};
pub const MARCATO_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4AD,
    advance: 0.944,
    sw: (-0.004, -1.016),
    ne: (0.94, 0.0),
};
pub const FERMATA_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4C0,
    advance: 2.42,
    sw: (0.012, -0.012),
    ne: (2.42, 1.316),
};
pub const FERMATA_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4C1,
    advance: 2.42,
    sw: (0.012, -1.328),
    ne: (2.42, 0.0),
};
pub const BREATH_MARK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4CE,
    advance: 0.612,
    sw: (0.004, 0.008),
    ne: (0.608, 1.004),
};
pub const CAESURA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4D1,
    advance: 1.54,
    sw: (0.0, -0.004),
    ne: (1.536, 2.128),
};
pub const DYNAMIC_P: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE520,
    advance: 1.46,
    sw: (-0.356, -0.568),
    ne: (1.464, 1.096),
};
pub const DYNAMIC_M: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE521,
    advance: 1.748,
    sw: (-0.08, -0.04),
    ne: (1.784, 1.096),
};
pub const DYNAMIC_F: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE522,
    advance: 1.456,
    sw: (-0.564, -0.608),
    ne: (1.456, 1.776),
};
pub const DYNAMIC_R: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE523,
    advance: 1.108,
    sw: (-0.08, 0.0),
    ne: (1.108, 1.096),
};
pub const DYNAMIC_S: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE524,
    advance: 0.916,
    sw: (0.0, -0.04),
    ne: (0.916, 1.092),
};
pub const DYNAMIC_Z: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE525,
    advance: 0.976,
    sw: (-0.12, -0.04),
    ne: (0.976, 1.072),
};
pub const DYNAMIC_N: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE526,
    advance: 1.232,
    sw: (-0.092, -0.04),
    ne: (1.232, 1.096),
};
pub const TUPLET_0: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE880,
    advance: 1.276,
    sw: (0.0, -0.032),
    ne: (1.272, 1.5),
};
pub const TUPLET_1: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE881,
    advance: 0.984,
    sw: (0.04, 0.0),
    ne: (1.024, 1.488),
};
pub const TUPLET_2: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE882,
    advance: 1.276,
    sw: (0.04, -0.024),
    ne: (1.316, 1.5),
};
pub const TUPLET_3: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE883,
    advance: 1.184,
    sw: (0.04, -0.032),
    ne: (1.224, 1.5),
};
pub const TUPLET_4: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE884,
    advance: 1.212,
    sw: (0.04, 0.0),
    ne: (1.252, 1.488),
};
pub const TUPLET_5: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE885,
    advance: 1.268,
    sw: (0.04, -0.032),
    ne: (1.308, 1.492),
};
pub const TUPLET_6: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE886,
    advance: 1.216,
    sw: (0.04, -0.032),
    ne: (1.256, 1.5),
};
pub const TUPLET_7: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE887,
    advance: 1.212,
    sw: (0.12, -0.016),
    ne: (1.332, 1.488),
};
pub const TUPLET_8: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE888,
    advance: 1.252,
    sw: (0.04, -0.032),
    ne: (1.292, 1.5),
};
pub const TUPLET_9: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE889,
    advance: 1.216,
    sw: (0.04, -0.032),
    ne: (1.256, 1.5),
};
pub const TUPLET_COLON: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE88A,
    advance: 0.444,
    sw: (0.04, 0.232),
    ne: (0.484, 1.072),
};
pub const OTTAVA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE510,
    advance: 1.544,
    sw: (0.0, -0.04),
    ne: (1.544, 1.852),
};
pub const OTTAVA_ALTA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE511,
    advance: 3.54,
    sw: (0.0, -0.04),
    ne: (3.54, 1.852),
};
pub const OTTAVA_BASSA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE512,
    advance: 3.356,
    sw: (0.0, -0.04),
    ne: (3.356, 1.852),
};
pub const OTTAVA_BASSA_BA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE513,
    advance: 3.5,
    sw: (0.0, -0.04),
    ne: (3.5, 1.852),
};
pub const QUINDICESIMA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE514,
    advance: 2.668,
    sw: (0.0, -0.04),
    ne: (2.668, 1.844),
};
pub const QUINDICESIMA_ALTA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE515,
    advance: 5.26,
    sw: (0.0, -0.04),
    ne: (5.26, 1.844),
};
pub const QUINDICESIMA_BASSA: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE516,
    advance: 5.14,
    sw: (0.0, -0.04),
    ne: (5.14, 1.844),
};
pub const BRACE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE000,
    advance: 0.28,
    sw: (0.0, -0.002531),
    ne: (0.277415, 4.00244),
};
pub const BRACKET_TOP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE003,
    advance: 1.876,
    sw: (0.0, 0.0),
    ne: (1.876, 1.18),
};
pub const BRACKET_BOTTOM: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE004,
    advance: 1.876,
    sw: (0.0, -1.18),
    ne: (1.876, 0.0),
};
pub const MET_NOTE_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE1D2,
    advance: 1.836,
    sw: (0.0, -0.5),
    ne: (1.836, 0.592),
};
pub const MET_NOTE_HALF_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE1D3,
    advance: 1.364,
    sw: (0.0, -0.564),
    ne: (1.364, 2.752),
};
pub const MET_NOTE_QUARTER_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE1D5,
    advance: 1.328,
    sw: (0.0, -0.564),
    ne: (1.328, 2.752),
};
pub const ORNAMENT_TRILL: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE566,
    advance: 2.084,
    sw: (0.0, -0.04),
    ne: (2.084, 1.56),
};
pub const WIGGLE_TRILL: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE59D,
    advance: 0.948,
    sw: (-0.144, 0.392),
    ne: (1.08, 0.836),
};
pub const PEDAL_PED: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE650,
    advance: 4.076,
    sw: (0.0, -0.032),
    ne: (4.076, 2.22),
};
pub const MET_NOTE_8TH_UP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE1D7,
    advance: 2.136,
    sw: (0.0, -0.564),
    ne: (2.132, 2.784),
};
pub const MET_AUGMENTATION_DOT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xECB7,
    advance: 0.4,
    sw: (0.0, -0.2),
    ne: (0.4, 0.2),
};
pub const STRESS_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4B6,
    advance: 0.94,
    sw: (0.0, 0.02),
    ne: (0.932, 0.948),
};
pub const STRESS_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4B7,
    advance: 0.952,
    sw: (0.016, -0.936),
    ne: (0.944, 0.0),
};
pub const UNSTRESS_ABOVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4B8,
    advance: 1.528,
    sw: (0.0, 0.0),
    ne: (1.528, 0.828),
};
pub const UNSTRESS_BELOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE4B9,
    advance: 1.532,
    sw: (0.004, -0.828),
    ne: (1.532, 0.0),
};
pub const SCOOP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE5D0,
    advance: 1.272,
    sw: (0.004, -1.492),
    ne: (1.28, 0.052),
};
pub const PLOP: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE5E0,
    advance: 1.172,
    sw: (0.004, -0.06),
    ne: (1.172, 1.488),
};
pub const FALL: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE5D7,
    advance: 1.172,
    sw: (0.004, -1.38),
    ne: (1.172, 0.168),
};
pub const DOIT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE5D4,
    advance: 1.272,
    sw: (0.004, -0.132),
    ne: (1.28, 1.412),
};
pub const MUTE_CLOSED: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE5E5,
    advance: 1.088,
    sw: (0.0, 0.0),
    ne: (1.088, 1.088),
};
pub const MUTE_OPEN: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE5E7,
    advance: 1.22,
    sw: (0.0, 0.0),
    ne: (1.216, 1.216),
};
pub const DOWN_BOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE610,
    advance: 1.248,
    sw: (0.0, 0.0),
    ne: (1.248, 1.272),
};
pub const UP_BOW: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE612,
    advance: 1.0,
    sw: (0.004, 0.004),
    ne: (0.996, 1.98),
};
pub const HARMONIC: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE614,
    advance: 0.8,
    sw: (0.0, 0.0),
    ne: (0.8, 0.8),
};
pub const SNAP_PIZZICATO: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE631,
    advance: 0.8,
    sw: (0.0, 0.0),
    ne: (0.8, 1.2),
};
pub const TIME_SIG_COMMON: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE08A,
    advance: 1.696,
    sw: (0.02, -0.996),
    ne: (1.696, 1.004),
};
pub const TIME_SIG_CUT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE08B,
    advance: 1.668,
    sw: (0.0, -1.436),
    ne: (1.672, 1.444),
};
pub const TIME_SIG_PLUS: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE08D,
    advance: 1.016,
    sw: (-0.004, -0.528),
    ne: (1.016, 0.492),
};
pub const CROSS_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A6,
    advance: 2.184,
    sw: (0.0, -0.62),
    ne: (2.184, 0.62),
};
pub const CROSS_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A7,
    advance: 1.508,
    sw: (0.0, -0.5),
    ne: (1.508, 0.5),
};
pub const CROSS_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A8,
    advance: 1.336,
    sw: (0.0, -0.5),
    ne: (1.336, 0.5),
};
pub const CROSS_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0A9,
    advance: 1.16,
    sw: (0.0, -0.5),
    ne: (1.16, 0.5),
};
pub const CIRCLE_CROSS_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0B0,
    advance: 1.688,
    sw: (0.0, -0.62),
    ne: (1.688, 0.62),
};
pub const CIRCLE_CROSS_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0B1,
    advance: 0.996,
    sw: (0.0, -0.5),
    ne: (0.996, 0.5),
};
pub const CIRCLE_CROSS_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0B2,
    advance: 1.0,
    sw: (0.0, -0.5),
    ne: (1.0, 0.5),
};
pub const CIRCLE_CROSS_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0B3,
    advance: 0.996,
    sw: (0.0, -0.5),
    ne: (0.996, 0.5),
};
pub const DIAMOND_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0D7,
    advance: 2.304,
    sw: (0.0, -0.62),
    ne: (2.304, 0.62),
};
pub const DIAMOND_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0D8,
    advance: 1.664,
    sw: (0.001, -0.564),
    ne: (1.666, 0.564),
};
pub const DIAMOND_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0D9,
    advance: 0.98,
    sw: (0.0, -0.564),
    ne: (0.98, 0.564),
};
pub const DIAMOND_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0DB,
    advance: 0.98,
    sw: (0.0, -0.564),
    ne: (0.98, 0.564),
};
pub const TRIANGLE_UP_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0BA,
    advance: 1.932,
    sw: (0.0, -0.62),
    ne: (1.932, 0.62),
};
pub const TRIANGLE_UP_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0BB,
    advance: 1.276,
    sw: (0.0, -0.5),
    ne: (1.276, 0.5),
};
pub const TRIANGLE_UP_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0BC,
    advance: 1.14,
    sw: (0.0, -0.5),
    ne: (1.14, 0.5),
};
pub const TRIANGLE_UP_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0BE,
    advance: 1.172,
    sw: (0.0, -0.5),
    ne: (1.172, 0.5),
};
pub const TRIANGLE_DOWN_BREVE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0C3,
    advance: 1.932,
    sw: (0.0, -0.62),
    ne: (1.932, 0.62),
};
pub const TRIANGLE_DOWN_WHOLE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0C4,
    advance: 1.276,
    sw: (0.0, -0.5),
    ne: (1.276, 0.5),
};
pub const TRIANGLE_DOWN_HALF: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0C5,
    advance: 1.14,
    sw: (0.0, -0.5),
    ne: (1.14, 0.5),
};
pub const TRIANGLE_DOWN_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0C7,
    advance: 1.168,
    sw: (0.0, -0.5),
    ne: (1.168, 0.5),
};
pub const SQUARE_WHITE: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0B8,
    advance: 1.252,
    sw: (0.0, -0.5),
    ne: (1.252, 0.5),
};
pub const SQUARE_BLACK: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0B9,
    advance: 1.252,
    sw: (0.0, -0.5),
    ne: (1.252, 0.5),
};
pub const HEAD_PAREN_LEFT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0F5,
    advance: 0.292,
    sw: (0.0, -0.724),
    ne: (0.436, 0.724),
};
pub const HEAD_PAREN_RIGHT: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE0F6,
    advance: 0.292,
    sw: (-0.144, -0.724),
    ne: (0.292, 0.724),
};
pub const TREMOLO_1: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE220,
    advance: 0.6,
    sw: (-0.6, -0.372),
    ne: (0.6, 0.376),
};
pub const TREMOLO_2: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE221,
    advance: 0.596,
    sw: (-0.604, -0.748),
    ne: (0.596, 0.748),
};
pub const TREMOLO_3: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE222,
    advance: 0.6,
    sw: (-0.6, -1.12),
    ne: (0.6, 1.112),
};
pub const TREMOLO_4: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE223,
    advance: 0.596,
    sw: (-0.6, -1.48),
    ne: (0.6, 1.496),
};
pub const TREMOLO_5: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE224,
    advance: 0.596,
    sw: (-0.604, -1.84),
    ne: (0.6, 1.88),
};
pub const BUZZ_ROLL: GlyphMetrics = GlyphMetrics {
    codepoint: 0xE22A,
    advance: 0.624,
    sw: (-0.62, -0.464),
    ne: (0.624, 0.464),
};
pub const FINGERING_0: GlyphMetrics = GlyphMetrics {
    codepoint: 0xED10,
    advance: 1.02,
    sw: (0.08, -0.004),
    ne: (0.94, 1.004),
};
pub const FINGERING_1: GlyphMetrics = GlyphMetrics {
    codepoint: 0xED11,
    advance: 0.628,
    sw: (0.08, 0.0),
    ne: (0.548, 1.016),
};
pub const FINGERING_2: GlyphMetrics = GlyphMetrics {
    codepoint: 0xED12,
    advance: 0.968,
    sw: (0.08, -0.012),
    ne: (0.888, 1.012),
};
pub const FINGERING_3: GlyphMetrics = GlyphMetrics {
    codepoint: 0xED13,
    advance: 0.9,
    sw: (0.08, 0.0),
    ne: (0.82, 1.008),
};
pub const FINGERING_4: GlyphMetrics = GlyphMetrics {
    codepoint: 0xED14,
    advance: 0.944,
    sw: (0.08, 0.004),
    ne: (0.864, 1.012),
};
pub const FINGERING_5: GlyphMetrics = GlyphMetrics {
    codepoint: 0xED15,
    advance: 0.9,
    sw: (0.08, 0.0),
    ne: (0.82, 1.032),
};

/// Inter regular advance widths in em, sorted by code point.
pub static INTER_REGULAR: &[(u32, f32)] = &[
    (0x0020, 0.2812),
    (0x0021, 0.2876),
    (0x0022, 0.4658),
    (0x0023, 0.6333),
    (0x0024, 0.6416),
    (0x0025, 0.9819),
    (0x0026, 0.644),
    (0x0027, 0.2998),
    (0x0028, 0.3647),
    (0x0029, 0.3647),
    (0x002A, 0.501),
    (0x002B, 0.6616),
    (0x002C, 0.2881),
    (0x002D, 0.46),
    (0x002E, 0.2881),
    (0x002F, 0.3604),
    (0x0030, 0.6309),
    (0x0031, 0.4067),
    (0x0032, 0.6099),
    (0x0033, 0.6177),
    (0x0034, 0.646),
    (0x0035, 0.5933),
    (0x0036, 0.6201),
    (0x0037, 0.5659),
    (0x0038, 0.6187),
    (0x0039, 0.6201),
    (0x003A, 0.2881),
    (0x003B, 0.3018),
    (0x003C, 0.6616),
    (0x003D, 0.6616),
    (0x003E, 0.6616),
    (0x003F, 0.5112),
    (0x0040, 0.9658),
    (0x0041, 0.6899),
    (0x0042, 0.6543),
    (0x0043, 0.7305),
    (0x0044, 0.7217),
    (0x0045, 0.6011),
    (0x0046, 0.5903),
    (0x0047, 0.7461),
    (0x0048, 0.7432),
    (0x0049, 0.2686),
    (0x004A, 0.5708),
    (0x004B, 0.6719),
    (0x004C, 0.5654),
    (0x004D, 0.9033),
    (0x004E, 0.7534),
    (0x004F, 0.7646),
    (0x0050, 0.6387),
    (0x0051, 0.7646),
    (0x0052, 0.6436),
    (0x0053, 0.6416),
    (0x0054, 0.6455),
    (0x0055, 0.7441),
    (0x0056, 0.6899),
    (0x0057, 0.9854),
    (0x0058, 0.6821),
    (0x0059, 0.6787),
    (0x005A, 0.6289),
    (0x005B, 0.3647),
    (0x005C, 0.3604),
    (0x005D, 0.3647),
    (0x005E, 0.4712),
    (0x005F, 0.4561),
    (0x0060, 0.3228),
    (0x0061, 0.5615),
    (0x0062, 0.6123),
    (0x0063, 0.5713),
    (0x0064, 0.6123),
    (0x0065, 0.583),
    (0x0066, 0.3701),
    (0x0067, 0.6133),
    (0x0068, 0.5913),
    (0x0069, 0.2422),
    (0x006A, 0.2422),
    (0x006B, 0.5488),
    (0x006C, 0.2422),
    (0x006D, 0.876),
    (0x006E, 0.5908),
    (0x006F, 0.5996),
    (0x0070, 0.6123),
    (0x0071, 0.6123),
    (0x0072, 0.3765),
    (0x0073, 0.5278),
    (0x0074, 0.3271),
    (0x0075, 0.5913),
    (0x0076, 0.562),
    (0x0077, 0.8184),
    (0x0078, 0.5459),
    (0x0079, 0.562),
    (0x007A, 0.5522),
    (0x007B, 0.4263),
    (0x007C, 0.3325),
    (0x007D, 0.4263),
    (0x007E, 0.6616),
    (0x2018, 0.2607),
    (0x2019, 0.2607),
    (0x201C, 0.4404),
    (0x201D, 0.4404),
    (0x2013, 0.5),
    (0x2014, 1.0),
    (0x2026, 0.8643),
    (0x00E9, 0.583),
    (0x00E8, 0.583),
    (0x00EA, 0.583),
    (0x00EB, 0.583),
    (0x00E1, 0.5615),
    (0x00E0, 0.5615),
    (0x00E2, 0.5615),
    (0x00E4, 0.5615),
    (0x00ED, 0.2422),
    (0x00F3, 0.5996),
    (0x00F6, 0.5996),
    (0x00FA, 0.5913),
    (0x00FC, 0.5913),
    (0x00F1, 0.5908),
    (0x00E7, 0.5713),
    (0x00C9, 0.6011),
    (0x00B0, 0.4556),
];

/// Inter bold advance widths in em, sorted by code point.
pub static INTER_BOLD: &[(u32, f32)] = &[
    (0x0020, 0.2368),
    (0x0021, 0.3379),
    (0x0022, 0.5518),
    (0x0023, 0.6489),
    (0x0024, 0.6548),
    (0x0025, 1.0156),
    (0x0026, 0.6719),
    (0x0027, 0.3389),
    (0x0028, 0.377),
    (0x0029, 0.377),
    (0x002A, 0.5591),
    (0x002B, 0.6787),
    (0x002C, 0.334),
    (0x002D, 0.4678),
    (0x002E, 0.334),
    (0x002F, 0.3882),
    (0x0030, 0.6743),
    (0x0031, 0.4312),
    (0x0032, 0.6299),
    (0x0033, 0.6455),
    (0x0034, 0.6763),
    (0x0035, 0.6221),
    (0x0036, 0.6494),
    (0x0037, 0.5815),
    (0x0038, 0.6509),
    (0x0039, 0.6494),
    (0x003A, 0.334),
    (0x003B, 0.3428),
    (0x003C, 0.6787),
    (0x003D, 0.6787),
    (0x003E, 0.6787),
    (0x003F, 0.5596),
    (0x0040, 1.0161),
    (0x0041, 0.7466),
    (0x0042, 0.6616),
    (0x0043, 0.7397),
    (0x0044, 0.7222),
    (0x0045, 0.6074),
    (0x0046, 0.5869),
    (0x0047, 0.7505),
    (0x0048, 0.7471),
    (0x0049, 0.2808),
    (0x004A, 0.5845),
    (0x004B, 0.7192),
    (0x004C, 0.5654),
    (0x004D, 0.9316),
    (0x004E, 0.7622),
    (0x004F, 0.7705),
    (0x0050, 0.6479),
    (0x0051, 0.7769),
    (0x0052, 0.6567),
    (0x0053, 0.6548),
    (0x0054, 0.6675),
    (0x0055, 0.7319),
    (0x0056, 0.7466),
    (0x0057, 1.0376),
    (0x0058, 0.7383),
    (0x0059, 0.731),
    (0x005A, 0.6641),
    (0x005B, 0.377),
    (0x005C, 0.3882),
    (0x005D, 0.377),
    (0x005E, 0.4868),
    (0x005F, 0.4761),
    (0x0060, 0.3652),
    (0x0061, 0.5806),
    (0x0062, 0.6304),
    (0x0063, 0.5884),
    (0x0064, 0.6304),
    (0x0065, 0.5957),
    (0x0066, 0.3979),
    (0x0067, 0.6318),
    (0x0068, 0.6226),
    (0x0069, 0.271),
    (0x006A, 0.271),
    (0x006B, 0.5801),
    (0x006C, 0.271),
    (0x006D, 0.9126),
    (0x006E, 0.6226),
    (0x006F, 0.6133),
    (0x0070, 0.6304),
    (0x0071, 0.6304),
    (0x0072, 0.4072),
    (0x0073, 0.5601),
    (0x0074, 0.3662),
    (0x0075, 0.6226),
    (0x0076, 0.5996),
    (0x0077, 0.8501),
    (0x0078, 0.5801),
    (0x0079, 0.6021),
    (0x007A, 0.5728),
    (0x007B, 0.4688),
    (0x007C, 0.3716),
    (0x007D, 0.4688),
    (0x007E, 0.6787),
    (0x2018, 0.3105),
    (0x2019, 0.3105),
    (0x201C, 0.54),
    (0x201D, 0.5317),
    (0x2013, 0.5),
    (0x2014, 1.0),
    (0x2026, 1.002),
    (0x00E9, 0.5957),
    (0x00E8, 0.5957),
    (0x00EA, 0.5957),
    (0x00EB, 0.5957),
    (0x00E1, 0.5806),
    (0x00E0, 0.5806),
    (0x00E2, 0.5806),
    (0x00E4, 0.5806),
    (0x00ED, 0.271),
    (0x00F3, 0.6133),
    (0x00F6, 0.6133),
    (0x00FA, 0.6226),
    (0x00FC, 0.6226),
    (0x00F1, 0.6226),
    (0x00E7, 0.5884),
    (0x00C9, 0.6074),
    (0x00B0, 0.4595),
];
