//! What every command ends with: taking out what points at something the
//! command removed, so that no part of a score is left broken.

use std::collections::{HashMap, HashSet};

use notare_model::{Event, Fraction, Score, Section, TremoloKind};

/// Puts a score in order after a command.
pub(super) fn tidy(score: &mut Score) {
    // The staves of each instrument, by staff id.
    let instrument_of: HashMap<String, usize> = score
        .instruments
        .iter()
        .enumerate()
        .flat_map(|(i, inst)| inst.staves.iter().map(move |s| (s.id.clone(), i)))
        .collect();
    let instruments: HashSet<&str> = score.instruments.iter().map(|i| i.id.as_str()).collect();
    let diagrams: HashSet<&str> = score.chord_diagrams.iter().map(|d| d.id.as_str()).collect();
    for section in score.sections.values_mut() {
        section
            .instrument_changes
            .retain(|c| instruments.contains(c.instrument.as_str()));
        for chord in &mut section.chord_symbols {
            chord.diagram.take_if(|d| !diagrams.contains(d.as_str()));
        }
        for (staff, content) in &mut section.staves {
            content.cues.retain(|c| instrument_of.contains_key(&c.from));
            for voice in &mut content.voices {
                tidy_tremolos(voice);
                for arpeggio in voice.iter_mut().filter_map(|e| e.arpeggio.as_mut()) {
                    arpeggio.to_staff.take_if(|to| {
                        to == staff || instrument_of.get(to) != instrument_of.get(staff)
                    });
                }
            }
        }
        tidy_lines(section);
    }
    for section in score.sections.values_mut() {
        section.irregular_bars.sort_by_key(|b| b.at);
    }
}

/// A tremolo between two notes needs a next note of the same length. Without
/// one, the note is left plain.
fn tidy_tremolos(voice: &mut [Event]) {
    let between = |e: &Event| {
        e.tremolo
            .as_ref()
            .is_some_and(|t| t.kind == TremoloKind::WithNext)
    };
    let mut second = false;
    for i in 0..voice.len() {
        if voice[i].grace.is_some() {
            continue;
        }
        if !between(&voice[i]) {
            second = false;
            continue;
        }
        let e = &voice[i];
        let paired = !second
            && !e.notes.is_empty()
            && voice[i + 1..]
                .iter()
                .find(|n| n.grace.is_none())
                .is_some_and(|n| n.at == e.at + e.dur && n.dur == e.dur && !n.notes.is_empty());
        if !paired {
            voice[i].tremolo = None;
        }
        second = paired;
    }
}

/// Keeps the ends of lines on notes that are there. An end that is further
/// into its note than the note is long moves on along the notes tied to it.
fn tidy_lines(section: &mut Section) {
    let special = section.lines.iter().any(|l| {
        l.from_note.is_some()
            || l.to_note.is_some()
            || l.from_after.is_some()
            || l.to_after.is_some()
    });
    if !special {
        return;
    }
    let places: HashMap<String, (&[Event], usize)> = section
        .staves
        .values()
        .flat_map(|c| &c.voices)
        .flat_map(|v| {
            v.iter()
                .enumerate()
                .map(move |(i, e)| (e.id.clone(), (v.as_slice(), i)))
        })
        .collect();
    for line in &mut section.lines {
        for (event, after, note, last) in [
            (
                &mut line.from,
                &mut line.from_after,
                &mut line.from_note,
                false,
            ),
            (&mut line.to, &mut line.to_after, &mut line.to_note, true),
        ] {
            let Some(&(voice, mut i)) = places.get(event) else {
                continue;
            };
            if let Some(at) = after {
                // A line may end where its note ends, but starts before that.
                let beyond = |at: Fraction, e: &Event| at > e.dur || (!last && at == e.dur);
                while beyond(*at, &voice[i]) && super::time::joined(voice, i) {
                    *at = *at - voice[i].dur;
                    i += 1;
                }
                *event = voice[i].id.clone();
                if beyond(*at, &voice[i]) {
                    *after = last.then_some(voice[i].dur);
                }
            }
            note.take_if(|id| {
                !voice[i]
                    .notes
                    .iter()
                    .any(|n| n.id.as_deref() == Some(id.as_str()))
            });
        }
    }
}
