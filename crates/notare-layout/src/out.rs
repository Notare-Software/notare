//! A display list under construction, with its vertical extent so staves and
//! lines can be stacked without collisions.

use crate::MarkRef;
use crate::display::{Align, Item, PathOp, TextStyle};
use crate::metrics::GlyphMetrics;
use crate::text::text_width;

/// An axis-aligned box in staff spaces, y down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

impl Rect {
    pub fn new(xa: f32, xb: f32, ya: f32, yb: f32) -> Rect {
        Rect {
            x0: xa.min(xb),
            x1: xa.max(xb),
            y0: ya.min(yb),
            y1: ya.max(yb),
        }
    }

    /// Whether the two boxes share more than a hairline.
    pub fn overlaps(&self, other: &Rect) -> bool {
        const EPS: f32 = 0.01;
        self.x0 < other.x1 - EPS
            && other.x0 < self.x1 - EPS
            && self.y0 < other.y1 - EPS
            && other.y0 < self.y1 - EPS
    }

    pub fn union(&self, other: &Rect) -> Rect {
        Rect {
            x0: self.x0.min(other.x0),
            x1: self.x1.max(other.x1),
            y0: self.y0.min(other.y0),
            y1: self.y1.max(other.y1),
        }
    }

    pub fn shifted(self, dx: f32, dy: f32) -> Rect {
        Rect {
            x0: self.x0 + dx,
            x1: self.x1 + dx,
            y0: self.y0 + dy,
            y1: self.y1 + dy,
        }
    }
}

/// What a placed mark is, for the collision rules and their tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkKind {
    Lyric,
    Fingering,
    Dynamic,
    Hairpin,
    Expression,
    Technique,
    ChordSymbol,
    ChordDiagram,
    Ottava,
    Trill,
    TempoLine,
    Pedal,
    System,
    SectionName,
    BarNumber,
}

impl MarkKind {
    /// Marks that must stay clear of bar lines (rule H4).
    pub fn keeps_off_barlines(self) -> bool {
        matches!(
            self,
            MarkKind::Lyric
                | MarkKind::Dynamic
                | MarkKind::Expression
                | MarkKind::ChordSymbol
                | MarkKind::ChordDiagram
        )
    }
}

/// A placed mark: its box and the boxes of the pieces it is drawn with.
#[derive(Debug, Clone)]
pub(crate) struct Mark {
    pub kind: MarkKind,
    pub rect: Rect,
    pub parts: Vec<Rect>,
}

impl Mark {
    pub fn shifted(&self, dx: f32, dy: f32) -> Mark {
        Mark {
            kind: self.kind,
            rect: self.rect.shifted(dx, dy),
            parts: self.parts.iter().map(|r| r.shifted(dx, dy)).collect(),
        }
    }

    /// Whether any piece of this mark overlaps `r`.
    pub fn touches(&self, r: &Rect) -> bool {
        self.rect.overlaps(r) && self.parts.iter().any(|p| p.overlaps(r))
    }
}

/// Items plus their vertical bounds, the box of everything drawn (the
/// skyline), the marks placed and the bar lines, so marks can be stacked
/// without collisions.
#[derive(Debug, Default, Clone)]
pub(crate) struct Out {
    pub items: Vec<Item>,
    /// Smallest y drawn (highest point), if anything was drawn.
    pub top: Option<f32>,
    /// Largest y drawn.
    pub bottom: Option<f32>,
    /// The box of every item drawn, in drawing order.
    pub ink: Vec<Rect>,
    /// Marks placed above and below the staff.
    pub marks: Vec<Mark>,
    /// The x range of every bar line drawn on this staff.
    pub barlines: Vec<(f32, f32)>,
    /// What the editor can select, with the arrangement entry it is in.
    pub refs: Vec<(usize, MarkRef, Rect)>,
    /// Every notehead, for the editor.
    pub heads: Vec<Head>,
    /// The arrangement entry being drawn.
    pub entry: usize,
}

/// One notehead of an event.
#[derive(Debug, Clone)]
pub(crate) struct Head {
    pub entry: usize,
    pub event: String,
    /// Its place in the event's notes.
    pub note: usize,
    pub rect: Rect,
}

impl Out {
    fn extend(&mut self, y1: f32, y2: f32) {
        let (a, b) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
        self.top = Some(self.top.map_or(a, |t| t.min(a)));
        self.bottom = Some(self.bottom.map_or(b, |t| t.max(b)));
    }

    fn ink_box(&mut self, r: Rect) {
        self.extend(r.y0, r.y1);
        self.ink.push(r);
    }

    /// Draws something the editor can select, and remembers where it is.
    pub fn selectable(&mut self, entry: usize, what: MarkRef, draw: impl FnOnce(&mut Out)) {
        let from = self.ink.len();
        draw(self);
        let rect = self.ink[from..].iter().copied().reduce(|a, b| a.union(&b));
        if let Some(rect) = rect {
            self.refs.push((entry, what, rect));
        }
    }

    /// Records a placed mark drawn with the pieces `parts`.
    pub fn mark(&mut self, kind: MarkKind, rect: Rect, parts: Vec<Rect>) {
        self.marks.push(Mark { kind, rect, parts });
    }

