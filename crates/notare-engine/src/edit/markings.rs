//! Commands on what is written around the notes: signatures and clefs inside a
//! section, barlines, Chord Symbols, lyrics, text and lines.

use notare_model::{
    Barline, BarlineType, ChordSymbol, Clef, ClefChange, Fraction, Key, KeyChange, Line, Lyric,
    RehearsalMark, Score, Syllabic, Tempo, TempoChange, Text, TextType, TimeChange, TimeSignature,
};

use super::command::LyricTarget;
use super::lookup::{check_fifths, check_staff, check_time, find_event, section_mut, unique_in};
use super::{EditError, Outcome};

pub(super) fn set_key_change(
    score: &mut Score,
    section: String,
    at: Fraction,
    fifths: Option<i8>,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    s.key_changes.retain(|c| c.at != at);
    if let Some(fifths) = fifths {
        check_fifths(fifths)?;
        if at <= Fraction::ZERO {
            s.key = Key {
                fifths,
                ..Default::default()
            };
        } else {
            s.key_changes.push(KeyChange {
                at,
                key: Key {
                    fifths,
                    ..Default::default()
                },
                extra: Default::default(),
            });
            s.key_changes.sort_by_key(|c| c.at);
        }
    }
    Ok(Outcome::default())
}

pub(super) fn set_time_change(
    score: &mut Score,
    section: String,
    at: Fraction,
    time: Option<TimeSignature>,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    s.time_changes.retain(|c| c.at != at);
    if let Some(time) = time {
        check_time(time)?;
        if at <= Fraction::ZERO {
            s.time = time.into();
        } else {
            s.time_changes.push(TimeChange {
                at,
                time: time.into(),
                extra: Default::default(),
            });
            s.time_changes.sort_by_key(|c| c.at);
        }
    }
    Ok(Outcome::default())
}

pub(super) fn set_tempo_change(
    score: &mut Score,
    section: String,
    at: Fraction,
    tempo: Option<Tempo>,
) -> Result<Outcome, EditError> {
    if tempo
        .as_ref()
        .is_some_and(|t| t.bpm.is_nan() || t.bpm <= 0.0)
    {
        return Err(EditError::Invalid("tempo must be positive"));
    }
    let s = section_mut(score, &section)?;
    if at <= Fraction::ZERO {
        s.tempo = tempo;
    } else {
        s.tempo_changes.retain(|c| c.at != at);
        if let Some(tempo) = tempo {
            s.tempo_changes.push(TempoChange { at, tempo });
            s.tempo_changes.sort_by_key(|c| c.at);
        }
    }
    Ok(Outcome::default())
}

pub(super) fn set_clef_change(
    score: &mut Score,
    section: String,
    staff: String,
    at: Fraction,
    clef: Option<Clef>,
) -> Result<Outcome, EditError> {
    check_staff(score, &staff)?;
    if at < Fraction::ZERO {
        return Err(EditError::Invalid(
            "a clef change cannot come before the section",
        ));
    }
    let s = section_mut(score, &section)?;
    let content = s.staves.entry(staff).or_default();
    content.clef_changes.retain(|c| c.at != at);
    if let Some(clef) = clef {
        content.clef_changes.push(ClefChange {
            at,
            clef,
            extra: Default::default(),
        });
        content.clef_changes.sort_by_key(|c| c.at);
    }
    Ok(Outcome::default())
}

pub(super) fn set_barline(
    score: &mut Score,
    section: String,
    at: Fraction,
    style: Option<BarlineType>,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    s.barlines.retain(|b| b.at != at);
    if let Some(barline_type) = style {
        s.barlines.push(Barline {
            at,
            barline_type,
            extra: Default::default(),
        });
        s.barlines.sort_by_key(|b| b.at);
    }
    Ok(Outcome::default())
}

pub(super) fn set_chord_symbol(
    score: &mut Score,
    section: String,
    at: Fraction,
    chord: Option<ChordSymbol>,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    s.chord_symbols.retain(|c| c.at != at);
    if let Some(mut chord) = chord {
        chord.at = at;
        s.chord_symbols.push(chord);
        s.chord_symbols.sort_by_key(|c| c.at);
    }
    Ok(Outcome::default())
}

