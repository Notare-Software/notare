//! What [`super::validate`] checks inside instruments, sections and events.

use std::collections::{HashMap, HashSet};

use super::Issue;
use crate::{
    ChordSymbol, Event, Fraction, Instrument, Key, Line, Note, Score, Section, Staff,
    TimeSignature, TremoloKind,
};

/// Collects issues below one path.
struct At<'i> {
    path: String,
    issues: &'i mut Vec<Issue>,
}

impl At<'_> {
    /// Records an issue when something is not as it must be.
    fn check(&mut self, right: bool, message: impl Into<String>) {
        if !right {
            self.issues.push(Issue {
                path: self.path.clone(),
                message: message.into(),
            });
        }
    }
}

/// The staves of a score by id, each with its instrument.
type Staves<'a> = HashMap<&'a str, (&'a Instrument, &'a Staff)>;

/// Checks what the fields of instruments, sections and events mean together.
pub(super) fn details(score: &Score, issues: &mut Vec<Issue>) {
    let staves: Staves<'_> = score
        .instruments
        .iter()
        .flat_map(|i| i.staves.iter().map(move |s| (s.id.as_str(), (i, s))))
        .collect();
    for (i, inst) in score.instruments.iter().enumerate() {
        for (s, staff) in inst.staves.iter().enumerate() {
            let mut at = At {
                path: format!("/instruments/{i}/staves/{s}"),
                issues,
            };
            follows(&mut at, inst, staff);
            let strings = staff.tuning.as_ref().map(|t| t.strings.len());
            at.check(strings != Some(0), "a tuning needs strings");
        }
    }
    let mut diagram_ids = HashSet::new();
    for (i, diagram) in score.chord_diagrams.iter().enumerate() {
        let mut at = At {
            path: format!("/chordDiagrams/{i}"),
            issues,
        };
        at.check(
            diagram_ids.insert(diagram.id.as_str()),
            format!("duplicate id {:?}", diagram.id),
        );
        let strings = diagram.frets.len();
        at.check(
            diagram.fingers.len() <= strings,
            "more fingers than strings",
        );
        let inside = |s: u8| (1..=strings).contains(&usize::from(s));
        at.check(
            diagram
                .barres
                .iter()
                .all(|b| inside(b.from) && inside(b.to) && b.from <= b.to),
            "a barre must run from a string to a later one",
        );
    }
    for (id, content) in &score.sections {
        section(
            issues,
            &format!("/sections/{id}"),
            content,
            &staves,
            &diagram_ids,
        );
    }
}

fn follows(at: &mut At<'_>, inst: &Instrument, staff: &Staff) {
    let Some(followed) = &staff.follows else {
        return;
    };
    let target = inst.staves.iter().find(|s| s.id == *followed);
    at.check(
        target.is_some_and(|t| t.id != staff.id && t.follows.is_none()),
        "a staff follows another staff of its instrument, which holds its own music",
    );
}

fn section(
    issues: &mut Vec<Issue>,
    base: &str,
    section: &Section,
    staves: &Staves<'_>,
    diagrams: &HashSet<&str>,
) {
    let mut at = At {
        path: base.to_owned(),
        issues,
    };
    signature(&mut at, &section.key, &section.time);
    for change in &section.key_changes {
        signature(&mut at, &change.key, &section.time);
    }
    for change in &section.time_changes {
        signature(&mut at, &section.key, &change.time);
    }
    let tempos = section.tempo_changes.iter().map(|c| &c.tempo);
    for swing in section
        .tempo
        .iter()
        .chain(tempos)
        .filter_map(|t| t.swing.as_ref())
    {
        at.check(
            swing.unit > Fraction::ZERO && !swing.ratio.contains(&0),
            "swing needs a note value and a ratio",
        );
    }
    let pickup = section.pickup.unwrap_or(Fraction::ZERO);
    for (i, bar) in section.irregular_bars.iter().enumerate() {
        at.path = format!("{base}/irregularBars/{i}");
        at.check(bar.length > Fraction::ZERO, "a bar must have a length");
        at.check(
            bar.at >= pickup,
            "an irregular bar must not start in the pick-up",
        );
    }
    for (i, change) in section.instrument_changes.iter().enumerate() {
        at.path = format!("{base}/instrumentChanges/{i}");
        at.check(
            staves.values().any(|(i, _)| i.id == change.instrument),
            format!("unknown instrument {:?}", change.instrument),
        );
        at.check(change.at >= Fraction::ZERO, "position must not be negative");
    }
    for (i, chord) in section.chord_symbols.iter().enumerate() {
        at.path = format!("{base}/chordSymbols/{i}");
        chord_symbol(&mut at, chord, diagrams);
    }
    let mut events = HashMap::new();
    for (id, content) in &section.staves {
        let staff = staves.get(id.as_str()).copied();
        let path = format!("{base}/staves/{id}");
        at.path.clone_from(&path);
        let follows = staff.is_some_and(|(_, s)| s.follows.is_some());
        at.check(
            !follows || content.voices.iter().all(Vec::is_empty),
            "a staff that follows another holds no music of its own",
        );
        let mut cue_ids = HashSet::new();
        for (c, cue) in content.cues.iter().enumerate() {
            at.path = format!("{path}/cues/{c}");
            at.check(
                cue_ids.insert(&cue.id),
                format!("duplicate id {:?}", cue.id),
            );
            at.check(
                staves.contains_key(cue.from.as_str()) && cue.from != *id,
                "cue notes come from another staff",
            );
            at.check(
                cue.at >= Fraction::ZERO && cue.dur > Fraction::ZERO,
                "cue notes need a position and a length",
            );
        }
        for (v, voice) in content.voices.iter().enumerate() {
            for (e, ev) in voice.iter().enumerate() {
                at.path = format!("{path}/voices/{v}/{e}");
                event(&mut at, voice, e, staff);
                events.insert(ev.id.as_str(), ev);
            }
        }
    }
    for (i, l) in section.lines.iter().enumerate() {
        at.path = format!("{base}/lines/{i}");
        line(&mut at, l, &events);
    }
}

