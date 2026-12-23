//! Paints the board (the editing canvas) and Preview into frames.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use iced::Vector;
use notare_layout::{Align, DisplayList, EventBox, Item, NoteBox};
use notare_vello::{Frame, Layer};
use vello::peniko::Color;

use crate::board::{Block, BlockKind, Board, HEADER, MARGIN, SHELF_HEADING};
use crate::style::{Look, vello as vc};
use crate::surface::Painter;

/// Pixels per staff space at zoom 1.
pub const BASE_STAFF_SPACE: f32 = 9.0;

/// The canvas's colors, from the design tokens: the desk and headers follow
/// the chrome (light or dark), the strips follow the page (white, dark or
/// sepia), and marks use the accent and the voice colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The desk around the strips.
    pub desk: Color,
    /// The strips' paper.
    pub paper: Color,
    /// Notes, staves and text on the paper.
    pub ink: Color,
    /// Greyed source music in an expanded linked repeat.
    pub linked: Color,
    /// Section header band.
    pub header: Color,
    /// Header band of the selected section.
    pub header_selected: Color,
    /// Header text.
    pub header_text: Color,
    /// Header details and the Shelf heading.
    pub muted: Color,
    /// Selection outline, caret, shadow note.
    pub accent: Color,
    /// Accent at 40%: a hovered strip's border.
    pub hover: Color,
    /// The shadow note under the pointer.
    pub shadow: Color,
    /// A strip's resting border.
    pub border: Color,
    /// Selected notes, per voice.
    pub voices: [Color; 4],
    /// The device frame in Preview.
    pub bezel: Color,
}

impl Palette {
    /// The palette for a look.
    pub fn new(look: Look) -> Self {
        let c = look.chrome;
        let page = look.page;
        // On a dark page the light accent reads; on paper, the deep one.
        let page_dark = page.paper.luminance() < 0.2;
        let accent = if page_dark {
            notare_theme::Chrome::DARK.accent
        } else {
            notare_theme::Chrome::LIGHT.accent
        };
        Palette {
            desk: vc(c.canvas),
            paper: vc(page.paper),
            ink: vc(page.ink),
            linked: vc(page.ink.with_alpha(0.4)),
            header: vc(c.window),
            header_selected: vc(c.accent_tint.over(c.window)),
            header_text: vc(c.text),
            muted: vc(c.text_secondary),
            accent: vc(accent),
            hover: vc(c.accent.with_alpha(0.4)),
            shadow: vc(accent.with_alpha(0.5)),
            border: vc(c.border),
            voices: notare_theme::score::VOICES.map(vc),
            bezel: vc(notare_theme::Chrome::DARK.raised),
        }
    }
}

impl Default for Palette {
    fn default() -> Self {
        Palette::new(Look::new(
            notare_theme::Mode::Light,
            notare_theme::PageTheme::Light,
            crate::style::Density::Regular,
        ))
    }
}

/// Corner radius of the strips, logical pixels.
const STRIP_RADIUS: f32 = notare_theme::tokens::radius::PANEL;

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

/// The states of note input the caret shows, each with its own shape, so they
/// can show together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaretShape {
    /// Re-input pitches (Lock duration): dotted.
    pub locked: bool,
    /// Insert mode: a bar across each end.
    pub insert: bool,
    /// Chord mode: a plus at the top.
    pub chord: bool,
    /// Rest mode: a short block at the middle.
    pub rest: bool,
    /// Grace notes: half the height.
    pub grace: bool,
    /// Force Duration on: a ring at the foot.
    pub forced: bool,
}

impl CaretShape {
    /// The parts of a caret of width `w` from `(x, top)` to `bottom`, with
    /// `s` pixels to a staff space.
    fn layers(self, x: f64, top: f64, bottom: f64, w: f64, s: f64, color: Color) -> Vec<Layer> {
        let mut out = Vec::new();
        let mut rect = |l: f64, t: f64, r: f64, b: f64| {
            out.push(Layer::Rect {
                rect: (l, t, r, b),
                color,
            });
        };
        let mid = x + w / 2.0;
        let top = if self.grace {
            (top + bottom) / 2.0
        } else {
            top
        };
        if self.locked {
            let dash = 1.5 * w;
            let mut y = top;
            while y < bottom {
                rect(x, y, x + w, (y + dash).min(bottom));
                y += dash * 2.0;
            }
        } else {
            rect(x, top, x + w, bottom);
        }
        let arm = 0.7 * s;
        if self.insert {
            for y in [top, bottom - w] {
                rect(mid - arm, y, mid + arm, y + w);
            }
        }
        if self.chord {
            let y = top - 1.2 * s;
            let arm = 0.5 * s;
            rect(mid - arm, y - w / 2.0, mid + arm, y + w / 2.0);
            rect(mid - w / 2.0, y - arm, mid + w / 2.0, y + arm);
        }
        if self.rest {
            let y = (top + bottom) / 2.0;
            rect(mid - arm, y - 0.25 * s, mid + arm, y + 0.25 * s);
        }
        if self.forced {
            let r = 0.45 * s;
            let y = bottom + r + 0.2 * s;
            out.push(Layer::RoundOutline {
                rect: (mid - r, y - r, mid + r, y + r),
                radius: r,
                color,
                width: w,
            });
        }
        out
    }
}

