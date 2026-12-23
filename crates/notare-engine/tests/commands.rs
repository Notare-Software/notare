//! What every editing command does to a score, saved in `tests/commands.txt`:
//! each value it adds (`+`), removes (`-`) or changes (`~`), and what it
//! reports back. Each one is also undone and done again, and must leave a
//! score with nothing broken in it.
//!
//! When a command changes on purpose, write the file again with
//! `UPDATE_SNAPSHOTS=1 cargo test -p notare-engine --test commands` and
//! commit the result.

use std::collections::BTreeMap;
use std::fmt::Write;

use notare_engine::diagrams::Shape;
use notare_engine::edit::{
    Command, Document, EntryMode, InfoField, InsertScope, Loc, LyricTarget, NoteChange, Passage,
    TabView, parse_chord,
};
use notare_engine::templates;
use notare_model::{
    AccidentalDisplay, ArpeggioKind, Articulation, BarlineType, BeamMode, Clef, Fraction, Grace,
    Key, KeyMode, Note, Notehead, Pitch, Placement, Score, StemDirection, Step, Syllabic, Tempo,
    TextType, TimeSignature, TremoloKind, validate,
};
use serde_json::Value;

/// Names every command. The `match` has no catch-all, so a new command does
/// not compile until it is listed here, and the test then asks for an example.
macro_rules! commands {
    ($($name:ident),* $(,)?) => {
        const ALL: &[&str] = &[$(stringify!($name)),*];

        fn name(command: &Command) -> &'static str {
            match command {
                $(Command::$name { .. } => stringify!($name),)*
            }
        }
    };
}

commands!(
    SetInfo,
    AddInstrument,
    ChangeInstrument,
    RemoveInstrument,
    MoveInstrument,
    RenameInstrument,
    AddSection,
    RenameSection,
    SetPickup,
    SetKey,
    SetTime,
    SetTempo,
    SetKeyChange,
    SetTimeChange,
    TransposeSection,
    SetHiddenInstruments,
    MoveEntry,
    RemoveEntry,
    LinkedRepeat,
    Duplicate,
    MakeIndependent,
    AddAlternateEnding,
    DeleteEnding,
    EndingsFromBars,
    AddView,
    RenameView,
    SetViewInstruments,
    RemoveView,
    PlaceEvent,
    InsertEvent,
    PlaceTuplet,
    AddPitch,
    SetPitch,
    SetPitches,
    SetAccidental,
    RemovePitch,
    DeleteEvent,
    SetDuration,
    ToggleTie,
    ToggleArticulation,
    SetNote,
    PlaceDrums,
    AddDrum,
    SetDrum,
    SetDrumMap,
    SetFret,
    SetTabView,
    SetTuning,
    SetChordDiagrams,
    SetChordDiagram,
    SetTremolo,
    SetArpeggio,
    AddGrace,
    SetChordSymbol,
    SetLyric,
    SetRehearsalMark,
    AddText,
    RemoveText,
    AddLine,
    RemoveLine,
    SetLineEnd,
    SetClefChange,
    AddBar,
    InsertBar,
    InsertIrregularBar,
    DeleteBars,
    Flip,
    SetStem,
    SetBeam,
    SwapVoices,
    MoveToStaff,
    CopyPassage,
    PastePassage,
    ClearPassage,
    AddPitches,
    MoveInTime,
    Lengthen,
    Split,
    SetSlash,
    SetTempoChange,
    SetBarline,
    AddTextAt,
    SetText,
    AddCue,
    SetCueRange,
    RemoveCue,
);

fn f(n: i64, d: i64) -> Fraction {
    Fraction::new(n, d)
}

fn p(step: Step, octave: i8) -> Pitch {
    Pitch {
        step,
        alter: 0,
        octave,
    }
}

fn load(text: &str) -> Score {
    notare_model::load_str(text).unwrap().score
}

