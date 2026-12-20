//! Paints a Notare [`DisplayList`] with [Vello](https://github.com/linebender/vello).
//!
//! The desktop editor uses [`build_scene`] inside an Iced shader widget, and
//! [`render_image`] renders the same scene offscreen for golden images.
//!
//! Text items are set without kerning or shaping, glyph by glyph, so that every
//! renderer (Vello, Canvas 2D, Flutter) places them the same way.

use std::sync::{Arc, OnceLock};

use notare_layout::{Align, DisplayList, Item, PathOp};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use vello::kurbo::{Affine, BezPath, Cap, Line, Stroke};
use vello::peniko::{Blob, Color, Fill, FontData};
use vello::{Glyph, Scene};

pub mod offscreen;

pub use offscreen::{Image, RenderError, render_image};

static BRAVURA: &[u8] = include_bytes!("../../../fonts/bravura/Bravura.otf");
static INTER_REGULAR: &[u8] = include_bytes!("../../../fonts/inter/Inter-Regular.ttf");
static INTER_BOLD: &[u8] = include_bytes!("../../../fonts/inter/Inter-Bold.ttf");

/// The fonts the painter uses: Bravura for music, Inter for text.
pub struct Fonts {
    music: FontData,
    text: FontData,
    text_bold: FontData,
}

impl Fonts {
    /// The fonts bundled in the repository. Loaded once and shared.
    pub fn bundled() -> &'static Fonts {
        static FONTS: OnceLock<Fonts> = OnceLock::new();
        FONTS.get_or_init(|| {
            let load = |bytes: &'static [u8]| FontData::new(Blob::new(Arc::new(bytes)), 0);
            Fonts {
                music: load(BRAVURA),
                text: load(INTER_REGULAR),
                text_bold: load(INTER_BOLD),
            }
        })
    }
}

/// Builds a Vello scene for a display list, in pixels with (0, 0) at the top left.
///
/// `staff_space` is the size of one staff space in pixels.
pub fn build_scene(list: &DisplayList, staff_space: f64, ink: Color) -> Scene {
    let mut scene = Scene::new();
    append_to_scene(&mut scene, list, Affine::IDENTITY, staff_space, ink);
    scene
}

/// Appends a display list to an existing scene, placed by `transform` (in pixels).
pub fn append_to_scene(
    scene: &mut Scene,
    list: &DisplayList,
    transform: Affine,
    staff_space: f64,
    ink: Color,
) {
    let fonts = Fonts::bundled();
    let s = staff_space;
    let music = FontRef::new(BRAVURA).expect("Bravura is a valid font");
    let music_size = (4.0 * s) as f32;
    let mut music_glyphs = Vec::new();

    for item in &list.items {
        match item {
            Item::Line {
                x1,
                y1,
                x2,
                y2,
                thickness,
            } => {
                let stroke = Stroke::new(f64::from(*thickness) * s).with_caps(Cap::Butt);
                let line = Line::new(
                    (f64::from(*x1) * s, f64::from(*y1) * s),
                    (f64::from(*x2) * s, f64::from(*y2) * s),
                );
                scene.stroke(&stroke, transform, ink, None, &line);
            }
            Item::Glyph {
                codepoint,
                x,
                y,
                scale,
            } => {
                if let Some(id) = char::from_u32(*codepoint).and_then(|c| music.charmap().map(c)) {
                    let glyph = Glyph {
                        id: id.to_u32(),
                        x: (f64::from(*x) * s) as f32,
                        y: (f64::from(*y) * s) as f32,
                    };
                    if *scale == 1.0 {
                        music_glyphs.push(glyph);
                    } else {
                        scene
                            .draw_glyphs(&fonts.music)
                            .font_size(music_size * scale)
                            .transform(transform)
                            .brush(ink)
                            .draw(Fill::NonZero, std::iter::once(glyph));
                    }
                }
            }
            Item::Path {
                ops,
                fill,
                thickness,
            } => {
                let mut path = BezPath::new();
                let p = |x: &f32, y: &f32| (f64::from(*x) * s, f64::from(*y) * s);
                for op in ops {
                    match op {
                        PathOp::MoveTo { x, y } => path.move_to(p(x, y)),
                        PathOp::LineTo { x, y } => path.line_to(p(x, y)),
                        PathOp::CubicTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => path.curve_to(p(x1, y1), p(x2, y2), p(x, y)),
                        PathOp::Close => path.close_path(),
                    }
                }
                if *fill {
                    scene.fill(Fill::NonZero, transform, ink, None, &path);
                } else {
                    let stroke = Stroke::new(f64::from(*thickness) * s).with_caps(Cap::Butt);
                    scene.stroke(&stroke, transform, ink, None, &path);
                }
            }
            Item::Text {
                text,
                x,
                y,
                size,
                align,
                style,
            } => {
                let (data, bytes) = if style.is_bold() {
                    (&fonts.text_bold, INTER_BOLD)
                } else {
                    (&fonts.text, INTER_REGULAR)
                };
                let font = FontRef::new(bytes).expect("Inter is a valid font");
                let px = (f64::from(*size) * s) as f32;
                let (glyphs, width) = set_line(&font, text, px);
                let start = f64::from(*x) * s
                    - match align {
                        Align::Start => 0.0,
                        Align::Center => width / 2.0,
                        Align::End => width,
                    };
                // Whole-pixel baseline, as the browser and Flutter text
                // renderers place it, so thin strokes land on the same rows.
                let origin = Affine::translate((start, (f64::from(*y) * s).round()));
                scene
                    .draw_glyphs(data)
                    .font_size(px)
                    .transform(transform * origin)
                    .brush(ink)
                    .draw(Fill::NonZero, glyphs.into_iter());
            }
        }
    }

    scene
        .draw_glyphs(&fonts.music)
        .font_size(music_size)
        .transform(transform)
        .brush(ink)
        .draw(Fill::NonZero, music_glyphs.into_iter());
}

