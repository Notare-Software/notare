//! Compares a render with a reference image, by the same rule as
//! `scripts/compare-goldens.mjs`: a pixel only differs when no pixel within
//! one pixel of it in the other image has a similar grey, checked both ways.
//! An image fails when more than 2% of the reference's ink pixels differ, or
//! more than 32 differ inside any 16 pixel square.

use crate::Image;

const MAX_MISMATCH: f64 = 0.02;
const CELL: usize = 16;
const MAX_PER_CELL: usize = 32;
const SHIFT: i64 = 1;
const TOLERANCE: i32 = 64;

/// The outcome of a comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// Pixels that differ.
    pub mismatched: usize,
    /// Ink pixels in the reference.
    pub ink: usize,
    /// Most differing pixels in one square.
    pub worst_cell: usize,
}

impl Comparison {
    /// True when the render matches the reference.
    pub fn ok(&self) -> bool {
        self.mismatched as f64 / self.ink.max(1) as f64 <= MAX_MISMATCH
            && self.worst_cell <= MAX_PER_CELL
    }
}

/// Grey value of every pixel, composited on white.
fn grey(image: &Image) -> Vec<u8> {
    image
        .rgba
        .chunks_exact(4)
        .map(|p| {
            let lum = 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
            (255.0 - (f64::from(p[3]) / 255.0) * (255.0 - lum)).round() as u8
        })
        .collect()
}

/// Compares two images of the same size. Returns `None` when the sizes differ.
pub fn compare(expected: &Image, actual: &Image) -> Option<Comparison> {
    if expected.width != actual.width || expected.height != actual.height {
        return None;
    }
    let (w, h) = (expected.width as i64, expected.height as i64);
    let a = grey(expected);
    let b = grey(actual);
    let near = |value: u8, other: &[u8], x: i64, y: i64| {
        for dy in -SHIFT..=SHIFT {
            let yy = y + dy;
            if yy < 0 || yy >= h {
                continue;
            }
            for dx in -SHIFT..=SHIFT {
                let xx = x + dx;
                if xx < 0 || xx >= w {
                    continue;
                }
                if (i32::from(other[(yy * w + xx) as usize]) - i32::from(value)).abs() <= TOLERANCE
                {
                    return true;
                }
            }
        }
        false
    };
    let cols = (w as usize).div_ceil(CELL);
    let mut cells = vec![0usize; cols * (h as usize).div_ceil(CELL)];
    let (mut mismatched, mut ink) = (0, 0);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if a[i] < 200 {
                ink += 1;
            }
            if !near(a[i], &b, x, y) || !near(b[i], &a, x, y) {
                mismatched += 1;
                cells[(y as usize / CELL) * cols + x as usize / CELL] += 1;
            }
        }
    }
    Some(Comparison {
        mismatched,
        ink,
        worst_cell: cells.into_iter().max().unwrap_or(0),
    })
}

/// Reads a PNG into an RGBA image.
pub fn read_png(bytes: &[u8]) -> Result<Image, png::DecodingError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buf)?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        other => panic!("unexpected PNG colour type {other:?}"),
    };
    Ok(Image {
        width: info.width,
        height: info.height,
        rgba,
    })
}