fn signature(at: &mut At<'_>, key: &Key, time: &TimeSignature) {
    at.check(!key.open || key.fifths == 0, "an open key has 0 fifths");
    at.check(
        time.has_whole_groups(),
        "the groups of a time signature must add up to its beats",
    );
}

fn chord_symbol(at: &mut At<'_>, chord: &ChordSymbol, diagrams: &HashSet<&str>) {
    let named = !chord.root.is_empty();
    at.check(
        chord.no_chord != named,
        "a Chord Symbol has either a root or noChord",
    );
    if let Some(id) = &chord.diagram {
        at.check(
            diagrams.contains(id.as_str()),
            format!("unknown Chord Diagram {id:?}"),
        );
    }
}

fn event(at: &mut At<'_>, voice: &[Event], index: usize, staff: Option<(&Instrument, &Staff)>) {
    let event = &voice[index];
    if let Some(tremolo) = &event.tremolo {
        at.check(
            tremolo.strokes.is_none_or(|s| (1..=5).contains(&s)),
            "a tremolo has 1 to 5 strokes",
        );
        let next = voice[index + 1..].iter().find(|n| n.grace.is_none());
        at.check(
            tremolo.kind != TremoloKind::WithNext
                || next.is_some_and(|n| n.at == event.at + event.dur && n.dur == event.dur),
            "a tremolo between two notes needs a next note as long as this one",
        );
    }
    if let Some(to) = event.arpeggio.as_ref().and_then(|a| a.to_staff.as_ref()) {
        at.check(
            staff.is_none_or(|(i, own)| own.id != *to && i.staves.iter().any(|s| s.id == *to)),
            "an arpeggio runs to another staff of its instrument",
        );
    }
    let mut ids = HashSet::new();
    for note in &event.notes {
        self::note(at, note, staff.map(|(_, s)| s));
        if let Some(id) = &note.id {
            at.check(ids.insert(id), format!("duplicate note id {id:?}"));
        }
    }
}

fn note(at: &mut At<'_>, note: &Note, staff: Option<&Staff>) {
    at.check(
        note.pitch.is_some() != note.drum.is_some(),
        "a note has either a pitch or a drum",
    );
    at.check(
        !(note.tie && note.let_ring),
        "a note is either tied or left to ring",
    );
    if let (Some(drum), Some(staff)) = (&note.drum, staff) {
        at.check(
            staff.drums.contains_key(drum),
            format!("unknown drum {drum:?}"),
        );
    }
    let strings = staff
        .and_then(|s| s.tuning.as_ref())
        .map_or(usize::MAX, |t| t.strings.len());
    at.check(
        note.string
            .is_none_or(|s| s > 0 && usize::from(s) <= strings),
        "no such string",
    );
}

fn line(at: &mut At<'_>, line: &Line, events: &HashMap<&str, &Event>) {
    for (id, note, after) in [
        (&line.from, &line.from_note, line.from_after),
        (&line.to, &line.to_note, line.to_after),
    ] {
        let Some(event) = events.get(id.as_str()) else {
            continue;
        };
        if let Some(note) = note {
            at.check(
                event.notes.iter().any(|n| n.id.as_ref() == Some(note)),
                format!("unknown note {note:?}"),
            );
        }
        at.check(
            after.is_none_or(|a| a >= Fraction::ZERO && a <= event.dur),
            "a line must start and end inside its events",
        );
    }
}
