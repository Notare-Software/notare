//! Exact musical time as fractions of a whole note.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Mul, Sub};

use serde::{Deserialize, Serialize};

/// A rational number of whole notes, stored in JSON as `[numerator, denominator]`.
///
/// Positions and durations are never floats or fixed ticks, so tuplets stay exact.
/// A fraction is kept as written when loaded (so files round-trip unchanged);
/// arithmetic results are always reduced.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(try_from = "[i64; 2]", into = "[i64; 2]")]
pub struct Fraction {
    num: i64,
    den: i64,
}

impl Default for Fraction {
    fn default() -> Self {
        Fraction::ZERO
    }
}

/// Error for a fraction whose denominator is zero or negative.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("fraction denominator must be positive, got {0}")]
pub struct BadDenominator(pub i64);

impl Fraction {
    /// Zero whole notes.
    pub const ZERO: Fraction = Fraction { num: 0, den: 1 };

    /// Creates a reduced fraction. Panics if `den` is not positive.
    pub fn new(num: i64, den: i64) -> Self {
        Self::try_new(num, den)
            .expect("fraction denominator must be positive")
            .reduced()
    }

    /// Creates a fraction as written, without reducing it.
    pub fn try_new(num: i64, den: i64) -> Result<Self, BadDenominator> {
        if den <= 0 {
            return Err(BadDenominator(den));
        }
        Ok(Fraction { num, den })
    }

    /// The numerator as stored.
    pub fn num(self) -> i64 {
        self.num
    }

    /// The denominator as stored (always positive).
    pub fn den(self) -> i64 {
        self.den
    }

    /// The same value in lowest terms.
    pub fn reduced(self) -> Self {
        let g = gcd(self.num.unsigned_abs(), self.den.unsigned_abs()).max(1) as i64;
        Fraction {
            num: self.num / g,
            den: self.den / g,
        }
    }

    /// Approximate value as a float, for drawing and timing only.
    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// True if the value is zero.
    pub fn is_zero(self) -> bool {
        self.num == 0
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl TryFrom<[i64; 2]> for Fraction {
    type Error = BadDenominator;
    fn try_from([num, den]: [i64; 2]) -> Result<Self, Self::Error> {
        Fraction::try_new(num, den)
    }
}

impl From<Fraction> for [i64; 2] {
    fn from(f: Fraction) -> Self {
        [f.num, f.den]
    }
}

impl PartialEq for Fraction {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Fraction {}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Fraction {
    fn cmp(&self, other: &Self) -> Ordering {
        (i128::from(self.num) * i128::from(other.den))
            .cmp(&(i128::from(other.num) * i128::from(self.den)))
    }
}

impl Add for Fraction {
    type Output = Fraction;
    fn add(self, rhs: Self) -> Self {
        Fraction::new(self.num * rhs.den + rhs.num * self.den, self.den * rhs.den)
    }
}

impl Sub for Fraction {
    type Output = Fraction;
    fn sub(self, rhs: Self) -> Self {
        Fraction::new(self.num * rhs.den - rhs.num * self.den, self.den * rhs.den)
    }
}

impl Mul<i64> for Fraction {
    type Output = Fraction;
    fn mul(self, rhs: i64) -> Self {
        Fraction::new(self.num * rhs, self.den)
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_is_exact() {
        let triplet_eighth = Fraction::new(1, 12);
        let sum = triplet_eighth + triplet_eighth + triplet_eighth;
        assert_eq!(sum, Fraction::new(1, 4));
        assert_eq!(sum.num(), 1);
        assert_eq!(sum.den(), 4);
        assert_eq!(
            Fraction::new(3, 4) - Fraction::new(1, 2),
            Fraction::new(1, 4)
        );
    }

    #[test]
    fn keeps_written_form_on_round_trip() {
        let f: Fraction = serde_json::from_str("[2, 8]").unwrap();
        assert_eq!(f, Fraction::new(1, 4));
        assert_eq!(serde_json::to_string(&f).unwrap(), "[2,8]");
    }

    #[test]
    fn rejects_bad_denominator() {
        assert!(serde_json::from_str::<Fraction>("[1, 0]").is_err());
        assert!(serde_json::from_str::<Fraction>("[1, -4]").is_err());
    }
}
