//! The kinds of line this version knows.

use crate::Line;

/// A kind of line. The score stores it as text ([`Line::line_type`]), so a
/// file with a kind that is not here still opens and keeps that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineKind {
    /// A slur.
    Slur,
    /// A hairpin that opens: getting louder.
    Crescendo,
    /// A hairpin that closes: getting softer.
    Diminuendo,
    /// Sounds an octave higher than written.
    Ottava8va,
    /// Sounds an octave lower than written.
    Ottava8vb,
    /// Sounds two octaves higher than written.
    Ottava15ma,
    /// Sounds two octaves lower than written.
    Ottava15mb,
    /// Sustain pedal.
    Pedal,
    /// A trill with its wavy line.
    Trill,
    /// A glissando from note to note.
    Glissando,
    /// Slowing down.
    Rit,
    /// Speeding up.
    Accel,
}

impl LineKind {
    /// Every kind.
    pub const ALL: [LineKind; 12] = [
        LineKind::Slur,
        LineKind::Crescendo,
        LineKind::Diminuendo,
        LineKind::Ottava8va,
        LineKind::Ottava8vb,
        LineKind::Ottava15ma,
        LineKind::Ottava15mb,
        LineKind::Pedal,
        LineKind::Trill,
        LineKind::Glissando,
        LineKind::Rit,
        LineKind::Accel,
    ];

    /// The text a score stores. Files hold these, so they never change.
    pub fn as_str(self) -> &'static str {
        match self {
            LineKind::Slur => "slur",
            LineKind::Crescendo => "hairpin.cresc",
            LineKind::Diminuendo => "hairpin.dim",
            LineKind::Ottava8va => "ottava.8va",
            LineKind::Ottava8vb => "ottava.8vb",
            LineKind::Ottava15ma => "ottava.15ma",
            LineKind::Ottava15mb => "ottava.15mb",
            LineKind::Pedal => "pedal",
            LineKind::Trill => "trill",
            LineKind::Glissando => "glissando",
            LineKind::Rit => "rit",
            LineKind::Accel => "accel",
        }
    }

    /// The kind a score's text names, if this version knows it.
    pub fn parse(text: &str) -> Option<LineKind> {
        LineKind::ALL.into_iter().find(|k| k.as_str() == text)
    }

    /// For an octave line, how many octaves higher the notes sound than they
    /// are written.
    pub fn octaves(self) -> Option<i32> {
        match self {
            LineKind::Ottava8va => Some(1),
            LineKind::Ottava8vb => Some(-1),
            LineKind::Ottava15ma => Some(2),
            LineKind::Ottava15mb => Some(-2),
            _ => None,
        }
    }
}

impl Line {
    /// The kind of line, or `None` for one this version does not know.
    pub fn kind(&self) -> Option<LineKind> {
        LineKind::parse(&self.line_type)
    }

    /// True for every hairpin, also one of a kind this version does not know.
    pub fn is_hairpin(&self) -> bool {
        self.line_type.starts_with("hairpin")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_back() {
        for kind in LineKind::ALL {
            assert_eq!(LineKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(LineKind::parse("hairpin"), None);
        assert_eq!(LineKind::parse("Slur"), None);
    }
}
