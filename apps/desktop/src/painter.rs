//! Paints the board (the editing canvas) and Preview into frames.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use iced::Vector;
use notare_layout::{Align, DisplayList, EventBox, Item};
use notare_vello::{Frame, Layer};
use vello::peniko::Color;

use crate::board::{Block, BlockKind, Board, HEADER, MARGIN, SHELF_HEADING};
use crate::surface::{PAPER, Painter};

/// Pixels per staff space at zoom 1.
pub const BASE_STAFF_SPACE: f32 = 9.0;
/// Width of the pinned instrument-name gutter, in logical pixels.
pub const GUTTER: f32 = 92.0;

/// Colours.
pub mod colors {
    use vello::peniko::Color;

    /// Ink.
    pub const INK: Color = Color::BLACK;
    /// Greyed-out music (linked repeats).
    pub const GREY: Color = Color::from_rgb8(0x9a, 0xa0, 0xa6);
    /// Selection and caret.
    pub const ACCENT: Color = Color::from_rgb8(0x1f, 0x6f, 0xeb);
    /// Selection fill.
    pub const SELECTION: Color = Color::from_rgba8(0x1f, 0x6f, 0xeb, 0x40);
    /// Section header background.
    pub const HEADER: Color = Color::from_rgb8(0xf1, 0xf3, 0xf5);
    /// Selected section header background.
    pub const HEADER_SELECTED: Color = Color::from_rgb8(0xdc, 0xe8, 0xfb);
    /// Header text details.
    pub const MUTED: Color = Color::from_rgb8(0x5f, 0x63, 0x68);
    /// The board's background around the sections.
    pub const DESK: Color = Color::from_rgb8(0xe8, 0xea, 0xed);
}

/// Pan and zoom of the board.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Top-left corner of the visible area, in logical pixels at this zoom.
    pub offset: Vector,
    /// Zoom; 1 is [`BASE_STAFF_SPACE`] pixels per staff space.
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            offset: Vector::ZERO,
            zoom: 1.0,
        }
    }
}

impl Camera {
    /// Logical pixels per staff space.
    pub fn staff_space(&self) -> f32 {
        BASE_STAFF_SPACE * self.zoom
    }

    /// Board position (sp) of a point on the surface (logical px).
    pub fn to_board(self, x: f32, y: f32) -> (f32, f32) {
        let s = self.staff_space();
        ((x + self.offset.x) / s, (y + self.offset.y) / s)
    }

    /// Surface position (logical px) of a board position (sp).
    pub fn to_screen(self, x: f32, y: f32) -> (f32, f32) {
        let s = self.staff_space();
        (x * s - self.offset.x, y * s - self.offset.y)
    }
}

/// The editor's marks on top of the music.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    /// The selected block (section selection).
    pub block: Option<usize>,
    /// Selected event boxes: (block, box).
    pub events: Vec<(usize, EventBox)>,
    /// The note input caret: (block, x in the strip, staff top).
    pub caret: Option<(usize, f32, f32)>,
    /// The shadow note under the mouse: (block, x, y) in the strip, centre
    /// of the notehead.
    pub shadow: Option<(usize, f32, f32)>,
}

/// Paints the board under a camera with marks.
pub struct BoardPainter {
    /// The board.
    pub board: Arc<Board>,
    /// The camera.
    pub camera: Camera,
    /// The marks.
    pub marks: Marks,
    /// Changes with the board.
    pub revision: u64,
}