/// Places the glyphs of one line of text without kerning. Returns the glyphs and
/// the line's advance width in pixels.
fn set_line(font: &FontRef<'_>, text: &str, px: f32) -> (Vec<Glyph>, f64) {
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(Size::new(px), LocationRef::default());
    let mut x = 0.0f32;
    let glyphs = text
        .chars()
        .map(|c| {
            let id = charmap.map(c).unwrap_or(GlyphId::NOTDEF);
            let glyph = Glyph {
                id: id.to_u32(),
                x,
                y: 0.0,
            };
            x += metrics.advance_width(id).unwrap_or(0.0);
            glyph
        })
        .collect();
    (glyphs, f64::from(x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_in_the_fixtures_is_in_bravura() {
        let music = FontRef::new(BRAVURA).unwrap();
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-lists");
        for entry in std::fs::read_dir(dir).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            let list: DisplayList = serde_json_lite(&text);
            for item in &list.items {
                if let Item::Glyph { codepoint, .. } = item {
                    let c = char::from_u32(*codepoint).unwrap();
                    assert!(
                        music.charmap().map(c).is_some(),
                        "U+{codepoint:04X} missing"
                    );
                }
            }
        }
    }

    fn serde_json_lite(text: &str) -> DisplayList {
        let layout: notare_layout::Layout = serde_json::from_str(text).unwrap();
        layout.display_list
    }

    /// The layout measures text with a table generated from Inter; check it
    /// still matches the bundled fonts.
    #[test]
    fn layout_text_metrics_match_inter() {
        for (bytes, bold) in [(INTER_REGULAR, false), (INTER_BOLD, true)] {
            let font = FontRef::new(bytes).unwrap();
            for text in ["Verse 2", "Gb/Bb", "Moderato = 92", "light-house"] {
                let (_, width) = set_line(&font, text, 100.0);
                let ours = notare_layout::text::text_width(text, 100.0, bold);
                assert!(
                    (width as f32 - ours).abs() < 0.5,
                    "{text}: {width} vs {ours}"
                );
            }
        }
    }

    #[test]
    fn text_width_is_positive() {
        let font = FontRef::new(INTER_REGULAR).unwrap();
        let (glyphs, width) = set_line(&font, "Verse", 16.0);
        assert_eq!(glyphs.len(), 5);
        assert!(width > 30.0 && width < 60.0, "{width}");
    }
}
