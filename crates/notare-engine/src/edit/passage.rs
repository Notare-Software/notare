//! Commands that work on a stretch of music rather than one event: bars,
//! copies, flips, voice swaps and staff moves.

use std::collections::HashMap;

use notare_model::{Clef, Event, Fraction, Lyric, Placement, Score, Section, StemDirection, Text};

use super::{
    EditError, Loc, Passage, bar_at, bar_starts, clear_range, ensure_voice, find_event,
    insert_sorted, next_event_number, place, section_mut, tuplet_of, unique_in,
};
use crate::bars;

/// The first bar start at or after the end of the music.
pub(super) fn next_bar_start(section: &Section) -> Fraction {
    let end = bars::section_length(section);
    bar_starts(section, end + section.time.bar_length())
        .into_iter()
        .find(|s| *s >= end)
        .unwrap_or(end)
}

/// Every staff of a section with its number of voices.
pub(super) fn voices(section: &Section) -> Vec<(String, usize)> {
    section
        .staves
        .iter()
        .map(|(id, c)| (id.clone(), c.voices.len()))
        .collect()
}

/// Deletes `[from, to)` on every staff and moves later music back.
pub(super) fn delete_bars(section: &mut Section, section_id: &str, from: Fraction, to: Fraction) {
    for (staff, n) in voices(section) {
        for voice in 0..n {
            let loc = Loc {
                section: section_id.to_owned(),
                staff: staff.clone(),
                voice,
            };
            clear_range(section, &loc, from, to);
        }
        if let Some(content) = section.staves.get_mut(&staff) {
            content.clef_changes.retain(|c| c.at < from || c.at >= to);
        }
    }
    let inside = |at: Fraction| at >= from && at < to;
    section.chord_symbols.retain(|c| !inside(c.at));
    section.key_changes.retain(|c| !inside(c.at));
    section.time_changes.retain(|c| !inside(c.at));
    section.tempo_changes.retain(|c| !inside(c.at));
    section.rehearsal_marks.retain(|c| !inside(c.at));
    section.texts.retain(|t| !t.at.is_some_and(inside));
    // A barline at `to` ended the last deleted bar.
    section.barlines.retain(|b| b.at <= from || b.at > to);
    super::shift_after(section, to, from - to);
}

/// The clef in force on a staff at a position.
fn clef_at(score: &Score, section: &Section, staff: &str, at: Fraction) -> Clef {
    let start = score
        .instruments
        .iter()
        .flat_map(|i| &i.staves)
        .find(|s| s.id == staff)
        .map_or(Clef::Treble, |s| s.clef);
    section
        .staves
        .get(staff)
        .and_then(|c| {
            c.clef_changes
                .iter()
                .filter(|c| c.at <= at)
                .max_by_key(|c| c.at)
                .map(|c| c.clef)
        })
        .unwrap_or(start)
}

/// The middle line of a clef, as a diatonic index.
fn middle_line(clef: Clef) -> i32 {
    let (step, octave) = match clef {
        Clef::Treble | Clef::Percussion | Clef::Tab => (6, 4),
        Clef::Treble8vb => (6, 3),
        Clef::Bass => (1, 3),
        Clef::Alto => (0, 4),
        Clef::Tenor => (5, 3),
    };
    octave * 7 + step
}

/// The stem direction the layout gives an event when nothing overrides it.
fn default_stem(score: &Score, section: &Section, id: &str) -> Option<StemDirection> {
    let (staff, voice, i) = find_event(section, id)?;
    let content = &section.staves[&staff];
    let e = &content.voices[voice][i];
    if e.notes.is_empty() {
        return None;
    }
    let others = content
        .voices
        .iter()
        .enumerate()
        .any(|(v, events)| v != voice && events.iter().any(|x| !x.notes.is_empty()));
    if others {
        return Some(if voice % 2 == 0 {
            StemDirection::Up
        } else {
            StemDirection::Down
        });
    }
    let middle = middle_line(clef_at(score, section, &staff, e.at));
    let high = e.notes.iter().map(|n| n.pitch.diatonic_index()).max()? - middle;
    let low = middle - e.notes.iter().map(|n| n.pitch.diatonic_index()).min()?;
    Some(if high >= low {
        StemDirection::Down
    } else {
        StemDirection::Up
    })
}

fn other_stem(d: StemDirection) -> StemDirection {
    match d {
        StemDirection::Up => StemDirection::Down,
        StemDirection::Down => StemDirection::Up,
    }
}

fn other_side(p: Placement) -> Placement {
    match p {
        Placement::Above => Placement::Below,
        Placement::Below => Placement::Above,
    }
}