impl Painter for BoardPainter {
    fn frame(&self, width: u32, height: u32, scale: f32) -> Frame {
        let mut frame = Frame::new(width, height, colors::DESK);
        let s = f64::from(self.camera.staff_space() * scale);
        let ox = f64::from(self.camera.offset.x * scale);
        let oy = f64::from(self.camera.offset.y * scale);
        let px = |x: f32, y: f32| (f64::from(x) * s - ox, f64::from(y) * s - oy);
        let (w, h) = (f64::from(width), f64::from(height));
        let visible = |b: &Block| {
            let (l, t) = px(b.x, b.y);
            let (r, bt) = px(b.x + b.width, b.y + b.height);
            r >= 0.0 && bt >= 0.0 && l <= w && t <= h
        };
        let text_size = (f64::from(scale) * 13.0) as f32;
        let small = (f64::from(scale) * 11.0) as f32;

        if let Some(y) = self.board.shelf_y {
            let (x0, y0) = px(MARGIN, y + SHELF_HEADING * 0.7);
            frame.push(Layer::Text {
                text: "Shelf: sections not in the arrangement".into(),
                at: (x0, y0),
                size: text_size,
                color: colors::MUTED,
                bold: true,
                align: Align::Start,
            });
        }

        for (i, block) in self.board.blocks.iter().enumerate() {
            if !visible(block) {
                continue;
            }
            let (l, t) = px(block.x, block.y);
            let (r, b) = px(block.x + block.width, block.y + block.height);
            // Paper behind the block, then the header band.
            frame.push(Layer::Rect {
                rect: (l, t, r, b),
                color: PAPER,
            });
            let header_bottom = px(0.0, block.y + HEADER).1;
            let selected = self.marks.block == Some(i);
            frame.push(Layer::Rect {
                rect: (l, t, r, header_bottom.min(b)),
                color: if selected {
                    colors::HEADER_SELECTED
                } else {
                    colors::HEADER
                },
            });
            let baseline = t + (header_bottom.min(b) - t) * 0.62;
            let title_x = l + 8.0 * f64::from(scale);
            let (title, color) = match block.kind {
                BlockKind::LinkedRepeat { expanded, .. } => (
                    format!("{} {}", if expanded { "−" } else { "+" }, block.title),
                    colors::MUTED,
                ),
                _ => (block.title.clone(), colors::INK),
            };
            frame.push(Layer::Text {
                text: title.clone(),
                at: (title_x, baseline),
                size: text_size,
                color,
                bold: true,
                align: Align::Start,
            });
            let title_w = notare_layout::text::text_width(&title, text_size, true);
            frame.push(Layer::Text {
                text: block.details.clone(),
                at: (
                    title_x + f64::from(title_w) + 12.0 * f64::from(scale),
                    baseline,
                ),
                size: small,
                color: colors::MUTED,
                bold: false,
                align: Align::Start,
            });
            if selected {
                frame.push(Layer::Outline {
                    rect: (l, t, r, b),
                    color: colors::ACCENT,
                    width: 2.0 * f64::from(scale),
                });
            }
            let Some(strip) = &block.strip else {
                continue;
            };
            let (sx, sy) = block.strip_origin();
            let origin = px(sx, sy);
            let greyed = matches!(block.kind, BlockKind::LinkedRepeat { .. });
            frame.push(Layer::List {
                list: Arc::clone(&strip.list),
                origin,
                staff_space: s,
                ink: if greyed { colors::GREY } else { colors::INK },
            });
            if let Some(lyrics) = &strip.lyrics {
                frame.push(Layer::List {
                    list: Arc::clone(lyrics),
                    origin,
                    staff_space: s,
                    ink: colors::INK,
                });
            }
        }

        // Selection, caret and shadow note.
        for (bi, ev) in &self.marks.events {
            let Some(block) = self.board.blocks.get(*bi) else {
                continue;
            };
            let (sx, sy) = block.strip_origin();
            let (l, t) = px(sx + ev.x - 0.25, sy + ev.top - 0.6);
            let (r, b) = px(sx + ev.x + ev.width + 0.25, sy + ev.bottom + 0.6);
            frame.push(Layer::Rect {
                rect: (l, t, r, b),
                color: colors::SELECTION,
            });
        }
        if let Some((bi, x, top)) = self.marks.caret
            && let Some(block) = self.board.blocks.get(bi)
        {
            let (sx, sy) = block.strip_origin();
            let (cx, t) = px(sx + x - 0.4, sy + top - 1.5);
            let (_, b) = px(0.0, sy + top + 5.5);
            frame.push(Layer::Rect {
                rect: (cx, t, cx + 2.0 * f64::from(scale), b),
                color: colors::ACCENT,
            });
        }
        if let Some((bi, x, y)) = self.marks.shadow
            && let Some(block) = self.board.blocks.get(bi)
        {
            let (sx, sy) = block.strip_origin();
            let list = DisplayList {
                version: notare_layout::DISPLAY_LIST_VERSION,
                width: 2.0,
                height: 2.0,
                items: vec![Item::Glyph {
                    codepoint: 0xE0A4,
                    x: 0.0,
                    y: 0.0,
                    scale: 1.0,
                }],
            };
            frame.push(Layer::List {
                list: Arc::new(list),
                origin: px(sx + x, sy + y),
                staff_space: s,
                ink: colors::ACCENT,
            });
        }

        // Pinned instrument names once the strips' own names scroll away.
        if self.camera.offset.x > 4.0 * self.camera.staff_space() {
            let gw = f64::from(GUTTER * scale);
            frame.push(Layer::Rect {
                rect: (0.0, 0.0, gw, h),
                color: Color::from_rgba8(0xff, 0xff, 0xff, 0xf0),
            });
            frame.push(Layer::Line {
                from: (gw, 0.0),
                to: (gw, h),
                color: colors::GREY,
                width: f64::from(scale),
            });
            for block in self.board.blocks.iter().filter(|b| visible(b)) {
                let Some(strip) = &block.strip else { continue };
                let (_, sy) = block.strip_origin();
                for staff in &strip.map.staves {
                    let name = self
                        .board
                        .names
                        .get(&staff.instrument)
                        .cloned()
                        .unwrap_or_default();
                    let (_, y) = px(0.0, sy + staff.top + 2.5);
                    frame.push(Layer::Text {
                        text: name,
                        at: (gw - 8.0 * f64::from(scale), y),
                        size: small,
                        color: colors::INK,
                        bold: false,
                        align: Align::End,
                    });
                }
            }
        }
        frame
    }

