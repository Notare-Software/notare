//! Text measurement with the bundled Inter metrics, so lyrics, Chord Symbols
//! and tempo marks get room without the renderers measuring anything.

use crate::metrics::{GlyphMetrics, INTER_BOLD, INTER_REGULAR};

/// Width of `text` at `size` staff spaces, set without kerning as every
/// renderer does.
pub fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    let table = if bold { INTER_BOLD } else { INTER_REGULAR };
    text.chars()
        .map(|c| {
            table
                .binary_search_by_key(&(c as u32), |row| row.0)
                .map_or(0.6, |i| table[i].1)
        })
        .sum::<f32>()
        * size
}

/// Advance width of a music glyph at a scale.
pub fn glyph_width(glyph: GlyphMetrics, scale: f32) -> f32 {
    glyph.advance * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_text() {
        let w = text_width("Verse", 1.0, false);
        assert!(w > 2.0 && w < 4.0, "{w}");
        assert!(text_width("Verse", 1.0, true) > w);
        assert_eq!(text_width("", 2.0, false), 0.0);
        assert!((text_width("ab", 2.0, false) - 2.0 * text_width("ab", 1.0, false)).abs() < 1e-5);
    }
}
