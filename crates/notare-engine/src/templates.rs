//! Starting points for new scores, and the instruments the editor can add.

use notare_model::{
    Bracket, BracketType, CURRENT_SCHEMA_VERSION, Clef, Instrument, Playback, Score, ScoreInfo,
    Staff, StaffType, Tempo, TimeSignature, Transposition,
};

use crate::edit::{self, Command};

/// A kind of new score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    /// No instruments.
    Blank,
    /// One voice with Chord Symbols.
    LeadSheet,
    /// Soprano, Alto, Tenor and Bass on four staves, bracketed.
    ChoirSatb,
    /// Voice and piano.
    VoiceAndPiano,
}

impl Template {
    /// Every template, in menu order.
    pub const ALL: [Template; 4] = [
        Template::LeadSheet,
        Template::ChoirSatb,
        Template::VoiceAndPiano,
        Template::Blank,
    ];

    /// The menu name.
    pub fn name(self) -> &'static str {
        match self {
            Template::Blank => "Blank",
            Template::LeadSheet => "Lead sheet",
            Template::ChoirSatb => "Choir (SATB)",
            Template::VoiceAndPiano => "Voice and piano",
        }
    }
}

/// The instrument names [`instrument`] knows, in menu order.
pub const INSTRUMENTS: [&str; 34] = [
    "Voice",
    "Soprano",
    "Alto",
    "Tenor",
    "Bass",
    "Piano",
    "Acoustic Guitar",
    "Electric Guitar",
    "Ukulele",
    "Electric Bass",
    "5-string Bass",
    "Drum Kit",
    "Cajon",
    "Tambourine",
    "Shaker",
    "Claps",
    "Violin",
    "Viola",
    "Cello",
    "Flute",
    "Piccolo",
    "Alto Flute",
    "Oboe",
    "English Horn",
    "Clarinet in Bb",
    "Clarinet in A",
    "Bass Clarinet",
    "Soprano Saxophone",
    "Alto Saxophone",
    "Tenor Saxophone",
    "Baritone Saxophone",
    "Trumpet in Bb",
    "Flugelhorn",
    "Trombone",
];

/// The instruments the player of `player` can change to, by name: their own
/// first, to go back to it, then those of [`INSTRUMENTS`] with as many
/// staves, its own family before the others. None for an instrument with a
/// tab or drum staff.
pub fn changes_for(player: &Instrument) -> Vec<String> {
    if !edit::can_change(player, player) {
        return Vec::new();
    }
    let family = |i: &Instrument| {
        let kind = i.instrument_type.as_deref().unwrap_or_default();
        kind.split('.').next().unwrap_or_default().to_owned()
    };
    let own = family(player);
    let mut others: Vec<(bool, &str)> = INSTRUMENTS
        .iter()
        .filter_map(|name| Some((*name, instrument(name)?)))
        .filter(|(_, i)| edit::can_change(player, i) && i.instrument_type != player.instrument_type)
        .map(|(name, i)| (family(&i) != own, name))
        .collect();
    others.sort_by_key(|(other_family, _)| *other_family);
    let others = others.into_iter().map(|(_, name)| name.to_owned());
    std::iter::once(player.name.clone()).chain(others).collect()
}

/// An instrument's type, short name, clefs, transposition (diatonic,
/// chromatic), GM program, and whether it shows Chord Symbols.
type Spec = (
    &'static str,
    &'static str,
    &'static [Clef],
    Option<(i32, i32)>,
    u8,
    bool,
);