fn morning_song() -> Score {
    load(include_str!("../../../fixtures/morning-song.notare.json"))
}

fn two_endings() -> Score {
    load(include_str!("../../../fixtures/two-endings.notare.json"))
}

fn harbor_lights() -> Score {
    load(include_str!("../../../fixtures/harbor-lights.notare.json"))
}

fn porch_jam() -> Score {
    load(include_str!("../../../fixtures/porch-jam.notare.json"))
}

fn winter_roads() -> Score {
    load(include_str!("../../../fixtures/winter-roads.notare.json"))
}

/// Cue notes in the flute's part.
fn cue_examples() -> Vec<Command> {
    use Command::*;
    let (verse, flute) = (|| "sec-verse".to_owned(), || "s-fl".to_owned());
    vec![
        AddCue {
            section: verse(),
            staff: flute(),
            from: "s-cl".into(),
            at: f(1, 1),
            dur: f(1, 1),
        },
        SetCueRange {
            section: verse(),
            staff: flute(),
            id: "cue1".into(),
            at: f(4, 1),
            dur: f(1, 1),
        },
        RemoveCue {
            section: verse(),
            staff: flute(),
            id: "cue1".into(),
        },
    ]
}

/// Strings, frets and tab staves.
fn tab_examples() -> Vec<Command> {
    use Command::*;
    let riff = || "sec-riff".to_owned();
    let mut capo = porch_jam().instruments[1].staves[0].tuning.clone().unwrap();
    capo.capo = 2;
    let view = |instrument: &str, view| SetTabView {
        instrument: instrument.into(),
        view,
    };
    vec![
        SetFret {
            section: riff(),
            events: vec!["g4".into()],
            string: 1,
            fret: 12,
        },
        SetNote {
            section: riff(),
            event: "g2".into(),
            note: None,
            change: NoteChange::String(Some(5)),
        },
        view("i-gtr", TabView::Both),
        view("i-uke", TabView::Notation),
        view("i-uke", TabView::Tab),
        SetTuning {
            instrument: "i-uke".into(),
            tuning: capo,
        },
    ]
}

/// Drums and the drum map.
fn diagram_examples() -> Vec<Command> {
    use Command::*;
    let uke = || "i-uke".to_owned();
    let shape = |frets: [u8; 4]| Shape {
        frets: frets.into_iter().map(Some).collect(),
        ..Default::default()
    };
    let choose = |frets, everywhere| SetChordDiagram {
        section: "sec-riff".into(),
        at: f(0, 1),
        instrument: uke(),
        shape: Some(shape(frets)),
        everywhere,
    };
    vec![
        SetChordDiagrams {
            instrument: uke(),
            on: false,
        },
        choose([3, 3, 4, 5], false),
        choose([3, 3, 4, 5], true),
    ]
}

fn drum_examples() -> Vec<Command> {
    use Command::*;
    let riff = || "sec-riff".to_owned();
    let place = |drums: &[&str], mode| PlaceDrums {
        loc: Loc {
            section: riff(),
            staff: "s-drums".into(),
            voice: 0,
        },
        at: f(1, 4),
        dur: f(1, 4),
        drums: drums.iter().map(|d| (*d).to_owned()).collect(),
        mode,
    };
    let mut map = porch_jam().instruments[2].staves[0].drums.clone();
    let mut cowbell = map["ride"].clone();
    cowbell.name = "Cowbell".into();
    cowbell.midi = Some(56);
    map.insert("cowbell".into(), cowbell);
    map["snare"].position = 4;
    vec![
        place(&["snare", "hihat"], EntryMode::Overwrite),
        place(&["snare"], EntryMode::Insert),
        AddDrum {
            section: riff(),
            events: vec!["d1".into()],
            drum: "snare".into(),
        },
        SetDrum {
            section: riff(),
            event: "d1".into(),
            note: 0,
            drum: "crash".into(),
        },
        SetDrumMap {
            staff: "s-drums".into(),
            drums: map,
        },
    ]
}