/// Flips stems and line placements. A flip back to the default clears the
/// override, so the file only stores real overrides.
pub(super) fn flip(
    score: &mut Score,
    section_id: &str,
    events: &[String],
    lines: &[String],
) -> Result<(), EditError> {
    let section = score
        .sections
        .get(section_id)
        .ok_or_else(|| EditError::NoSection(section_id.to_owned()))?;
    let mut stems = Vec::new();
    for id in events {
        let (staff, v, i) =
            find_event(section, id).ok_or_else(|| EditError::NoEvent(id.clone()))?;
        let Some(default) = default_stem(score, section, id) else {
            continue;
        };
        let current = section.staves[&staff].voices[v][i].stem.unwrap_or(default);
        let new = other_stem(current);
        stems.push((staff, v, i, (new != default).then_some(new)));
    }
    let mut places = Vec::new();
    for id in lines {
        let (index, line) = section
            .lines
            .iter()
            .enumerate()
            .find(|(_, l)| l.id == *id)
            .ok_or_else(|| EditError::NotFound(id.clone()))?;
        let default = match line.line_type.as_str() {
            "slur" => {
                let up = [&line.from, &line.to].iter().all(|e| {
                    let stem = find_event(section, e).and_then(|(s, v, i)| {
                        section.staves[&s].voices[v][i]
                            .stem
                            .or_else(|| default_stem(score, section, e))
                    });
                    stem == Some(StemDirection::Up)
                });
                if up {
                    Placement::Below
                } else {
                    Placement::Above
                }
            }
            t if t.starts_with("hairpin") => Placement::Below,
            "ottava.8vb" | "ottava.15mb" | "pedal" => Placement::Below,
            _ => Placement::Above,
        };
        let new = other_side(line.placement.unwrap_or(default));
        places.push((index, (new != default).then_some(new)));
    }
    let section = section_mut(score, section_id)?;
    for (staff, v, i, stem) in stems {
        section.staves.get_mut(&staff).expect("found").voices[v][i].stem = stem;
    }
    for (i, placement) in places {
        section.lines[i].placement = placement;
    }
    Ok(())
}

/// Swaps the events of voices 1 and 2 that start in `[from, to)`.
pub(super) fn swap_voices(section: &mut Section, staff: &str, from: Fraction, to: Fraction) {
    let content = section.staves.entry(staff.to_owned()).or_default();
    ensure_voice(content, 1);
    let inside = |e: &Event| e.at >= from && e.at < to;
    let one: Vec<Event> = content.voices[0]
        .iter()
        .filter(|e| inside(e))
        .cloned()
        .collect();
    let two: Vec<Event> = content.voices[1]
        .iter()
        .filter(|e| inside(e))
        .cloned()
        .collect();
    content.voices[0].retain(|e| !inside(e));
    content.voices[1].retain(|e| !inside(e));
    for e in two {
        insert_sorted(&mut content.voices[0], e);
    }
    for e in one {
        insert_sorted(&mut content.voices[1], e);
    }
    while content.voices.len() > 1 && content.voices.last().is_some_and(Vec::is_empty) {
        content.voices.pop();
    }
}

/// Moves events to the same voice and position on another staff.
pub(super) fn move_to_staff(
    section: &mut Section,
    section_id: &str,
    events: &[String],
    staff: &str,
) -> Result<(), EditError> {
    for id in events {
        let (from, voice, i) =
            find_event(section, id).ok_or_else(|| EditError::NoEvent(id.clone()))?;
        if from == staff {
            continue;
        }
        if tuplet_of(&section.staves[&from], voice, id).is_some() {
            return Err(EditError::Invalid(
                "a note in a tuplet moves with its tuplet",
            ));
        }
        let e = section
            .staves
            .get_mut(&from)
            .expect("found")
            .voices
            .get_mut(voice)
            .expect("found")
            .remove(i);
        let loc = Loc {
            section: section_id.to_owned(),
            staff: staff.to_owned(),
            voice,
        };
        if e.grace.is_none() {
            clear_range(section, &loc, e.at, e.at + e.dur);
        }
        let content = section.staves.entry(staff.to_owned()).or_default();
        ensure_voice(content, voice);
        insert_sorted(&mut content.voices[voice], e);
    }
    Ok(())
}

