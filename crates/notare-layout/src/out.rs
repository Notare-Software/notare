//! A display list under construction, with its vertical extent so staves and
//! lines can be stacked without collisions.

use crate::display::{Align, Item, PathOp, TextStyle};
use crate::metrics::GlyphMetrics;
use crate::text::text_width;

/// Items plus their vertical bounds.
#[derive(Debug, Default, Clone)]
pub(crate) struct Out {
    pub items: Vec<Item>,
    /// Smallest y drawn (highest point), if anything was drawn.
    pub top: Option<f32>,
    /// Largest y drawn.
    pub bottom: Option<f32>,
}

impl Out {
    fn extend(&mut self, y1: f32, y2: f32) {
        let (a, b) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
        self.top = Some(self.top.map_or(a, |t| t.min(a)));
        self.bottom = Some(self.bottom.map_or(b, |t| t.max(b)));
    }

    pub fn glyph(&mut self, g: GlyphMetrics, x: f32, y: f32) {
        self.glyph_scaled(g, x, y, 1.0);
    }

    pub fn glyph_scaled(&mut self, g: GlyphMetrics, x: f32, y: f32, scale: f32) {
        self.extend(y - g.ne.1 * scale, y - g.sw.1 * scale);
        self.items.push(Item::Glyph {
            codepoint: g.codepoint,
            x,
            y,
            scale,
        });
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32) {
        self.extend(y1 - thickness / 2.0, y2 + thickness / 2.0);
        self.extend(y2 - thickness / 2.0, y1 + thickness / 2.0);
        self.items.push(Item::Line {
            x1,
            y1,
            x2,
            y2,
            thickness,
        });
    }