/// One or more examples of every command, on a fixture that shows what it does.
#[expect(clippy::too_many_lines, reason = "one example of each command")]
fn examples() -> Vec<(Score, Command)> {
    use Command::*;
    let verse = || "sec-verse".to_owned();
    let chorus = || "sec-chorus".to_owned();
    let ids = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let loc = |section: &str, staff: &str, voice| Loc {
        section: section.into(),
        staff: staff.into(),
        voice,
    };
    let passage = |section: &str, staves: &[&str], from, to| Passage {
        section: section.into(),
        staves: ids(staves),
        voice: None,
        from,
        to,
    };
    let tempo = |text: &str, bpm| Tempo {
        text: Some(text.into()),
        beat_unit: f(1, 4),
        bpm,
        metronome: Some(true),
        feel: None,
        swing: None,
        offset: None,
        extra: Default::default(),
    };
    let key = |fifths| Key {
        fifths,
        ..Default::default()
    };
    let note = |change| SetNote {
        section: chorus(),
        event: "e1".into(),
        note: Some(0),
        change,
    };
    let three_four = TimeSignature::new(3, 4);

    let morning = [
        SetInfo {
            field: InfoField::Composer,
            value: Some("Someone Else".into()),
        },
        AddInstrument {
            instrument: templates::instrument("Piano").unwrap(),
        },
        ChangeInstrument {
            section: chorus(),
            player: "i-tpt".into(),
            at: f(0, 1),
            until: Some(f(1, 1)),
            to: templates::instrument("Flugelhorn"),
        },
        RemoveInstrument { id: "i-tpt".into() },
        MoveInstrument { from: 0, to: 1 },
        RenameInstrument {
            id: "i-tpt".into(),
            name: "Cornet".into(),
            short_name: Some("Cor.".into()),
        },
        AddSection {
            name: "Bridge".into(),
            after: Some(1),
        },
        RenameSection {
            section: verse(),
            name: "Opening".into(),
        },
        SetPickup {
            section: chorus(),
            pickup: Some(f(1, 4)),
        },
        SetKey {
            section: chorus(),
            key: key(2),
        },
        SetTime {
            section: chorus(),
            time: three_four,
        },
        SetTempo {
            section: chorus(),
            tempo: Some(tempo("Broadly", 72.0)),
        },
        SetKeyChange {
            section: chorus(),
            at: f(1, 1),
            key: Some(Key {
                mode: Some(KeyMode::Major),
                ..key(3)
            }),
        },
        SetTimeChange {
            section: chorus(),
            at: f(1, 1),
            time: Some(three_four),
        },
        TransposeSection {
            section: chorus(),
            semitones: 2,
            flip: false,
        },
        SetHiddenInstruments {
            section: chorus(),
            instruments: ids(&["i-tpt"]),
        },
        MoveEntry { from: 0, to: 1 },
        RemoveEntry { index: 1 },
        LinkedRepeat { index: 1 },
        Duplicate { index: 0 },
        MakeIndependent { index: 2 },
        AddAlternateEnding { section: chorus() },
        EndingsFromBars {
            section: chorus(),
            from: f(1, 1),
            count: 2,
        },
        AddView {
            name: "All".into(),
            instruments: ids(&["i-voice", "i-tpt"]),
        },
        RenameView {
            id: "v-brass".into(),
            name: "Horns".into(),
        },
        SetViewInstruments {
            id: "v-brass".into(),
            instruments: ids(&["i-voice", "i-tpt"]),
        },
        RemoveView {
            id: "v-brass".into(),
        },
        PlaceEvent {
            loc: loc("sec-chorus", "s-voice", 0),
            at: f(3, 4),
            dur: f(1, 2),
            pitches: vec![p(Step::A, 4)],
            mode: EntryMode::Overwrite,
        },
        PlaceEvent {
            loc: loc("sec-chorus", "s-voice", 0),
            at: f(1, 4),
            dur: f(1, 4),
            pitches: vec![p(Step::A, 4)],
            mode: EntryMode::Insert,
        },
        InsertEvent {
            loc: loc("sec-chorus", "s-voice", 0),
            at: f(1, 2),
            dur: f(1, 4),
            pitches: vec![p(Step::G, 4)],
            scope: InsertScope::Voice,
            until: Some(f(1, 1)),
        },
        PlaceTuplet {
            loc: loc("sec-chorus", "s-voice", 0),
            at: f(1, 1),
            unit: f(1, 8),
            ratio: [3, 2],
        },
        AddPitch {
            section: chorus(),
            event: "e1".into(),
            pitch: p(Step::E, 5),
        },
        SetPitch {
            section: chorus(),
            event: "e1".into(),
            note: 0,
            pitch: p(Step::D, 4),
        },
        SetPitches {
            section: chorus(),
            event: "e1".into(),
            pitches: vec![p(Step::F, 4)],
        },
        SetAccidental {
            section: chorus(),
            event: "e1".into(),
            note: 0,
            display: Some(AccidentalDisplay::Courtesy),
        },
        RemovePitch {
            section: chorus(),
            event: "e1".into(),
            note: 0,
        },
        DeleteEvent {
            section: verse(),
            event: "e2".into(),
        },
        SetDuration {
            section: chorus(),
            event: "e1".into(),
            dur: f(1, 4),
        },
        ToggleTie {
            section: chorus(),
            event: "e1".into(),
        },
        ToggleArticulation {
            section: chorus(),
            event: "e1".into(),
            articulation: Articulation::Accent,
        },
        note(NoteChange::Head(Some(Notehead::Cross))),
        note(NoteChange::Ghost(true)),
        note(NoteChange::Fingering(Some("1-3".into()))),
        note(NoteChange::Tie(true)),
        note(NoteChange::LetRing(true)),
        note(NoteChange::TieSide(Some(Placement::Below))),
        SetTremolo {
            section: chorus(),
            events: ids(&["e1"]),
            tremolo: Some((TremoloKind::Single, Some(2))),
        },
        SetArpeggio {
            section: chorus(),
            events: ids(&["e1"]),
            kind: Some(ArpeggioKind::Up),
            to_staff: None,
        },
        InsertIrregularBar {
            section: chorus(),
            staff: "s-voice".into(),
            at: f(1, 1),
            length: f(1, 2),
        },
        InsertIrregularBar {
            section: chorus(),
            staff: "s-voice".into(),
            at: f(100, 1),
            length: f(3, 8),
        },
        AddGrace {
            section: chorus(),
            event: "e2".into(),
            note: Note::new(p(Step::B, 4)),
            dur: f(1, 8),
            kind: Grace::Acciaccatura,
        },
        SetChordSymbol {
            section: chorus(),
            at: f(1, 2),
            chord: parse_chord("Gm7/D"),
        },
        SetLyric {
            target: LyricTarget::Section(chorus()),
            event: "e1".into(),
            text: Some("Shine".into()),
            syllabic: Some(Syllabic::Single),
            extend: true,
        },
        SetLyric {
            target: LyricTarget::Entry("a3".into()),
            event: "e2".into(),
            text: Some("Eve".into()),
            syllabic: Some(Syllabic::Begin),
            extend: false,
        },
        SetRehearsalMark {
            section: chorus(),
            at: f(1, 1),
            text: Some("B".into()),
        },
        AddText {
            section: chorus(),
            event: "e1".into(),
            kind: TextType::Expression,
            text: "mf".into(),
        },
        AddLine {
            section: chorus(),
            kind: "slur".into(),
            from: "e3".into(),
            to: "e5".into(),
        },
        RemoveLine {
            section: chorus(),
            id: "l1".into(),
        },
        SetLineEnd {
            section: chorus(),
            id: "l1".into(),
            to: "e4".into(),
        },
        SetClefChange {
            section: chorus(),
            staff: "s-voice".into(),
            at: f(1, 1),
            clef: Some(Clef::Bass),
        },
        AddBar {
            section: chorus(),
            staff: "s-voice".into(),
        },
        InsertBar {
            section: chorus(),
            at: f(1, 1),
        },
        DeleteBars {
            section: chorus(),
            from: f(0, 1),
            to: f(1, 1),
        },
        Flip {
            section: chorus(),
            events: ids(&["e1", "e2"]),
            lines: ids(&["l1"]),
        },
        SetStem {
            section: chorus(),
            events: ids(&["e1"]),
            stem: Some(StemDirection::Down),
        },
        SetBeam {
            section: verse(),
            events: ids(&["e6"]),
            beam: Some(BeamMode::Start),
        },
        SwapVoices {
            section: chorus(),
            staff: "s-voice".into(),
            from: f(0, 1),
            to: f(1, 1),
        },
        MoveToStaff {
            section: chorus(),
            events: ids(&["e3", "e4"]),
            staff: "s-tpt".into(),
        },
        CopyPassage {
            passage: passage("sec-verse", &["s-voice"], f(5, 4), f(9, 4)),
            to_section: chorus(),
            to_staves: ids(&["s-tpt"]),
            at: f(1, 1),
        },
        PastePassage {
            source: Box::new(morning_song().sections["sec-verse"].clone()),
            passage: passage("sec-verse", &["s-voice"], f(5, 4), f(9, 4)),
            to_section: chorus(),
            to_staves: ids(&["s-voice"]),
            at: f(0, 1),
        },
        ClearPassage {
            passage: passage("sec-verse", &["s-voice", "s-tpt"], f(5, 4), f(9, 4)),
        },
        AddPitches {
            section: chorus(),
            events: ids(&["e1", "e2"]),
            pitches: vec![p(Step::C, 5), p(Step::E, 5)],
        },
        MoveInTime {
            section: chorus(),
            events: ids(&["e3"]),
            by: f(1, 8),
        },
        Lengthen {
            section: chorus(),
            events: ids(&["e3"]),
            times: f(1, 1),
            plus: f(1, 8),
        },
        Split {
            section: chorus(),
            events: ids(&["e1"]),
            at: None,
            grid: f(1, 4),
        },
        SetSlash {
            section: chorus(),
            events: ids(&["e1"]),
            slash: true,
        },
        SetTempoChange {
            section: chorus(),
            at: f(1, 1),
            tempo: Some(tempo("Slower", 60.0)),
        },
        SetBarline {
            section: chorus(),
            at: f(1, 1),
            style: Some(BarlineType::Double),
        },
        AddTextAt {
            section: chorus(),
            staff: Some("s-voice".into()),
            at: f(1, 1),
            kind: TextType::Technique,
            text: "div.".into(),
        },
    ];
    let endings = [
        DeleteEnding {
            section: "sec-a-end2".into(),
            merge_last: true,
        },
        Duplicate { index: 0 },
        Duplicate { index: 1 },
    ];
    let harbor = [
        RemoveInstrument { id: "i-sax".into() },
        RemoveText {
            section: verse(),
            id: "t1".into(),
        },
        SetText {
            section: verse(),
            id: "t1".into(),
            text: "warmly".into(),
        },
        DeleteBars {
            section: "sec-bridge".into(),
            from: f(1, 1),
            to: f(2, 1),
        },
        InsertBar {
            section: "sec-bridge".into(),
            at: f(1, 1),
        },
        TransposeSection {
            section: "sec-bridge".into(),
            semitones: 3,
            flip: true,
        },
    ];
    morning
        .into_iter()
        .map(|c| (morning_song(), c))
        .chain(endings.into_iter().map(|c| (two_endings(), c)))
        .chain(tab_examples().into_iter().map(|c| (porch_jam(), c)))
        .chain(diagram_examples().into_iter().map(|c| (porch_jam(), c)))
        .chain(drum_examples().into_iter().map(|c| (porch_jam(), c)))
        .chain(cue_examples().into_iter().map(|c| (winter_roads(), c)))
        .chain(harbor.into_iter().map(|c| (harbor_lights(), c)))
        .collect()
}