pub(super) fn set_lyric(
    score: &mut Score,
    target: LyricTarget,
    event: String,
    text: Option<String>,
    syllabic: Option<Syllabic>,
    extend: bool,
) -> Result<Outcome, EditError> {
    let text = text.filter(|t| !t.trim().is_empty());
    let lyrics = match &target {
        LyricTarget::Section(id) => {
            let s = section_mut(score, id)?;
            if find_event(s, &event).is_none() {
                return Err(EditError::NoEvent(event));
            }
            &mut s.lyrics
        }
        LyricTarget::Entry(id) => {
            let index = score
                .arrangement
                .iter()
                .position(|e| e.id == *id)
                .ok_or_else(|| EditError::NotFound(id.clone()))?;
            let section_id = score.arrangement[index].section_id.clone();
            let source = score
                .sections
                .get(&section_id)
                .ok_or(EditError::NoSection(section_id))?;
            if find_event(source, &event).is_none() {
                return Err(EditError::NoEvent(event));
            }
            // The first lyric typed on a linked repeat starts its own
            // lyric line rather than editing the source's.
            score.arrangement[index].lyrics.get_or_insert_with(Vec::new)
        }
    };
    lyrics.retain(|l| l.event != event);
    if let Some(text) = text {
        lyrics.push(Lyric {
            event: event.clone(),
            text,
            syllabic,
            extend,
            offset: None,
            extra: Default::default(),
        });
    }
    sort_lyrics(score, &target);
    Ok(Outcome::default())
}

pub(super) fn set_rehearsal_mark(
    score: &mut Score,
    section: String,
    at: Fraction,
    text: Option<String>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let s = section_mut(score, &section)?;
    let old = s.rehearsal_marks.iter().position(|m| m.at == at);
    match (old, text.filter(|t| !t.trim().is_empty())) {
        (Some(i), Some(text)) => s.rehearsal_marks[i].text = text,
        (Some(i), None) => {
            s.rehearsal_marks.remove(i);
        }
        (None, Some(text)) => {
            let id = unique_in(
                s.rehearsal_marks.iter().map(|m| m.id.as_str()),
                "rm",
                s.rehearsal_marks.len() + 1,
            );
            s.rehearsal_marks.push(RehearsalMark {
                id: id.clone(),
                at,
                text,
                offset: None,
                extra: Default::default(),
            });
            s.rehearsal_marks.sort_by_key(|m| m.at);
            out.id = Some(id);
        }
        (None, None) => {}
    }
    Ok(out)
}

pub(super) fn add_text(
    score: &mut Score,
    section: String,
    event: String,
    kind: TextType,
    text: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if text.trim().is_empty() {
        return Err(EditError::Invalid("text is empty"));
    }
    let s = section_mut(score, &section)?;
    if find_event(s, &event).is_none() {
        return Err(EditError::NoEvent(event));
    }
    let id = unique_in(
        s.texts.iter().map(|t| t.id.as_str()),
        "t",
        s.texts.len() + 1,
    );
    s.texts.push(Text {
        id: id.clone(),
        text_type: kind,
        text,
        event: Some(event),
        staff: None,
        at: None,
        system: false,
        placement: None,
        offset: None,
        extra: Default::default(),
    });
    out.id = Some(id);
    Ok(out)
}

pub(super) fn add_text_at(
    score: &mut Score,
    section: String,
    staff: Option<String>,
    at: Fraction,
    kind: TextType,
    text: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if text.trim().is_empty() {
        return Err(EditError::Invalid("text is empty"));
    }
    if let Some(staff) = &staff {
        check_staff(score, staff)?;
    }
    let s = section_mut(score, &section)?;
    let id = unique_in(
        s.texts.iter().map(|t| t.id.as_str()),
        "t",
        s.texts.len() + 1,
    );
    s.texts.push(Text {
        id: id.clone(),
        text_type: kind,
        text,
        event: None,
        system: staff.is_none(),
        staff,
        at: Some(at),
        placement: None,
        offset: None,
        extra: Default::default(),
    });
    out.id = Some(id);
    Ok(out)
}