    /// Lowest ink (largest y) over `x0..x1`, if any is there.
    pub fn bottom_in(&self, x0: f32, x1: f32) -> Option<f32> {
        self.ink
            .iter()
            .filter(|r| r.x0 < x1 && r.x1 > x0)
            .map(|r| r.y1)
            .reduce(f32::max)
    }

    /// Highest ink (smallest y) over `x0..x1`, if any is there.
    pub fn top_in(&self, x0: f32, x1: f32) -> Option<f32> {
        self.ink
            .iter()
            .filter(|r| r.x0 < x1 && r.x1 > x0)
            .map(|r| r.y0)
            .reduce(f32::min)
    }

    pub fn glyph(&mut self, g: GlyphMetrics, x: f32, y: f32) {
        self.glyph_scaled(g, x, y, 1.0);
    }

    pub fn glyph_scaled(&mut self, g: GlyphMetrics, x: f32, y: f32, scale: f32) {
        self.ink_box(Rect::new(
            x + g.sw.0 * scale,
            x + g.ne.0 * scale,
            y - g.ne.1 * scale,
            y - g.sw.1 * scale,
        ));
        self.items.push(Item::Glyph {
            codepoint: g.codepoint,
            x,
            y,
            scale,
        });
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32) {
        let h = thickness / 2.0;
        self.ink_box(Rect::new(
            x1.min(x2) - h,
            x1.max(x2) + h,
            y1.min(y2) - h,
            y1.max(y2) + h,
        ));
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
        self.ink_box(text_box(text, x, y, size, align, style));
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
        // A curve stays inside its control points.
        let mut bounds: Option<Rect> = None;
        let mut add = |x: f32, y: f32| {
            let p = Rect::new(x, x, y, y);
            bounds = Some(bounds.map_or(p, |b| b.union(&p)));
        };
        for op in &ops {
            match *op {
                PathOp::MoveTo { x, y } | PathOp::LineTo { x, y } => add(x, y),
                PathOp::CubicTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    add(x1, y1);
                    add(x2, y2);
                    add(x, y);
                }
                PathOp::Close => {}
            }
        }
        if let Some(b) = bounds {
            let h = thickness / 2.0;
            self.ink_box(Rect::new(b.x0 - h, b.x1 + h, b.y0 - h, b.y1 + h));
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
        let points = arc_points(x1, y1, x2, y2, height);
        // Ink along the curve itself, not its control points, so marks can
        // sit close over a slur.
        let h = thickness.abs() + 0.05;
        for pair in points.windows(2) {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            self.ink_box(Rect::new(ax, bx, ay.min(by) - h, ay.max(by) + h));
        }
        self.items.push(Item::Path {
            ops: vec![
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
            fill: true,
            thickness: 0.0,
        });
        points
    }

    /// A small open circle (hairpin niente).
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, thickness: f32) {
        self.round(cx, cy, r, Some(thickness));
    }

    /// A filled circle.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32) {
        self.round(cx, cy, r, None);
    }

    /// A circle, filled without a thickness.
    fn round(&mut self, cx: f32, cy: f32, r: f32, thickness: Option<f32>) {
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
            thickness.is_none(),
            thickness.unwrap_or(0.0),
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
        other
            .ink
            .extend(self.ink.into_iter().map(|r| r.shifted(dx, dy)));
        other
            .marks
            .extend(self.marks.iter().map(|m| m.shifted(dx, dy)));
        other
            .barlines
            .extend(self.barlines.into_iter().map(|(a, b)| (a + dx, b + dx)));
        other.refs.extend(
            self.refs
                .into_iter()
                .map(|(entry, what, r)| (entry, what, r.shifted(dx, dy))),
        );
        other.heads.extend(self.heads.into_iter().map(|h| Head {
            rect: h.rect.shifted(dx, dy),
            ..h
        }));
        for item in self.items {
            other.items.push(shift(item, dx, dy));
        }
    }
}

/// Points along the outer edge of the curve [`Out::arc`] draws, without
/// drawing it.
pub(crate) fn arc_points(x1: f32, y1: f32, x2: f32, y2: f32, height: f32) -> Vec<(f32, f32)> {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
    let (nx, ny) = (-dy / len, dx / len);
    let k = height / 0.75;
    let o1 = (x1 + dx * 0.2 + nx * k, y1 + dy * 0.2 + ny * k);
    let o2 = (x1 + dx * 0.8 + nx * k, y1 + dy * 0.8 + ny * k);
    (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (
                a * x1 + b * o1.0 + c * o2.0 + d * x2,
                a * y1 + b * o1.1 + c * o2.1 + d * y2,
            )
        })
        .collect()
}

/// The box of a line of text: ascent 0.75 and descent 0.25 of its size.
pub(crate) fn text_box(
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    align: Align,
    style: TextStyle,
) -> Rect {
    let w = text_width(text, size, style.is_bold());
    let x0 = match align {
        Align::Start => x,
        Align::Center => x - w / 2.0,
        Align::End => x - w,
    };
    Rect::new(x0, x0 + w, y - size * 0.75, y + size * 0.25)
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