/// The editor's marks on top of the music.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    /// The selected block (section selection).
    pub block: Option<usize>,
    /// Selected event boxes: (block, box, voice).
    pub events: Vec<(usize, EventBox, usize)>,
    /// The chosen note of a selected chord: (block, box, voice).
    pub note: Option<(usize, NoteBox, usize)>,
    /// The block under the pointer.
    pub hover: Option<usize>,
    /// Note input is on in this block's section: its header is tinted.
    pub input_block: Option<usize>,
    /// The note input caret: (block, x in the strip, staff top, staff
    /// height).
    pub caret: Option<(usize, f32, f32, f32)>,
    /// On a tab staff, the height in the strip of the string a fret goes on.
    pub string: Option<f32>,
    /// What the caret shows about how notes are typed.
    pub caret_shape: CaretShape,
    /// A selected passage: (block, left, top, right, bottom) in the strip.
    pub ranges: Vec<(usize, f32, f32, f32, f32)>,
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
    /// Colors.
    pub palette: Palette,
}

impl Painter for BoardPainter {
    #[expect(clippy::too_many_lines, reason = "from before the limit")]
    fn frame(&self, width: u32, height: u32, scale: f32) -> Frame {
        let colors = self.palette;
        let mut frame = Frame::new(width, height, colors.desk);
        let radius = f64::from(STRIP_RADIUS * scale);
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
                color: colors.muted,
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
            // The header band with rounded top corners, then the paper
            // below it with rounded bottom corners.
            let header_bottom = px(0.0, block.y + HEADER).1.min(b);
            let selected = self.marks.block == Some(i);
            let tinted = selected || self.marks.input_block == Some(i);
            frame.push(Layer::RoundRect {
                rect: (l, t, r, b),
                radius,
                color: if tinted {
                    colors.header_selected
                } else {
                    colors.header
                },
            });
            if b - header_bottom > 1.0 {
                frame.push(Layer::RoundRect {
                    rect: (l, header_bottom, r, b),
                    radius,
                    color: colors.paper,
                });
                frame.push(Layer::Rect {
                    rect: (l, header_bottom, r, (header_bottom + radius).min(b)),
                    color: colors.paper,
                });
            }
            frame.push(Layer::Line {
                from: (l, header_bottom),
                to: (r, header_bottom),
                color: colors.border,
                width: f64::from(scale),
            });
            let baseline = t + (header_bottom.min(b) - t) * 0.62;
            let title_x = l + 8.0 * f64::from(scale);
            let (title, color) = match block.kind {
                BlockKind::LinkedRepeat { expanded, .. } => (
                    format!("{} {}", if expanded { "−" } else { "+" }, block.title),
                    colors.muted,
                ),
                _ => (block.title.clone(), colors.header_text),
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
                color: colors.muted,
                bold: false,
                align: Align::Start,
            });
            let (edge, w) = if selected {
                (colors.accent, 2.0)
            } else if self.marks.hover == Some(i) {
                (colors.hover, 1.5)
            } else {
                (colors.border, 1.0)
            };
            frame.push(Layer::RoundOutline {
                rect: (l, t, r, b),
                radius,
                color: edge,
                width: w * f64::from(scale),
            });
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
                ink: if greyed { colors.linked } else { colors.ink },
            });
            if let Some(lyrics) = &strip.lyrics {
                frame.push(Layer::List {
                    list: Arc::clone(lyrics),
                    origin,
                    staff_space: s,
                    ink: colors.ink,
                });
            }
        }

        // Selection, caret and shadow note.
        // A selected note: a box in its voice's color, 1 px outline over
        // an 8% fill.
        for (bi, ev, voice) in &self.marks.events {
            let Some(block) = self.board.blocks.get(*bi) else {
                continue;
            };
            let (sx, sy) = block.strip_origin();
            let (l, t) = px(sx + ev.x - 0.3, sy + ev.top - 0.6);
            let (r, b) = px(sx + ev.x + ev.width + 0.3, sy + ev.bottom + 0.6);
            let color = colors.voices[(*voice).min(3)];
            frame.push(Layer::RoundRect {
                rect: (l, t, r, b),
                radius: 2.0 * f64::from(scale),
                color: color.with_alpha(0.12),
            });
            frame.push(Layer::RoundOutline {
                rect: (l, t, r, b),
                radius: 2.0 * f64::from(scale),
                color,
                width: f64::from(scale),
            });
        }
        // One note of the chord: a stronger box around its notehead.
        if let Some((bi, note, voice)) = &self.marks.note
            && let Some(block) = self.board.blocks.get(*bi)
        {
            let (sx, sy) = block.strip_origin();
            let (l, t) = px(sx + note.left - 0.15, sy + note.top - 0.05);
            let (r, b) = px(sx + note.right + 0.15, sy + note.bottom + 0.05);
            let color = colors.voices[(*voice).min(3)];
            frame.push(Layer::RoundRect {
                rect: (l, t, r, b),
                radius: 2.0 * f64::from(scale),
                color: color.with_alpha(0.35),
            });
            frame.push(Layer::RoundOutline {
                rect: (l, t, r, b),
                radius: 2.0 * f64::from(scale),
                color,
                width: 1.5 * f64::from(scale),
            });
        }
        // A selected passage: an accent box over its staves.
        for &(bi, l, t, r, b) in &self.marks.ranges {
            let Some(block) = self.board.blocks.get(bi) else {
                continue;
            };
            let (sx, sy) = block.strip_origin();
            let (l, t) = px(sx + l, sy + t);
            let (r, b) = px(sx + r, sy + b);
            frame.push(Layer::RoundRect {
                rect: (l, t, r, b),
                radius: 2.0 * f64::from(scale),
                color: colors.accent.with_alpha(0.10),
            });
            frame.push(Layer::RoundOutline {
                rect: (l, t, r, b),
                radius: 2.0 * f64::from(scale),
                color: colors.accent,
                width: f64::from(scale),
            });
        }
        if let Some((bi, x, top, height)) = self.marks.caret
            && let Some(block) = self.board.blocks.get(bi)
        {
            let (sx, sy) = block.strip_origin();
            let (cx, t) = px(sx + x - 0.4, sy + top - 1.5);
            let (_, b) = px(0.0, sy + top + height + 1.5);
            let w = 2.0 * f64::from(scale);
            if let Some(y) = self.marks.string {
                let (l, t) = px(sx + x - 0.4, sy + y - 0.75);
                let (r, b) = px(sx + x + 1.6, sy + y + 0.75);
                frame.push(Layer::RoundRect {
                    rect: (l, t, r, b),
                    radius: 2.0 * f64::from(scale),
                    color: colors.accent.with_alpha(0.25),
                });
            }
            let shape = self.marks.caret_shape;
            for layer in shape.layers(cx, t, b, w, s, colors.accent) {
                frame.push(layer);
            }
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
                ink: colors.shadow,
            });
        }

        // Once a section's own instrument names scroll off to the left, each
        // staff shows its name small under its bottom left corner, pinned to
        // the window's left edge while the section is in view.
        let pad = 6.0 * f64::from(scale);
        let chip = f64::from(small) * 0.42;
        for block in self.board.blocks.iter().filter(|b| visible(b)) {
            let Some(strip) = &block.strip else { continue };
            let (sx, sy) = block.strip_origin();
            let Some(first) = strip.map.bars.first() else {
                continue;
            };
            // Half the name column gone means the names can't be read.
            if px(sx + first.left * 0.5, 0.0).0 >= 0.0 {
                continue;
            }
            let left = px(block.x, 0.0).0.max(0.0) + pad;
            let right = px(block.x + block.width, 0.0).0;
            for staff in &strip.map.staves {
                let name = self
                    .board
                    .names
                    .get(&staff.instrument)
                    .cloned()
                    .unwrap_or_default();
                let wide = name.chars().count() as f64 * f64::from(small) * 0.56 + 2.0 * chip;
                if left + wide > right {
                    continue;
                }
                let (_, y) = px(0.0, sy + staff.top + staff.height + 1.9);
                frame.push(Layer::Rect {
                    rect: (
                        left - chip,
                        y - f64::from(small) * 0.95,
                        left - chip + wide,
                        y + f64::from(small) * 0.35,
                    ),
                    color: colors.paper.with_alpha(0.9),
                });
                frame.push(Layer::Text {
                    text: name,
                    at: (left, y),
                    size: small,
                    color: colors.ink,
                    bold: false,
                    align: Align::Start,
                });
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
        format!("{:?}", self.palette).hash(&mut h);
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
    /// Colors.
    pub palette: Palette,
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
        let colors = self.palette;
        let mut frame = Frame::new(width, height, colors.desk);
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
            color: colors.bezel,
        });
        frame.push(Layer::Rect {
            rect: (p(left), p(top), p(left + dw * k), p(top + dh * k)),
            color: colors.paper,
        });
        frame.push(Layer::List {
            list: Arc::clone(&self.list),
            origin: (p(left - self.scroll.x * k), p(top - self.scroll.y * k)),
            staff_space: p(self.staff_space * k),
            ink: colors.ink,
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
                color: colors.desk,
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
                color: colors.bezel,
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
        format!("{:?}", self.palette).hash(&mut h);
        h.finish()
    }
}