/// Every value of a score by its path. Things with an id are listed by it, so
/// adding one does not renumber the rest.
fn flatten(value: &Value, path: String, out: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                flatten(v, format!("{path}/{key}"), out);
            }
        }
        Value::Array(list) if list.iter().any(Value::is_object) => {
            for (i, v) in list.iter().enumerate() {
                let key = match v.get("id").and_then(Value::as_str) {
                    Some(id) => {
                        out.insert(format!("{path}[{id}]/index"), i.to_string());
                        id.to_owned()
                    }
                    None => i.to_string(),
                };
                flatten(v, format!("{path}[{key}]"), out);
            }
        }
        Value::Array(list) if list.iter().any(Value::is_array) => {
            for (i, v) in list.iter().enumerate() {
                flatten(v, format!("{path}[{i}]"), out);
            }
        }
        _ => {
            out.insert(path, value.to_string());
        }
    }
}

fn values(score: &Score) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let json = serde_json::from_str(&notare_model::save_string(score)).unwrap();
    flatten(&json, String::new(), &mut out);
    out
}

fn changes(before: &Score, after: &Score) -> String {
    let (before, after) = (values(before), values(after));
    let mut out = String::new();
    for (path, old) in &before {
        match after.get(path) {
            None => writeln!(out, "  - {path} {old}").unwrap(),
            Some(new) if new != old => writeln!(out, "  ~ {path} {old} => {new}").unwrap(),
            Some(_) => {}
        }
    }
    for (path, new) in &after {
        if !before.contains_key(path) {
            writeln!(out, "  + {path} {new}").unwrap();
        }
    }
    out
}

