//! A frame for the editor: display lists placed on a canvas, plus the editor's
//! own marks (selection boxes, the caret, section headers). Both backends
//! paint the same frame.

use std::sync::Arc;

use notare_layout::{Align, DisplayList};
use vello::Scene;
use vello::kurbo::{Affine, BezPath};
use vello::peniko::Color;

use crate::prims::{self, Prim};

/// One thing in a frame, in pixels with (0, 0) at the frame's top left.
#[derive(Debug, Clone)]
pub enum Layer {
    /// A display list with its top left corner at `origin`.
    List {
        /// The list.
        list: Arc<DisplayList>,
        /// Where its (0, 0) goes.
        origin: (f64, f64),
        /// Pixels per staff space.
        staff_space: f64,
        /// Ink colour.
        ink: Color,
    },
    /// A filled rectangle.
    Rect {
        /// Left, top, right, bottom.
        rect: (f64, f64, f64, f64),
        /// Fill colour.
        color: Color,
    },
    /// A filled rectangle with rounded corners.
    RoundRect {
        /// Left, top, right, bottom.
        rect: (f64, f64, f64, f64),
        /// Corner radius.
        radius: f64,
        /// Fill colour.
        color: Color,
    },
    /// A rounded rectangle outline, inside the rectangle.
    RoundOutline {
        /// Left, top, right, bottom.
        rect: (f64, f64, f64, f64),
        /// Corner radius.
        radius: f64,
        /// Line colour.
        color: Color,
        /// Line width.
        width: f64,
    },
    /// A rectangle outline.
    Outline {
        /// Left, top, right, bottom.
        rect: (f64, f64, f64, f64),
        /// Line colour.
        color: Color,
        /// Line width.
        width: f64,
    },
    /// A straight line.
    Line {
        /// Start.
        from: (f64, f64),
        /// End.
        to: (f64, f64),
        /// Colour.
        color: Color,
        /// Width.
        width: f64,
    },
    /// One line of text in the UI font (Inter).
    Text {
        /// The text.
        text: String,
        /// Anchor x and baseline y.
        at: (f64, f64),
        /// Size in pixels.
        size: f32,
        /// Colour.
        color: Color,
        /// Inter Bold.
        bold: bool,
        /// Alignment around the anchor.
        align: Align,
    },
}

/// Everything to paint for one frame of the editor canvas.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Background colour.
    pub background: Color,
    /// Layers, painted in order.
    pub layers: Vec<Layer>,
}

/// A rounded rectangle as a path.
fn round_path((l, t, r, b): (f64, f64, f64, f64), radius: f64) -> BezPath {
    use vello::kurbo::Shape;
    vello::kurbo::RoundedRect::new(l, t, r, b, radius).to_path(0.1)
}

/// A layer as primitives in one colour, with a transform.
pub(crate) struct Painted {
    pub prims: Vec<Prim>,
    pub transform: Affine,
    pub color: Color,
}

impl Frame {
    /// An empty frame.
    pub fn new(width: u32, height: u32, background: Color) -> Self {
        Frame {
            width,
            height,
            background,
            layers: Vec::new(),
        }
    }

    /// Adds a layer.
    pub fn push(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    /// The frame's layers as primitives, skipping display lists that are
    /// entirely outside the frame.
    pub(crate) fn painted(&self) -> Vec<Painted> {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        let rect_path = |(l, t, r, b): (f64, f64, f64, f64)| {
            let mut p = BezPath::new();
            p.move_to((l, t));
            p.line_to((r, t));
            p.line_to((r, b));
            p.line_to((l, b));
            p.close_path();
            p
        };
        let mut out = Vec::with_capacity(self.layers.len());
        for layer in &self.layers {
            match layer {
                Layer::List {
                    list,
                    origin,
                    staff_space,
                    ink,
                } => {
                    let right = origin.0 + f64::from(list.width) * staff_space;
                    let bottom = origin.1 + f64::from(list.height) * staff_space;
                    if right < 0.0 || bottom < 0.0 || origin.0 > w || origin.1 > h {
                        continue;
                    }
                    out.push(Painted {
                        prims: prims::prims(list, *staff_space),
                        transform: Affine::translate(*origin),
                        color: *ink,
                    });
                }
                Layer::Rect { rect, color } => out.push(Painted {
                    prims: vec![Prim::Fill(rect_path(*rect))],
                    transform: Affine::IDENTITY,
                    color: *color,
                }),
                Layer::RoundRect {
                    rect,
                    radius,
                    color,
                } => out.push(Painted {
                    prims: vec![Prim::Fill(round_path(*rect, *radius))],
                    transform: Affine::IDENTITY,
                    color: *color,
                }),
                Layer::RoundOutline {
                    rect,
                    radius,
                    color,
                    width,
                } => {
                    let i = width / 2.0;
                    let r = (rect.0 + i, rect.1 + i, rect.2 - i, rect.3 - i);
                    out.push(Painted {
                        prims: vec![Prim::Stroke(round_path(r, (radius - i).max(0.0)), *width)],
                        transform: Affine::IDENTITY,
                        color: *color,
                    });
                }
                Layer::Outline { rect, color, width } => {
                    // Inset by half the width so the outline stays inside the rect.
                    let i = width / 2.0;
                    let r = (rect.0 + i, rect.1 + i, rect.2 - i, rect.3 - i);
                    out.push(Painted {
                        prims: vec![Prim::Stroke(rect_path(r), *width)],
                        transform: Affine::IDENTITY,
                        color: *color,
                    });
                }
                Layer::Line {
                    from,
                    to,
                    color,
                    width,
                } => {
                    let mut p = BezPath::new();
                    p.move_to(*from);
                    p.line_to(*to);
                    out.push(Painted {
                        prims: vec![Prim::Stroke(p, *width)],
                        transform: Affine::IDENTITY,
                        color: *color,
                    });
                }
                Layer::Text {
                    text,
                    at,
                    size,
                    color,
                    bold,
                    align,
                } => out.push(Painted {
                    prims: vec![prims::text_run(text, at.0, at.1, *size, *align, *bold)],
                    transform: Affine::IDENTITY,
                    color: *color,
                }),
            }
        }
        out
    }

    /// The frame as a Vello scene for the GPU backend (without the
    /// background, which the renderer's base colour provides).
    pub fn to_scene(&self) -> Scene {
        let mut scene = Scene::new();
        for painted in self.painted() {
            for prim in &painted.prims {
                crate::append_prim(&mut scene, prim, painted.transform, painted.color);
            }
        }
        scene
    }
}
