//! A display list turned into pixel-space primitives that both backends
//! paint: filled paths, stroked paths and glyph runs.
//!
//! Every geometric decision (stroke caps, text alignment, the whole-pixel text
//! baseline, the order music glyphs are drawn in) is made here once, so the
//! GPU and CPU backends cannot drift apart.

use notare_layout::{Align, DisplayList, Item, PathOp};
use skrifa::{FontRef, MetadataProvider};
use vello::kurbo::{Affine, BezPath};

use crate::{BRAVURA, INTER_BOLD, INTER_REGULAR, set_line};

/// Which bundled font a glyph run uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Face {
    Music,
    Text,
    TextBold,
}

/// One glyph placed in a run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GlyphPos {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// Glyphs of one font and size.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GlyphRun {
    pub face: Face,
    /// Font size in pixels.
    pub size: f32,
    /// Placement of the run, in pixels.
    pub transform: Affine,
    pub glyphs: Vec<GlyphPos>,
}

/// Something to paint in the ink colour.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Prim {
    /// Filled with the non-zero rule.
    Fill(BezPath),
    /// Stroked with butt caps at a width in pixels.
    Stroke(BezPath, f64),
    /// Glyphs, filled.
    Glyphs(GlyphRun),
}

/// The primitives for a display list at `staff_space` pixels per staff space.
pub(crate) fn prims(list: &DisplayList, staff_space: f64) -> Vec<Prim> {
    let s = staff_space;
    let music = FontRef::new(BRAVURA).expect("Bravura is a valid font");
    let music_size = (4.0 * s) as f32;
    let mut out = Vec::with_capacity(list.items.len() + 1);
    // Normal-size music glyphs are drawn last, in one run.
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
                let mut path = BezPath::new();
                path.move_to((f64::from(*x1) * s, f64::from(*y1) * s));
                path.line_to((f64::from(*x2) * s, f64::from(*y2) * s));
                out.push(Prim::Stroke(path, f64::from(*thickness) * s));
            }
            Item::Glyph {
                codepoint,
                x,
                y,
                scale,
            } => {
                let Some(id) = char::from_u32(*codepoint).and_then(|c| music.charmap().map(c))
                else {
                    continue;
                };
                let glyph = GlyphPos {
                    id: id.to_u32(),
                    x: (f64::from(*x) * s) as f32,
                    y: (f64::from(*y) * s) as f32,
                };
                if *scale == 1.0 {
                    music_glyphs.push(glyph);
                } else {
                    out.push(Prim::Glyphs(GlyphRun {
                        face: Face::Music,
                        size: music_size * scale,
                        transform: Affine::IDENTITY,
                        glyphs: vec![glyph],
                    }));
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
                out.push(if *fill {
                    Prim::Fill(path)
                } else {
                    Prim::Stroke(path, f64::from(*thickness) * s)
                });
            }
            Item::Text {
                text,
                x,
                y,
                size,
                align,
                style,
            } => {
                let bold = style.is_bold();
                out.push(text_run(
                    text,
                    f64::from(*x) * s,
                    f64::from(*y) * s,
                    (f64::from(*size) * s) as f32,
                    *align,
                    bold,
                ));
            }
        }
    }
    if !music_glyphs.is_empty() {
        out.push(Prim::Glyphs(GlyphRun {
            face: Face::Music,
            size: music_size,
            transform: Affine::IDENTITY,
            glyphs: music_glyphs,
        }));
    }
    out
}

/// One line of Inter text at a pixel position and size.
pub(crate) fn text_run(text: &str, x: f64, y: f64, px: f32, align: Align, bold: bool) -> Prim {
    let (face, bytes) = if bold {
        (Face::TextBold, INTER_BOLD)
    } else {
        (Face::Text, INTER_REGULAR)
    };
    let font = FontRef::new(bytes).expect("Inter is a valid font");
    let (glyphs, width) = set_line(&font, text, px);
    let start = x - match align {
        Align::Start => 0.0,
        Align::Center => width / 2.0,
        Align::End => width,
    };
    // Whole-pixel baseline, as the browser and Flutter text renderers place
    // it, so thin strokes land on the same rows.
    Prim::Glyphs(GlyphRun {
        face,
        size: px,
        transform: Affine::translate((start, y.round())),
        glyphs,
    })
}