#[test]
fn every_command() {
    let mut text = String::new();
    let mut seen = Vec::new();
    for (score, command) in examples() {
        let name = name(&command);
        seen.push(name);
        let label = command.label();
        let mut doc = Document::new(score.clone());
        let out = doc.apply(command).unwrap_or_else(|e| panic!("{name}: {e}"));
        let after = doc.score().clone();
        assert_ne!(after, score, "{name} changed nothing");
        let issues = validate(&after);
        assert!(issues.is_empty(), "{name}: {issues:#?}");
        assert_eq!(doc.undo(), Some(label), "{name}");
        assert_eq!(doc.score(), &score, "{name} is not undone cleanly");
        assert_eq!(doc.redo(), Some(label), "{name}");
        assert_eq!(doc.score(), &after, "{name} is not redone cleanly");

        writeln!(text, "{name} ({label})").unwrap();
        for (what, value) in [
            ("event", out.event.map(|e| format!("{} {}", e.0, e.1))),
            ("section", out.section),
            ("entry", out.entry.map(|e| e.to_string())),
            ("id", out.id),
            ("next", out.next_at.map(|at| at.to_string())),
        ] {
            if let Some(value) = value {
                writeln!(text, "  {what}: {value}").unwrap();
            }
        }
        writeln!(text, "{}", changes(&score, &after)).unwrap();
    }
    for name in ALL {
        assert!(seen.contains(name), "{name} needs an example");
    }

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/commands.txt");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    for (i, (old, new)) in saved.lines().zip(text.lines()).enumerate() {
        assert_eq!(
            old,
            new,
            "commands.txt:{}: a command changed; see the top of this test",
            i + 1
        );
    }
    assert_eq!(saved.lines().count(), text.lines().count());
}