pub(super) fn set_text(
    score: &mut Score,
    section: String,
    id: String,
    text: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if text.trim().is_empty() {
        return Err(EditError::Invalid("text is empty"));
    }
    section_mut(score, &section)?
        .texts
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or_else(|| EditError::NotFound(id.clone()))?
        .text = text;
    out.id = Some(id);
    Ok(out)
}

pub(super) fn remove_text(
    score: &mut Score,
    section: String,
    id: String,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    let before = s.texts.len();
    s.texts.retain(|t| t.id != id);
    if s.texts.len() == before {
        return Err(EditError::NotFound(id));
    }
    Ok(Outcome::default())
}

pub(super) fn add_line(
    score: &mut Score,
    section: String,
    kind: String,
    from: String,
    to: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let s = section_mut(score, &section)?;
    for e in [&from, &to] {
        if find_event(s, e).is_none() {
            return Err(EditError::NoEvent(e.clone()));
        }
    }
    let id = unique_in(
        s.lines.iter().map(|l| l.id.as_str()),
        "l",
        s.lines.len() + 1,
    );
    s.lines.push(Line {
        id: id.clone(),
        line_type: kind,
        from,
        to,
        from_note: None,
        to_note: None,
        from_after: None,
        to_after: None,
        from_previous: false,
        into_next: false,
        target_tempo: None,
        niente: false,
        placement: None,
        offset: None,
        extra: Default::default(),
    });
    out.id = Some(id);
    Ok(out)
}

pub(super) fn remove_line(
    score: &mut Score,
    section: String,
    id: String,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    let before = s.lines.len();
    s.lines.retain(|l| l.id != id);
    if s.lines.len() == before {
        return Err(EditError::NotFound(id));
    }
    Ok(Outcome::default())
}

pub(super) fn set_line_end(
    score: &mut Score,
    section: String,
    id: String,
    to: String,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let s = section_mut(score, &section)?;
    if find_event(s, &to).is_none() {
        return Err(EditError::NoEvent(to));
    }
    let line = s
        .lines
        .iter_mut()
        .find(|l| l.id == id)
        .ok_or_else(|| EditError::NotFound(id.clone()))?;
    line.to = to;
    line.to_note = None;
    line.to_after = None;
    out.id = Some(id);
    Ok(out)
}

fn sort_lyrics(score: &mut Score, target: &LyricTarget) {
    let (section_id, lyrics) = match target {
        LyricTarget::Section(id) => {
            let s = score.sections.get_mut(id).expect("checked");
            let lyrics = std::mem::take(&mut s.lyrics);
            (id.clone(), lyrics)
        }
        LyricTarget::Entry(id) => {
            let e = score
                .arrangement
                .iter_mut()
                .find(|e| e.id == *id)
                .expect("checked");
            (e.section_id.clone(), e.lyrics.take().unwrap_or_default())
        }
    };
    let section = &score.sections[&section_id];
    let mut keyed: Vec<_> = lyrics
        .into_iter()
        .map(|l| {
            let key = find_event(section, &l.event)
                .map(|(staff, v, i)| {
                    let order = section.staves.get_index_of(&staff).unwrap_or(0);
                    (order, v, section.staves[&staff].voices[v][i].at)
                })
                .unwrap_or((usize::MAX, 0, Fraction::ZERO));
            (key, l)
        })
        .collect();
    keyed.sort_by_key(|a| a.0);
    let lyrics: Vec<Lyric> = keyed.into_iter().map(|(_, l)| l).collect();
    match target {
        LyricTarget::Section(id) => score.sections.get_mut(id).expect("checked").lyrics = lyrics,
        LyricTarget::Entry(id) => {
            score
                .arrangement
                .iter_mut()
                .find(|e| e.id == *id)
                .expect("checked")
                .lyrics = Some(lyrics);
        }
    }
}
