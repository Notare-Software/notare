//! Chord Diagrams: a piece of the fretboard with the strings upright, the
//! lowest on the left, as it is held up in front of you.

use notare_engine::diagrams::Shape;

use crate::display::{Align, TextStyle};
use crate::out::Out;
use crate::text::text_width;

/// Room between two strings.
const STRING: f32 = 0.95;
/// Room between two frets.
const FRET: f32 = 1.15;
/// The strings and frets.
const THIN: f32 = 0.12;
/// The nut, which stands for the capo too.
const NUT: f32 = 0.36;
/// The radius of a finger's dot.
const DOT: f32 = 0.37;
/// The radius of an open string's circle, and half the cross of a string that
/// is not played.
const SIGN: f32 = 0.26;
/// How far the circles and crosses are above the top line.
const SIGN_ROOM: f32 = 0.5;
/// The size of the fret number beside the diagram.
const NUMBER: f32 = 1.3;
/// The size of the finger numbers below it.
const FINGER: f32 = 1.1;

/// The number beside a diagram that starts further up the neck.
fn number(shape: &Shape) -> Option<String> {
    let first = shape.window().0;
    (first > 1).then(|| format!("{first}fr"))
}

/// How far a diagram reaches left and right of its middle.
pub(crate) fn reach(shape: &Shape) -> (f32, f32) {
    let half = grid_width(shape) / 2.0;
    let right = number(shape).map_or(DOT, |n| 0.4 + text_width(&n, NUMBER, false));
    (half + DOT, half + right)
}

fn grid_width(shape: &Shape) -> f32 {
    shape.frets.len().saturating_sub(1) as f32 * STRING
}

/// Draws a diagram with its middle at `cx` and its lowest fret line at 0.
pub(crate) fn draw(o: &mut Out, shape: &Shape, cx: f32) {
    let strings = shape.frets.len();
    let (first, last) = shape.window();
    let rows = f32::from(last - first + 1);
    let (left, right) = (cx - grid_width(shape) / 2.0, cx + grid_width(shape) / 2.0);
    let top = -rows * FRET;
    // String 1 is the highest, on the right.
    let x = |string: usize| right - string as f32 * STRING;
    let y = |fret: u8| top + (f32::from(fret - first) + 0.5) * FRET;

    for string in 0..strings {
        o.line(x(string), top, x(string), 0.0, THIN);
    }
    for row in 0..=(last - first + 1) {
        let y = top + f32::from(row) * FRET;
        o.line(left, y, right, y, THIN);
    }
    if first == 1 {
        let y = top - (NUT - THIN) / 2.0;
        o.line(left, y, right, y, NUT);
    } else if let Some(number) = number(shape) {
        let y = y(first) + NUMBER * 0.36;
        o.text(
            &number,
            right + 0.4,
            y,
            NUMBER,
            Align::Start,
            TextStyle::Plain,
        );
    }
    for barre in &shape.barres {
        let (from, to) = (usize::from(barre.from) - 1, usize::from(barre.to) - 1);
        o.line(x(to), y(barre.fret), x(from), y(barre.fret), DOT * 1.5);
        o.disc(x(from), y(barre.fret), DOT);
        o.disc(x(to), y(barre.fret), DOT);
    }
    for (string, fret) in shape.frets.iter().enumerate() {
        let (x, sign) = (x(string), top - SIGN_ROOM - NUT / 2.0);
        match fret {
            None => {
                o.line(x - SIGN, sign - SIGN, x + SIGN, sign + SIGN, THIN);
                o.line(x - SIGN, sign + SIGN, x + SIGN, sign - SIGN, THIN);
            }
            Some(0) => o.circle(x, sign, SIGN, THIN),
            Some(fret) => o.disc(x, y(*fret), DOT),
        }
    }
    for (string, finger) in shape.fingers.iter().enumerate() {
        if let Some(finger) = finger {
            let y = FINGER * 0.75 + 0.25;
            o.text(
                finger,
                x(string),
                y,
                FINGER,
                Align::Center,
                TextStyle::Plain,
            );
        }
    }
}
