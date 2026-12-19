//! Chord Symbol text and dynamics. Glyph code points and metrics are in
//! [`crate::metrics`].

use crate::metrics::{self as m, GlyphMetrics};

/// How a stored chord quality is written after the root.
pub fn chord_quality(quality: &str) -> &str {
    match quality {
        "maj" => "",
        "min" => "m",
        "min7" => "m7",
        "aug" => "+",
        "dim" => "°",
        "dim7" => "°7",
        "halfDim7" => "m7b5",
        other => other,
    }
}

/// The music-font glyphs for a word of dynamic letters (`mf`, `sfz`, `fp`),
/// or `None` if the word has other letters.
pub fn dynamic_glyphs(word: &str) -> Option<Vec<GlyphMetrics>> {
    if word.is_empty() {
        return None;
    }
    word.chars()
        .map(|c| match c {
            'p' => Some(m::DYNAMIC_P),
            'm' => Some(m::DYNAMIC_M),
            'f' => Some(m::DYNAMIC_F),
            'r' => Some(m::DYNAMIC_R),
            's' => Some(m::DYNAMIC_S),
            'z' => Some(m::DYNAMIC_Z),
            'n' => Some(m::DYNAMIC_N),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamics() {
        assert_eq!(dynamic_glyphs("mf").unwrap().len(), 2);
        assert!(dynamic_glyphs("sub.").is_none());
        assert!(dynamic_glyphs("dolce").is_none());
    }
}