/// The woodwind and brass instruments.
fn wind(name: &str) -> Option<Spec> {
    use Clef::*;
    Some(match name {
        "Flute" => ("wind.flute", "Fl.", &[Treble], None, 73, false),
        "Piccolo" => ("wind.piccolo", "Picc.", &[Treble], Some((7, 12)), 72, false),
        "Alto Flute" => (
            "wind.flute.alto",
            "A. Fl.",
            &[Treble],
            Some((-3, -5)),
            73,
            false,
        ),
        "Oboe" => ("wind.oboe", "Ob.", &[Treble], None, 68, false),
        "English Horn" => (
            "wind.englishhorn",
            "E. Hn.",
            &[Treble],
            Some((-4, -7)),
            69,
            false,
        ),
        "Clarinet in A" => (
            "wind.clarinet.a",
            "Cl.",
            &[Treble],
            Some((-2, -3)),
            71,
            false,
        ),
        "Bass Clarinet" => (
            "wind.clarinet.bass",
            "B. Cl.",
            &[Treble],
            Some((-8, -14)),
            71,
            false,
        ),
        "Soprano Saxophone" => (
            "wind.sax.soprano",
            "S. Sax.",
            &[Treble],
            Some((-1, -2)),
            64,
            false,
        ),
        "Tenor Saxophone" => (
            "wind.sax.tenor",
            "T. Sax.",
            &[Treble],
            Some((-8, -14)),
            66,
            false,
        ),
        "Baritone Saxophone" => (
            "wind.sax.baritone",
            "B. Sax.",
            &[Treble],
            Some((-12, -21)),
            67,
            false,
        ),
        "Flugelhorn" => (
            "brass.flugelhorn",
            "Flug.",
            &[Treble],
            Some((-1, -2)),
            56,
            false,
        ),
        "Clarinet in Bb" => (
            "wind.clarinet.bflat",
            "Cl.",
            &[Treble],
            Some((-1, -2)),
            71,
            false,
        ),
        "Alto Saxophone" => (
            "wind.sax.alto",
            "A. Sax.",
            &[Treble],
            Some((-5, -9)),
            65,
            false,
        ),
        "Trumpet in Bb" => (
            "brass.trumpet.bflat",
            "Tpt.",
            &[Treble],
            Some((-1, -2)),
            56,
            false,
        ),
        "Trombone" => ("brass.trombone", "Tbn.", &[Bass], None, 57, false),
        _ => return None,
    })
}

/// An instrument by name, with its staves, clefs and transposition. Ids are
/// left empty; [`Command::AddInstrument`] fills them in.
pub fn instrument(name: &str) -> Option<Instrument> {
    if let Some(instrument) = crate::percussion::instrument(name) {
        return Some(instrument);
    }
    use Clef::*;
    let (kind, short, clefs, transposition, program, chords): Spec = match name {
        "Voice" => ("voice", "V.", &[Treble], None, 52, true),
        "Soprano" => ("voice.soprano", "S.", &[Treble], None, 52, false),
        "Alto" => ("voice.alto", "A.", &[Treble], None, 52, false),
        "Tenor" => ("voice.tenor", "T.", &[Treble8vb], None, 52, false),
        "Bass" => ("voice.bass", "B.", &[Bass], None, 52, false),
        "Piano" => ("keyboard.piano", "Pno.", &[Treble, Bass], None, 0, false),
        "Acoustic Guitar" => ("guitar.acoustic", "Gtr.", &[Treble8vb], None, 24, true),
        "Electric Guitar" => ("guitar.electric", "E. Gtr.", &[Treble8vb], None, 27, true),
        "Ukulele" => ("guitar.ukulele", "Uke.", &[Treble], None, 24, true),
        "5-string Bass" => (
            "bass.electric.fivestring",
            "B. Gtr.",
            &[Bass],
            Some((-7, -12)),
            33,
            false,
        ),
        "Electric Bass" => (
            "bass.electric",
            "B. Gtr.",
            &[Bass],
            Some((-7, -12)),
            33,
            false,
        ),
        "Violin" => ("strings.violin", "Vln.", &[Treble], None, 40, false),
        "Viola" => ("strings.viola", "Vla.", &[Alto], None, 41, false),
        "Cello" => ("strings.cello", "Vc.", &[Bass], None, 42, false),
        _ => wind(name)?,
    };
    Some(Instrument {
        id: String::new(),
        instrument_type: Some(kind.to_owned()),
        name: name.to_owned(),
        short_name: Some(short.to_owned()),
        transposition: transposition
            .map(|(diatonic, chromatic)| Transposition {
                diatonic,
                chromatic,
            })
            .map(Into::into),
        staves: clefs
            .iter()
            .map(|&clef| Staff {
                id: String::new(),
                staff_type: StaffType::Standard,
                clef,
                lines: None,
                tuning: crate::tunings::usual(kind),
                drums: Default::default(),
                follows: None,
                extra: Default::default(),
            })
            .collect(),
        show_chord_symbols: chords,
        playback: Some(Playback {
            program: Some(program),
            ..Default::default()
        }),
        show_chord_diagrams: false,
        extra: Default::default(),
    })
}

