//! The CPU backend: paints with [`vello_cpu`] into a pixel buffer, for
//! machines with no usable GPU (virtual machines, remote desktops, old or
//! blocklisted drivers) and when Force CPU rendering is on.
//!
//! It paints the same primitives as the GPU backend, so the golden tests hold
//! both to the same reference images.

use vello::kurbo::{Affine, Rect, Stroke};
use vello::peniko::{Color, Fill};
use vello_cpu::{Pixmap, RenderContext, RenderSettings, Resources};

use crate::frame::{Frame, Painted};
use crate::prims::{Face, Prim};
use crate::{Fonts, Image};

/// Largest side vello_cpu can draw, in pixels.
pub const MAX_SIDE: u32 = u16::MAX as u32;

/// Renders a display list to an image on a white background with
/// [`vello_cpu`]: the same size and output as [`crate::render_image`].
pub fn render_image_cpu(list: &notare_layout::DisplayList, staff_space: f64) -> Image {
    let width = (f64::from(list.width) * staff_space).round().max(1.0) as u32;
    let height = (f64::from(list.height) * staff_space).round().max(1.0) as u32;
    let mut frame = Frame::new(width, height, Color::WHITE);
    frame.push(crate::Layer::List {
        list: std::sync::Arc::new(list.clone()),
        origin: (0.0, 0.0),
        staff_space,
        ink: Color::BLACK,
    });
    render_frame(&frame)
}

/// Paints a frame into an RGBA image (opaque, so premultiplied and straight
/// alpha are the same). Frames larger than [`MAX_SIDE`] are cut to it.
pub fn render_frame(frame: &Frame) -> Image {
    let width = frame.width.clamp(1, MAX_SIDE) as u16;
    let height = frame.height.clamp(1, MAX_SIDE) as u16;
    let mut ctx = RenderContext::new_with(width, height, RenderSettings::default());
    let mut resources = Resources::new();
    ctx.set_paint(frame.background);
    ctx.fill_rect(&Rect::new(0.0, 0.0, f64::from(width), f64::from(height)));
    for painted in frame.painted() {
        paint(&mut ctx, &mut resources, &painted);
    }
    ctx.flush();
    let mut pixmap = Pixmap::new(width, height);
    ctx.render(&mut pixmap, &mut resources);
    Image {
        width: u32::from(width),
        height: u32::from(height),
        rgba: pixmap.data_as_u8_slice().to_vec(),
    }
}

fn paint(ctx: &mut RenderContext, resources: &mut Resources, painted: &Painted) {
    let fonts = Fonts::bundled();
    ctx.set_paint(painted.color);
    ctx.set_fill_rule(Fill::NonZero);
    for prim in &painted.prims {
        match prim {
            Prim::Fill(path) => {
                ctx.set_transform(painted.transform);
                ctx.fill_path(path);
            }
            Prim::Stroke(path, width) => {
                ctx.set_transform(painted.transform);
                ctx.set_stroke(Stroke::new(*width).with_caps(vello::kurbo::Cap::Butt));
                ctx.stroke_path(path);
            }
            Prim::Glyphs(run) => {
                let data = match run.face {
                    Face::Music => &fonts.music,
                    Face::Text => &fonts.text,
                    Face::TextBold => &fonts.text_bold,
                };
                ctx.set_transform(painted.transform * run.transform);
                let glyphs = run.glyphs.iter().map(|g| vello_cpu::Glyph {
                    id: g.id,
                    x: g.x,
                    y: g.y,
                });
                // Unhinted, like the GPU backend.
                let _ = ctx
                    .glyph_run(resources, data)
                    .font_size(run.size)
                    .hint(false)
                    .fill_glyphs(glyphs);
            }
        }
    }
    ctx.set_transform(Affine::IDENTITY);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Layer;

    #[test]
    fn paints_a_frame() {
        let mut frame = Frame::new(40, 20, Color::WHITE);
        frame.push(Layer::Rect {
            rect: (10.0, 5.0, 20.0, 15.0),
            color: Color::BLACK,
        });
        let image = render_frame(&frame);
        assert_eq!(image.rgba.len(), 40 * 20 * 4);
        let px = |x: usize, y: usize| &image.rgba[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4];
        assert_eq!(px(15, 10), [0, 0, 0, 255]);
        assert_eq!(px(2, 2), [255, 255, 255, 255]);
    }
}