/// Copies a passage. Tuplets, lines, lyrics and text wholly inside it come
/// along. Returns the id of the first event written.
pub(super) fn copy(
    score: &mut Score,
    source: &Section,
    passage: &Passage,
    to_section: &str,
    to_staves: &[String],
    at: Fraction,
) -> Result<Option<String>, EditError> {
    let target = section_mut(score, to_section)?;
    let shift = |x: Fraction| x - passage.from + at;
    let len = passage.to - passage.from;
    let mut ids: HashMap<String, String> = HashMap::new();
    let mut first: Option<(Fraction, String)> = None;
    for (staff, to_staff) in passage.staves.iter().zip(to_staves) {
        let Some(content) = source.staves.get(staff) else {
            continue;
        };
        let range = match passage.voice {
            Some(v) => v..v + 1,
            None => 0..content.voices.len(),
        };
        for v in range {
            let Some(events) = content.voices.get(v) else {
                continue;
            };
            let picked: Vec<&Event> = events
                .iter()
                .filter(|e| e.at >= passage.from && e.at < passage.to)
                .collect();
            let loc = Loc {
                section: to_section.to_owned(),
                staff: to_staff.clone(),
                voice: v,
            };
            clear_range(target, &loc, at, at + len);
            if picked.is_empty() {
                continue;
            }
            let start = next_event_number(target);
            let dest = target.staves.entry(to_staff.clone()).or_default();
            ensure_voice(dest, v);
            let last = picked.len() - 1;
            for (next, (k, e)) in (start..).zip(picked.iter().enumerate()) {
                let mut copy = (*e).clone();
                copy.id = format!("e{next}");
                copy.at = shift(e.at);
                if k == last {
                    for n in &mut copy.notes {
                        n.tie = false;
                    }
                }
                ids.insert(e.id.clone(), copy.id.clone());
                if copy.grace.is_none() && first.as_ref().is_none_or(|(a, _)| copy.at < *a) {
                    first = Some((copy.at, copy.id.clone()));
                }
                insert_sorted(&mut dest.voices[v], copy);
            }
            for t in &content.tuplets {
                if let (Some(a), Some(b)) = (ids.get(&t.from), ids.get(&t.to))
                    && picked.iter().any(|e| e.id == t.from)
                {
                    let mut t = t.clone();
                    t.id = unique_in(
                        dest.tuplets.iter().map(|x| x.id.as_str()),
                        "tu",
                        dest.tuplets.len() + 1,
                    );
                    t.from = a.clone();
                    t.to = b.clone();
                    dest.tuplets.push(t);
                }
            }
        }
    }
    for line in &source.lines {
        if let (Some(a), Some(b)) = (ids.get(&line.from), ids.get(&line.to)) {
            let mut line = line.clone();
            line.id = unique_in(
                target.lines.iter().map(|l| l.id.as_str()),
                "l",
                target.lines.len() + 1,
            );
            line.from = a.clone();
            line.to = b.clone();
            target.lines.push(line);
        }
    }
    for lyric in &source.lyrics {
        if let Some(id) = ids.get(&lyric.event) {
            target.lyrics.retain(|l| l.event != *id);
            target.lyrics.push(Lyric {
                event: id.clone(),
                ..lyric.clone()
            });
        }
    }
    let texts: Vec<Text> = source
        .texts
        .iter()
        .filter_map(|t| {
            let id = ids.get(t.event.as_deref()?)?;
            Some(Text {
                event: Some(id.clone()),
                ..t.clone()
            })
        })
        .collect();
    for mut t in texts {
        t.id = unique_in(
            target.texts.iter().map(|x| x.id.as_str()),
            "t",
            target.texts.len() + 1,
        );
        target.texts.push(t);
    }
    // Lyrics are kept in score order.
    let order: HashMap<String, (usize, usize, Fraction)> = target
        .staves
        .iter()
        .enumerate()
        .flat_map(|(si, (_, c))| {
            c.voices.iter().enumerate().flat_map(move |(v, events)| {
                events.iter().map(move |e| (e.id.clone(), (si, v, e.at)))
            })
        })
        .collect();
    target.lyrics.sort_by_key(|l| {
        order
            .get(&l.event)
            .copied()
            .unwrap_or((usize::MAX, 0, Fraction::ZERO))
    });
    Ok(first.map(|(_, id)| id))
}

/// Clears a passage on its staves. The first voice is left with rests, a
/// bar rest for each whole bar; the other voices are left empty.
pub(super) fn clear(section: &mut Section, passage: &Passage) {
    for staff in &passage.staves {
        let voices = section.staves.get(staff).map_or(0, |c| c.voices.len());
        let range = match passage.voice {
            Some(v) => v..v + 1,
            None => 0..voices.max(1),
        };
        for v in range {
            let loc = Loc {
                section: String::new(),
                staff: staff.clone(),
                voice: v,
            };
            clear_range(section, &loc, passage.from, passage.to);
            if v != 0 {
                continue;
            }
            // Rests bar by bar, so a cleared last bar keeps its length.
            let mut at = passage.from;
            while at < passage.to {
                let (_, bar_end) = bar_at(section, at);
                let end = bar_end.min(passage.to);
                place(section, &loc, at, end - at, Vec::new());
                at = end;
            }
        }
    }
}

/// Deletes the Chord Symbols of the bars that lie inside `[from, to)`.
pub(super) fn clear_chords(section: &mut Section, from: Fraction, to: Fraction) {
    let bars: Vec<_> = bars::section_bars(section)
        .into_iter()
        .filter(|b| b.start >= from && b.end() <= to)
        .collect();
    section
        .chord_symbols
        .retain(|c| !bars.iter().any(|b| c.at >= b.start && c.at < b.end()));
}
