//! Chord Symbols as text: reading what is typed and writing it back.

use notare_model::{ChordSymbol, Fraction};

/// What can be typed for "no chord". It is shown as the first.
const NO_CHORD: [&str; 4] = ["N.C.", "N.C", "NC", "NO CHORD"];

/// Reads a Chord Symbol as typed: `C`, `Am7`, `F/A`, `Bbmaj7`, `G7(b9)`,
/// `Dsus4`, `E°7`, `Cm7b5`. The root and the bass can be typed in lower case
/// (`gm`, `bb`, `c#m7/g#`). `N.C.` stands for no chord. Returns `None` if the root is not a note name.
pub fn parse_chord(text: &str) -> Option<ChordSymbol> {
    let text = text.trim();
    if NO_CHORD.contains(&text.to_uppercase().as_str()) {
        return Some(ChordSymbol {
            at: Fraction::ZERO,
            no_chord: true,
            root: String::new(),
            quality: String::new(),
            extensions: Vec::new(),
            bass: None,
            diagram: None,
            offset: None,
            extra: Default::default(),
        });
    }
    let (main, bass) = match text.split_once('/') {
        Some((m, b)) => (m, Some(b.trim())),
        None => (text, None),
    };
    let (root, rest) = note_name(main)?;
    let bass = match bass {
        Some(b) => Some(note_name(b).filter(|(_, after)| after.is_empty())?.0),
        None => None,
    };
    // Qualities stored as the layout spells them (see notare-layout's smufl).
    const QUALITIES: [(&str, &str); 14] = [
        ("m7b5", "halfDim7"),
        ("ø7", "halfDim7"),
        ("ø", "halfDim7"),
        ("°7", "dim7"),
        ("dim7", "dim7"),
        ("dim", "dim"),
        ("°", "dim"),
        ("maj7", "maj7"),
        ("maj9", "maj9"),
        ("m7", "min7"),
        ("min7", "min7"),
        ("aug", "aug"),
        ("+", "aug"),
        ("7", "7"),
    ];
    let (quality, ext) = if let Some((q, stored)) = QUALITIES
        .iter()
        .find(|(q, _)| rest.starts_with(q))
        .filter(|(q, _)| !(*q == "m7" && rest.starts_with("maj")))
    {
        (stored.to_string(), &rest[q.len()..])
    } else if let Some(r) = rest.strip_prefix("min") {
        ("min".into(), r)
    } else if rest.starts_with('m') && !rest.starts_with("maj") {
        ("min".into(), &rest[1..])
    } else if let Some(r) = rest.strip_prefix("maj") {
        ("maj".into(), r)
    } else if rest.is_empty() {
        ("maj".into(), rest)
    } else {
        // `6`, `9`, `sus4`, `13`, `add9`: the number or word is the quality.
        let end = rest.find('(').unwrap_or(rest.len());
        (rest[..end].to_owned(), &rest[end..])
    };
    let extensions: Vec<String> = ext
        .trim_matches(|c| c == '(' || c == ')')
        .split([',', ' ', '(', ')'])
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some(ChordSymbol {
        at: Fraction::ZERO,
        no_chord: false,
        root,
        quality,
        extensions,
        bass,
        diagram: None,
        offset: None,
        extra: Default::default(),
    })
}

/// Takes a note name off the start of a text: its letter, in either case, and
/// any flats and sharps. So `bb` is B flat, and `b` alone is B.
fn note_name(text: &str) -> Option<(String, &str)> {
    let letter = text.chars().next()?.to_ascii_uppercase();
    if !('A'..='G').contains(&letter) {
        return None;
    }
    let after = text[1..].trim_start_matches(['b', '#']);
    let accidentals = &text[1..text.len() - after.len()];
    Some((format!("{letter}{accidentals}"), after))
}

/// Writes a Chord Symbol back as text for editing (`Am7/G`).
pub fn chord_text(chord: &ChordSymbol) -> String {
    if chord.no_chord {
        return NO_CHORD[0].to_owned();
    }
    let quality = match chord.quality.as_str() {
        "maj" => "",
        "min" => "m",
        "min7" => "m7",
        "halfDim7" => "m7b5",
        "dim" => "dim",
        "dim7" => "dim7",
        other => other,
    };
    let mut out = format!("{}{}", chord.root, quality);
    if !chord.extensions.is_empty() {
        out.push('(');
        out.push_str(&chord.extensions.join(","));
        out.push(')');
    }
    if let Some(bass) = &chord.bass {
        out.push('/');
        out.push_str(bass);
    }
    out
}
