//! Bravura glyph outlines for drawing a single music glyph outside a score,
//! such as on a button, centred by its ink rather than by the font's line box.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

use crate::BRAVURA;

/// One piece of an outline, in em units with y pointing down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    /// Starts a new contour.
    MoveTo(f32, f32),
    /// A straight line.
    LineTo(f32, f32),
    /// A quadratic curve: control point, then end point.
    QuadTo(f32, f32, f32, f32),
    /// A cubic curve: two control points, then end point.
    CurveTo(f32, f32, f32, f32, f32, f32),
    /// Closes the contour.
    Close,
}

/// A glyph's outline and its ink bounds, in em units with y pointing down.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// The contours.
    pub segments: Vec<Segment>,
    /// Ink bounds: left, top, right, bottom.
    pub bounds: [f32; 4],
}

#[derive(Default)]
struct Pen(Vec<Segment>);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Segment::MoveTo(x, -y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Segment::LineTo(x, -y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.push(Segment::QuadTo(cx, -cy, x, -y));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.push(Segment::CurveTo(cx0, -cy0, cx1, -cy1, x, -y));
    }
    fn close(&mut self) {
        self.0.push(Segment::Close);
    }
}

/// The outline of a Bravura glyph at a size of 1 em, or `None` if Bravura
/// has no glyph for the character.
pub fn music_outline(c: char) -> Option<Outline> {
    let font = FontRef::new(BRAVURA).ok()?;
    let id = font.charmap().map(c)?;
    let glyph = font.outline_glyphs().get(id)?;
    let mut pen = Pen::default();
    glyph
        .draw(
            DrawSettings::unhinted(Size::new(1.0), LocationRef::default()),
            &mut pen,
        )
        .ok()?;
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut grow = |x: f32, y: f32| {
        bounds = [
            bounds[0].min(x),
            bounds[1].min(y),
            bounds[2].max(x),
            bounds[3].max(y),
        ];
    };
    // Control points bound the curve, close enough for centring.
    for s in &pen.0 {
        match *s {
            Segment::MoveTo(x, y) | Segment::LineTo(x, y) => grow(x, y),
            Segment::QuadTo(a, b, x, y) => {
                grow(a, b);
                grow(x, y);
            }
            Segment::CurveTo(a, b, c, d, x, y) => {
                grow(a, b);
                grow(c, d);
                grow(x, y);
            }
            Segment::Close => {}
        }
    }
    if bounds[0] > bounds[2] {
        return None;
    }
    Some(Outline {
        segments: pen.0,
        bounds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_note_stands_above_its_baseline() {
        let o = music_outline('\u{E1D5}').expect("metNoteQuarterUp");
        // The stem rises about 2.75 staff spaces (0.69 em) above the origin.
        assert!(o.bounds[1] < -0.6 && o.bounds[3] > 0.1, "{:?}", o.bounds);
        assert!(music_outline('a').is_none());
    }
}