    fn key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.revision.hash(&mut h);
        self.camera.offset.x.to_bits().hash(&mut h);
        self.camera.offset.y.to_bits().hash(&mut h);
        self.camera.zoom.to_bits().hash(&mut h);
        format!("{:?}", self.marks).hash(&mut h);
        h.finish()
    }
}

/// Device frames for Preview: (name, width, height) in logical pixels, portrait.
pub const DEVICES: [(&str, f32, f32); 3] = [
    ("Phone", 390.0, 844.0),
    ("Tablet", 820.0, 1180.0),
    ("Desktop", 1280.0, 800.0),
];

/// Paints Preview: the viewer's layout inside a device frame.
pub struct PreviewPainter {
    /// The laid-out score.
    pub list: Arc<DisplayList>,
    /// Pixels per staff space in the device.
    pub staff_space: f32,
    /// The device viewport, logical pixels.
    pub device: (f32, f32),
    /// Scroll inside the device, device pixels.
    pub scroll: Vector,
    /// Changes with the layout.
    pub revision: u64,
}

impl PreviewPainter {
    /// Fits the device in the surface: (scale, left, top) in surface pixels.
    pub fn fit(&self, width: f32, height: f32) -> (f32, f32, f32) {
        let margin = 24.0;
        let (dw, dh) = self.device;
        let k = ((width - 2.0 * margin) / dw)
            .min((height - 2.0 * margin) / dh)
            .clamp(0.1, 2.0);
        ((k), (width - dw * k) / 2.0, (height - dh * k) / 2.0)
    }
}

impl Painter for PreviewPainter {
    fn frame(&self, width: u32, height: u32, scale: f32) -> Frame {
        let mut frame = Frame::new(width, height, colors::DESK);
        let (lw, lh) = (width as f32 / scale, height as f32 / scale);
        let (k, left, top) = self.fit(lw, lh);
        let (dw, dh) = self.device;
        let p = |v: f32| f64::from(v * scale);
        let bezel = 10.0;
        frame.push(Layer::Rect {
            rect: (
                p(left - bezel),
                p(top - bezel),
                p(left + dw * k + bezel),
                p(top + dh * k + bezel),
            ),
            color: Color::from_rgb8(0x20, 0x21, 0x24),
        });
        frame.push(Layer::Rect {
            rect: (p(left), p(top), p(left + dw * k), p(top + dh * k)),
            color: PAPER,
        });
        frame.push(Layer::List {
            list: Arc::clone(&self.list),
            origin: (p(left - self.scroll.x * k), p(top - self.scroll.y * k)),
            staff_space: p(self.staff_space * k),
            ink: colors::INK,
        });
        // Cover what spills outside the screen with the desk colour.
        let (w, h) = (f64::from(width), f64::from(height));
        let (sl, st, sr, sb) = (
            p(left - bezel),
            p(top - bezel),
            p(left + dw * k + bezel),
            p(top + dh * k + bezel),
        );
        for rect in [
            (0.0, 0.0, w, st),
            (0.0, sb, w, h),
            (0.0, st, sl, sb),
            (sr, st, w, sb),
        ] {
            frame.push(Layer::Rect {
                rect,
                color: colors::DESK,
            });
        }
        // The bezel again over the spill.
        for (a, b, c, d) in [
            (sl, st, sr, p(top)),
            (sl, p(top + dh * k), sr, sb),
            (sl, p(top), p(left), p(top + dh * k)),
            (p(left + dw * k), p(top), sr, p(top + dh * k)),
        ] {
            frame.push(Layer::Rect {
                rect: (a, b, c, d),
                color: Color::from_rgb8(0x20, 0x21, 0x24),
            });
        }
        frame
    }

    fn key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.revision.hash(&mut h);
        self.scroll.x.to_bits().hash(&mut h);
        self.scroll.y.to_bits().hash(&mut h);
        self.device.0.to_bits().hash(&mut h);
        self.device.1.to_bits().hash(&mut h);
        h.finish()
    }
}
