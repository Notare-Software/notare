//! Paints a Notare [`DisplayList`] with [Vello](https://github.com/linebender/vello).
//!
//! The desktop editor paints a [`Frame`] (display lists plus editor marks such
//! as the selection and the caret) through one of two backends with the same
//! output: Vello on the GPU ([`Frame::to_scene`], inside an Iced shader
//! widget), or [`vello_cpu`] into a pixel buffer ([`cpu::render_frame`]) on
//! machines with no usable GPU. [`backend`] chooses between them.
//! [`render_image`] and [`render_image_cpu`] render one display list
//! offscreen for golden images.
//!
//! Text items are set without kerning or shaping, glyph by glyph, so that every
//! renderer (Vello, Canvas 2D, Flutter) places them the same way.

use std::sync::{Arc, OnceLock};

use notare_layout::DisplayList;
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use vello::kurbo::{Affine, Cap, Stroke};
use vello::peniko::{Blob, Color, Fill, FontData};
use vello::{Glyph, Scene};

pub mod backend;
pub mod compare;
pub mod cpu;
pub mod frame;
pub mod glyph;
pub mod offscreen;
mod prims;

pub use backend::{Backend, Choice, probe_gpu};
pub use cpu::render_image_cpu;
pub use frame::{Frame, Layer};
pub use offscreen::{Image, RenderError, render_image};
pub(crate) use prims::{Face, Prim};

pub(crate) static BRAVURA: &[u8] = include_bytes!("../../../fonts/bravura/Bravura.otf");
pub(crate) static INTER_REGULAR: &[u8] = include_bytes!("../../../fonts/inter/Inter-Regular.ttf");
pub(crate) static INTER_BOLD: &[u8] = include_bytes!("../../../fonts/inter/Inter-Bold.ttf");

/// The fonts the painter uses: Bravura for music, Inter for text.
pub struct Fonts {
    pub(crate) music: FontData,
    pub(crate) text: FontData,
    pub(crate) text_bold: FontData,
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
    for prim in prims::prims(list, staff_space) {
        append_prim(scene, &prim, transform, ink);
    }
}

/// Appends one painter primitive to a scene.
pub(crate) fn append_prim(scene: &mut Scene, prim: &Prim, transform: Affine, ink: Color) {
    let fonts = Fonts::bundled();
    match prim {
        Prim::Fill(path) => scene.fill(Fill::NonZero, transform, ink, None, path),
        Prim::Stroke(path, width) => {
            let stroke = Stroke::new(*width).with_caps(Cap::Butt);
            scene.stroke(&stroke, transform, ink, None, path);
        }
        Prim::Glyphs(run) => {
            let data = match run.face {
                Face::Music => &fonts.music,
                Face::Text => &fonts.text,
                Face::TextBold => &fonts.text_bold,
            };
            scene
                .draw_glyphs(data)
                .font_size(run.size)
                .transform(transform * run.transform)
                .brush(ink)
                .draw(
                    Fill::NonZero,
                    run.glyphs.iter().map(|g| Glyph {
                        id: g.id,
                        x: g.x,
                        y: g.y,
                    }),
                );
        }
    }
}

/// Places the glyphs of one line of text without kerning. Returns the glyphs and
/// the line's advance width in pixels.
pub(crate) fn set_line(font: &FontRef<'_>, text: &str, px: f32) -> (Vec<prims::GlyphPos>, f64) {
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(Size::new(px), LocationRef::default());
    let mut x = 0.0f32;
    let glyphs = text
        .chars()
        .map(|c| {
            let id = charmap.map(c).unwrap_or(GlyphId::NOTDEF);
            let glyph = prims::GlyphPos {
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
                if let notare_layout::Item::Glyph { codepoint, .. } = item {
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