/// A new score from a template: its instruments and one empty section,
/// "Verse", in C major, 4/4, at 100 beats per minute.
pub fn new_score(template: Template, title: &str) -> Score {
    let mut score = Score {
        format: "notare".into(),
        schema_version: CURRENT_SCHEMA_VERSION,
        min_reader_version: None,
        generator: None,
        info: ScoreInfo {
            title: Some(title.to_owned()).filter(|t| !t.is_empty()),
            ..Default::default()
        },
        instruments: Vec::new(),
        sections: Default::default(),
        arrangement: Vec::new(),
        views: Vec::new(),
        chord_diagrams: Vec::new(),
        brackets: Vec::new(),
        extensions: Default::default(),
        extra: Default::default(),
    };
    let names: &[&str] = match template {
        Template::Blank => &[],
        Template::LeadSheet => &["Voice"],
        Template::ChoirSatb => &["Soprano", "Alto", "Tenor", "Bass"],
        Template::VoiceAndPiano => &["Voice", "Piano"],
    };
    for name in names {
        let instrument = instrument(name).expect("known instrument");
        edit::apply(&mut score, Command::AddInstrument { instrument }).expect("adds");
    }
    if template == Template::ChoirSatb {
        score.brackets.push(Bracket {
            bracket_type: BracketType::Bracket,
            instruments: score.instruments.iter().map(|i| i.id.clone()).collect(),
            extra: Default::default(),
        });
    }
    let out = edit::apply(
        &mut score,
        Command::AddSection {
            name: "Verse".into(),
            after: None,
        },
    )
    .expect("adds");
    let section = out.section.expect("new section");
    let s = score.sections.get_mut(&section).expect("exists");
    s.time = TimeSignature::new(4, 4).into();
    s.tempo = Some(Tempo {
        text: None,
        beat_unit: notare_model::Fraction::new(1, 4),
        bpm: 100.0,
        metronome: Some(true),
        feel: None,
        swing: None,
        offset: None,
        extra: Default::default(),
    });
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_valid() {
        for template in Template::ALL {
            let score = new_score(template, "Untitled");
            let issues = notare_model::validate(&score);
            assert!(issues.is_empty(), "{template:?}: {issues:?}");
            // And they survive a save and load.
            let text = notare_model::save_string(&score);
            assert_eq!(notare_model::load_str(&text).unwrap().score, score);
        }
        let choir = new_score(Template::ChoirSatb, "Anthem");
        let ids: Vec<_> = choir.instruments.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["i-soprano", "i-alto", "i-tenor", "i-bass"]);
        assert_eq!(choir.instruments[2].staves[0].id, "s-tenor");
        let piano = new_score(Template::VoiceAndPiano, "");
        let staves: Vec<_> = piano.instruments[1]
            .staves
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(staves, ["s-piano", "s-piano-2"]);
    }

    #[test]
    fn every_listed_instrument_exists() {
        for name in INSTRUMENTS {
            let instrument = instrument(name).unwrap_or_else(|| panic!("{name}"));
            // And makes a valid score that survives a save and load.
            let mut score = new_score(Template::Blank, "Untitled");
            edit::apply(&mut score, Command::AddInstrument { instrument }).unwrap();
            let issues = notare_model::validate(&score);
            assert!(issues.is_empty(), "{name}: {issues:?}");
            let text = notare_model::save_string(&score);
            assert_eq!(notare_model::load_str(&text).unwrap().score, score);
        }
    }
}