    /// A thin dashed line, as separate dashes.
    pub fn dashed(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, dash: f32, gap: f32) {
        const THICKNESS: f32 = 0.16;
        let len = ((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1)).sqrt();
        if len <= 0.0 {
            return;
        }
        let (dx, dy) = ((x2 - x1) / len, (y2 - y1) / len);
        let mut d = 0.0;
        while d < len {
            let e = (d + dash).min(len);
            self.line(
                x1 + dx * d,
                y1 + dy * d,
                x1 + dx * e,
                y1 + dy * e,
                THICKNESS,
            );
            d += dash + gap;
        }
    }

    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, align: Align, style: TextStyle) {
        if text.is_empty() {
            return;
        }
        self.extend(y - size * 0.75, y + size * 0.25);
        self.items.push(Item::Text {
            text: text.to_owned(),
            x,
            y,
            size,
            align,
            style,
        });
    }

    pub fn path(&mut self, ops: Vec<PathOp>, fill: bool, thickness: f32) {
        for op in &ops {
            match *op {
                PathOp::MoveTo { y, .. } | PathOp::LineTo { y, .. } => self.extend(y, y),
                PathOp::CubicTo { y1, y2, y, .. } => {
                    // The curve stays inside its control points.
                    self.extend(y1.min(y2).min(y), y1.max(y2).max(y));
                }
                PathOp::Close => {}
            }
        }
        self.items.push(Item::Path {
            ops,
            fill,
            thickness,
        });
    }

    /// A filled quadrilateral.
    pub fn quad(&mut self, points: [(f32, f32); 4]) {
        let mut ops = vec![PathOp::MoveTo {
            x: points[0].0,
            y: points[0].1,
        }];
        for &(x, y) in &points[1..] {
            ops.push(PathOp::LineTo { x, y });
        }
        ops.push(PathOp::Close);
        self.path(ops, true, 0.0);
    }

    /// A curve from `(x1, y1)` to `(x2, y2)` bulging by `height` (negative is
    /// up), drawn as a filled crescent: a slur or a tie. The bulge is measured
    /// at right angles to the line between the ends, so the curve stays
    /// symmetric when the ends are at different heights, and it is
    /// `thickness` thick in the middle, tapering to the ends. Returns points
    /// along the outer edge.
    pub fn arc(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        height: f32,
        thickness: f32,
    ) -> Vec<(f32, f32)> {
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
        // Unit normal pointing down when the chord is horizontal; a negative
        // height bulges the other way.
        let (nx, ny) = (-dy / len, dx / len);
        // Control points a fifth of the way in from each end give steep ends
        // and a flatter middle. A cubic Bézier with both controls pushed out
        // by k peaks at 0.75 k, so k = height / 0.75.
        let control = |t: f32, h: f32| {
            let k = h / 0.75;
            (x1 + dx * t + nx * k, y1 + dy * t + ny * k)
        };
        let inner = height - height.signum() * thickness;
        let (o1, o2) = (control(0.2, height), control(0.8, height));
        let (i1, i2) = (control(0.2, inner), control(0.8, inner));
        let points = (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                let u = 1.0 - t;
                let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                (
                    a * x1 + b * o1.0 + c * o2.0 + d * x2,
                    a * y1 + b * o1.1 + c * o2.1 + d * y2,
                )
            })
            .collect();
        self.path(
            vec![
                PathOp::MoveTo { x: x1, y: y1 },
                PathOp::CubicTo {
                    x1: o1.0,
                    y1: o1.1,
                    x2: o2.0,
                    y2: o2.1,
                    x: x2,
                    y: y2,
                },
                PathOp::CubicTo {
                    x1: i2.0,
                    y1: i2.1,
                    x2: i1.0,
                    y2: i1.1,
                    x: x1,
                    y: y1,
                },
                PathOp::Close,
            ],
            true,
            0.0,
        );
        points
    }

    /// A small open circle (hairpin niente).
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, thickness: f32) {
        const K: f32 = 0.552_284_8;
        let k = r * K;
        self.path(
            vec![
                PathOp::MoveTo { x: cx + r, y: cy },
                PathOp::CubicTo {
                    x1: cx + r,
                    y1: cy + k,
                    x2: cx + k,
                    y2: cy + r,
                    x: cx,
                    y: cy + r,
                },
                PathOp::CubicTo {
                    x1: cx - k,
                    y1: cy + r,
                    x2: cx - r,
                    y2: cy + k,
                    x: cx - r,
                    y: cy,
                },
                PathOp::CubicTo {
                    x1: cx - r,
                    y1: cy - k,
                    x2: cx - k,
                    y2: cy - r,
                    x: cx,
                    y: cy - r,
                },
                PathOp::CubicTo {
                    x1: cx + k,
                    y1: cy - r,
                    x2: cx + r,
                    y2: cy - k,
                    x: cx + r,
                    y: cy,
                },
                PathOp::Close,
            ],
            false,
            thickness,
        );
    }

    /// Text in a box (Rehearsal Marks).
    pub fn boxed_text(&mut self, text: &str, x: f32, y: f32, size: f32, style: TextStyle) {
        let w = text_width(text, size, style.is_bold());
        let pad = 0.4;
        let (l, r) = (x - pad, x + w + pad);
        let (t, b) = (y - size * 0.75 - pad, y + pad * 0.6);
        for (x1, y1, x2, y2) in [(l, t, r, t), (r, t, r, b), (r, b, l, b), (l, b, l, t)] {
            self.line(x1, y1, x2, y2, 0.16);
        }
        self.text(text, x, y, size, Align::Start, style);
    }

    /// Moves everything by `(dx, dy)` and appends it to `other`.
    pub fn append_to(self, other: &mut Out, dx: f32, dy: f32) {
        if let (Some(t), Some(b)) = (self.top, self.bottom) {
            other.extend(t + dy, b + dy);
        }
        for item in self.items {
            other.items.push(shift(item, dx, dy));
        }
    }
}

/// Moves an item.
pub(crate) fn shift(item: Item, dx: f32, dy: f32) -> Item {
    match item {
        Item::Glyph {
            codepoint,
            x,
            y,
            scale,
        } => Item::Glyph {
            codepoint,
            x: x + dx,
            y: y + dy,
            scale,
        },
        Item::Line {
            x1,
            y1,
            x2,
            y2,
            thickness,
        } => Item::Line {
            x1: x1 + dx,
            y1: y1 + dy,
            x2: x2 + dx,
            y2: y2 + dy,
            thickness,
        },
        Item::Text {
            text,
            x,
            y,
            size,
            align,
            style,
        } => Item::Text {
            text,
            x: x + dx,
            y: y + dy,
            size,
            align,
            style,
        },
        Item::Path {
            ops,
            fill,
            thickness,
        } => Item::Path {
            ops: ops
                .into_iter()
                .map(|op| match op {
                    PathOp::MoveTo { x, y } => PathOp::MoveTo {
                        x: x + dx,
                        y: y + dy,
                    },
                    PathOp::LineTo { x, y } => PathOp::LineTo {
                        x: x + dx,
                        y: y + dy,
                    },
                    PathOp::CubicTo {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    } => PathOp::CubicTo {
                        x1: x1 + dx,
                        y1: y1 + dy,
                        x2: x2 + dx,
                        y2: y2 + dy,
                        x: x + dx,
                        y: y + dy,
                    },
                    PathOp::Close => PathOp::Close,
                })
                .collect(),
            fill,
            thickness,
        },
    }
}
