//! Commands on notes, chords and rests: writing them, changing them and
//! moving them.

use notare_model::{
    AccidentalDisplay, Arpeggio, ArpeggioKind, Articulation, BeamMode, Fraction, Grace, Note,
    Notehead, Pitch, Score, StemDirection, Tremolo, TremoloKind, Tuplet,
};

use super::command::{EntryMode, InsertScope, Loc, NoteChange};
use super::drums::check_notes_fit;
use super::lookup::{
    check_own_music, check_pitched, check_staff, event_mut, find_event, section_mut, unique_in,
};
use super::place::{
    Attached, bar_at, clear_range, ensure_voice, forget_events, insert_sorted, next_event_number,
    note, notes, place, rest_event, shift_after, tuplet_of,
};
use super::{EditError, Outcome, passage, time};

pub(super) fn place_event(
    score: &mut Score,
    loc: Loc,
    at: Fraction,
    dur: Fraction,
    pitches: Vec<Pitch>,
    mode: EntryMode,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_own_music(score, &loc.staff)?;
    if !pitches.is_empty() {
        check_pitched(score, &loc.staff)?;
    }
    if loc.voice > 3 {
        return Err(EditError::Invalid("there are four voices"));
    }
    if dur <= Fraction::ZERO || at < Fraction::ZERO {
        return Err(EditError::Invalid("a note needs a positive duration"));
    }
    let section = section_mut(score, &loc.section)?;
    if mode == EntryMode::Insert {
        shift_after(section, at, dur);
    }
    let (id, end) = place(section, &loc, at, dur, notes(pitches));
    out.event = Some((loc.section.clone(), id));
    out.next_at = Some(end);
    Ok(out)
}

pub(super) fn insert_event(
    score: &mut Score,
    loc: Loc,
    at: Fraction,
    dur: Fraction,
    pitches: Vec<Pitch>,
    scope: InsertScope,
    until: Option<Fraction>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_own_music(score, &loc.staff)?;
    if !pitches.is_empty() {
        check_pitched(score, &loc.staff)?;
    }
    if loc.voice > 3 {
        return Err(EditError::Invalid("there are four voices"));
    }
    if dur <= Fraction::ZERO || at < Fraction::ZERO {
        return Err(EditError::Invalid("a note needs a positive duration"));
    }
    let section = section_mut(score, &loc.section)?;
    let until = until.filter(|u| *u > at);
    if scope == InsertScope::All && until.is_none() {
        shift_after(section, at, dur);
    } else {
        let locs: Vec<Loc> = passage::voices(section)
            .into_iter()
            .flat_map(|(staff, n)| (0..n).map(move |v| (staff.clone(), v)))
            .filter(|(staff, v)| match scope {
                InsertScope::Voice => *staff == loc.staff && *v == loc.voice,
                InsertScope::Staff => *staff == loc.staff,
                InsertScope::All => true,
            })
            .map(|(staff, voice)| Loc {
                section: loc.section.clone(),
                staff,
                voice,
            })
            .collect();
        time::open_gap(section, &locs, at, dur, until)?;
    }
    let (id, end) = place(section, &loc, at, dur, notes(pitches));
    out.event = Some((loc.section.clone(), id));
    out.next_at = Some(end);
    Ok(out)
}

pub(super) fn place_tuplet(
    score: &mut Score,
    loc: Loc,
    at: Fraction,
    unit: Fraction,
    ratio: [u32; 2],
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_own_music(score, &loc.staff)?;
    if ratio[0] < 2 || ratio[1] < 1 || unit <= Fraction::ZERO {
        return Err(EditError::Invalid("not a tuplet"));
    }
    let section = section_mut(score, &loc.section)?;
    let actual = i64::from(ratio[0]);
    let normal = i64::from(ratio[1]);
    let each = Fraction::new(unit.num() * normal, unit.den() * actual);
    let span = unit * normal;
    clear_range(section, &loc, at, at + span);
    let mut ids = Vec::new();
    let content = section.staves.entry(loc.staff.clone()).or_default();
    ensure_voice(content, loc.voice);
    let base = next_event_number(section);
    for k in 0..actual {
        let id = format!("e{}", base + k as u64);
        ids.push(id.clone());
        let content = section.staves.get_mut(&loc.staff).expect("just made");
        insert_sorted(
            &mut content.voices[loc.voice],
            rest_event(id, at + each * k, each),
        );
    }
    let content = section.staves.get_mut(&loc.staff).expect("just made");
    let tid = unique_in(
        content.tuplets.iter().map(|t| t.id.as_str()),
        "tu",
        content.tuplets.len() + 1,
    );
    content.tuplets.push(Tuplet {
        id: tid.clone(),
        from: ids[0].clone(),
        to: ids[ids.len() - 1].clone(),
        ratio,
        bracket: None,
        number: None,
        extra: Default::default(),
    });
    out.event = Some((loc.section.clone(), ids[0].clone()));
    out.id = Some(tid);
    out.next_at = Some(at);
    Ok(out)
}

/// Checks that an event is on a staff whose notes have pitches.
fn check_takes_pitches(score: &mut Score, section: &str, event: &str) -> Result<(), EditError> {
    let (staff, _, _) = find_event(section_mut(score, section)?, event)
        .ok_or_else(|| EditError::NoEvent(event.to_owned()))?;
    check_pitched(score, &staff)
}

pub(super) fn add_pitch(
    score: &mut Score,
    section: String,
    event: String,
    pitch: Pitch,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    check_takes_pitches(score, &section, &event)?;
    let ev = event_mut(score, &section, &event)?;
    if !ev.notes.iter().any(|n| n.pitch() == Some(pitch)) {
        ev.notes.push(note(pitch));
        ev.sort_notes();
    }
    out.event = Some((section, event));
    Ok(out)
}

pub(super) fn set_pitch(
    score: &mut Score,
    section: String,
    event: String,
    note: usize,
    pitch: Pitch,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let ev = event_mut(score, &section, &event)?;
    let n = ev
        .notes
        .get_mut(note)
        .ok_or(EditError::Invalid("no such note in the chord"))?;
    if n.pitch().is_none() {
        return Err(EditError::Invalid("a drum has no pitch"));
    }
    n.set_pitch(pitch);
    n.accidental = None;
    ev.sort_notes();
    out.event = Some((section, event));
    Ok(out)
}

pub(super) fn set_pitches(
    score: &mut Score,
    section: String,
    event: String,
    pitches: Vec<Pitch>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let ev = event_mut(score, &section, &event)?;
    if pitches.len() != ev.notes.len() {
        return Err(EditError::Invalid("one pitch per note"));
    }
    if ev.notes.iter().any(|n| n.pitch().is_none()) {
        return Err(EditError::Invalid("a drum has no pitch"));
    }
    for (n, pitch) in ev.notes.iter_mut().zip(pitches) {
        if n.pitch() != Some(pitch) {
            n.set_pitch(pitch);
            n.accidental = None;
        }
    }
    ev.sort_notes();
    out.event = Some((section, event));
    Ok(out)
}

pub(super) fn add_pitches(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    pitches: Vec<Pitch>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    for event in &events {
        check_takes_pitches(score, &section, event)?;
        let ev = event_mut(score, &section, event)?;
        let tie = !ev.notes.is_empty() && ev.notes.iter().all(|n| n.tie);
        for p in &pitches {
            if !ev.notes.iter().any(|n| n.pitch() == Some(*p)) {
                ev.notes.push(Note { tie, ..note(*p) });
            }
        }
        ev.sort_notes();
    }
    out.event = events.into_iter().next().map(|e| (section, e));
    Ok(out)
}

pub(super) fn set_accidental(
    score: &mut Score,
    section: String,
    event: String,
    note: usize,
    display: Option<AccidentalDisplay>,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let ev = event_mut(score, &section, &event)?;
    let n = ev
        .notes
        .get_mut(note)
        .ok_or(EditError::Invalid("no such note in the chord"))?;
    n.accidental = display;
    out.event = Some((section, event));
    Ok(out)
}

pub(super) fn remove_pitch(
    score: &mut Score,
    section: String,
    event: String,
    note: usize,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let ev = event_mut(score, &section, &event)?;
    if note >= ev.notes.len() {
        return Err(EditError::Invalid("no such note in the chord"));
    }
    ev.notes.remove(note);
    out.event = Some((section, event));
    Ok(out)
}

pub(super) fn delete_event(
    score: &mut Score,
    section: String,
    event: String,
) -> Result<Outcome, EditError> {
    let s = section_mut(score, &section)?;
    let (staff, voice, index) =
        find_event(s, &event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
    let content = s.staves.get_mut(&staff).expect("found");
    let in_tuplet = tuplet_of(content, voice, &event).is_some();
    let ev = &mut content.voices[voice][index];
    if in_tuplet && ev.grace.is_none() {
        ev.notes.clear();
        ev.articulations.clear();
        ev.tremolo = None;
        ev.arpeggio = None;
    } else {
        content.voices[voice].remove(index);
        forget_events(s, std::slice::from_ref(&event));
    }
    Ok(Outcome::default())
}

pub(super) fn set_duration(
    score: &mut Score,
    section: String,
    event: String,
    dur: Fraction,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    if dur <= Fraction::ZERO {
        return Err(EditError::Invalid("a note needs a positive duration"));
    }
    let s = section_mut(score, &section)?;
    let (staff, voice, index) =
        find_event(s, &event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
    let content = &s.staves[&staff];
    let ev = &content.voices[voice][index];
    if ev.grace.is_some() {
        let ev = &mut s.staves.get_mut(&staff).expect("found").voices[voice][index];
        ev.dur = dur;
    } else {
        let at = ev.at;
        let notes = ev.notes.clone();
        let loc = Loc {
            section: section.clone(),
            staff,
            voice,
        };
        let marks = Attached::of(s, &loc, index);
        let (id, end) = place(s, &loc, at, dur, notes);
        marks.restore(s, &loc, &id);
        out.event = Some((section, id));
        out.next_at = Some(end);
    }
    Ok(out)
}

pub(super) fn toggle_tie(
    score: &mut Score,
    section: String,
    event: String,
) -> Result<Outcome, EditError> {
    let ev = event_mut(score, &section, &event)?;
    if ev.notes.is_empty() {
        return Err(EditError::Invalid("a rest cannot be tied"));
    }
    let tie = !ev.notes.iter().all(|n| n.tie);
    for n in &mut ev.notes {
        n.tie = tie;
        n.let_ring &= !tie;
    }
    Ok(Outcome::default())
}

pub(super) fn toggle_articulation(
    score: &mut Score,
    section: String,
    event: String,
    articulation: Articulation,
) -> Result<Outcome, EditError> {
    let ev = event_mut(score, &section, &event)?;
    if let Some(i) = ev.articulations.iter().position(|a| *a == articulation) {
        ev.articulations.remove(i);
    } else {
        ev.articulations.push(articulation);
    }
    Ok(Outcome::default())
}

/// The most letters a fingering may have.
const FINGERING: usize = 12;

pub(super) fn set_note(
    score: &mut Score,
    section: String,
    event: String,
    note: Option<usize>,
    change: NoteChange,
) -> Result<Outcome, EditError> {
    let ev = event_mut(score, &section, &event)?;
    if ev.notes.is_empty() {
        return Err(EditError::Invalid("a rest has no notes"));
    }
    let notes = match note {
        None => ev.notes.as_mut_slice(),
        Some(i) => std::slice::from_mut(
            ev.notes
                .get_mut(i)
                .ok_or(EditError::Invalid("no such note in the chord"))?,
        ),
    };
    if let NoteChange::Fingering(Some(text)) = &change
        && text.chars().count() > FINGERING
    {
        return Err(EditError::Invalid("a fingering is a few letters at most"));
    }
    for n in notes {
        match &change {
            NoteChange::Head(head) => n.head = head.filter(|h| *h != Notehead::Normal),
            NoteChange::Ghost(ghost) => n.ghost = *ghost,
            NoteChange::Fingering(text) => {
                n.fingering = text.clone().filter(|t| !t.trim().is_empty());
            }
            NoteChange::Tie(tie) => {
                n.tie = *tie;
                n.let_ring &= !tie;
            }
            NoteChange::LetRing(ring) => {
                n.let_ring = *ring;
                n.tie &= !ring;
            }
            NoteChange::TieSide(side) => n.tie_side = *side,
            NoteChange::String(string) => n.string = *string,
        }
    }
    Ok(Outcome::default())
}

pub(super) fn set_tremolo(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    tremolo: Option<(TremoloKind, Option<u8>)>,
) -> Result<Outcome, EditError> {
    if tremolo.is_some_and(|(_, s)| s.is_some_and(|s| !(1..=5).contains(&s))) {
        return Err(EditError::Invalid("a tremolo has 1 to 5 strokes"));
    }
    let s = section_mut(score, &section)?;
    for id in &events {
        let (staff, voice, i) = find_event(s, id).ok_or_else(|| EditError::NoEvent(id.clone()))?;
        let voice = &mut s.staves.get_mut(&staff).expect("found").voices[voice];
        if tremolo.is_some_and(|(kind, _)| kind == TremoloKind::WithNext) {
            let e = &voice[i];
            let next = voice[i + 1..].iter().find(|n| n.grace.is_none());
            if !next.is_some_and(|n| {
                !n.notes.is_empty() && n.at == e.at + e.dur && n.dur == e.dur && e.grace.is_none()
            }) {
                return Err(EditError::Invalid(
                    "a tremolo between two notes needs a next note as long as this one",
                ));
            }
        }
        let e = &mut voice[i];
        if e.notes.is_empty() && tremolo.is_some() {
            return Err(EditError::Invalid("a rest has no tremolo"));
        }
        e.tremolo = tremolo.map(|(kind, strokes)| Tremolo {
            kind,
            strokes: strokes.filter(|_| kind != TremoloKind::Buzz),
            extra: Default::default(),
        });
    }
    Ok(Outcome::default())
}

pub(super) fn set_arpeggio(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    kind: Option<ArpeggioKind>,
    to_staff: Option<String>,
) -> Result<Outcome, EditError> {
    if let Some(to) = &to_staff {
        check_staff(score, to)?;
    }
    for id in &events {
        let e = event_mut(score, &section, id)?;
        if e.notes.is_empty() && kind.is_some() {
            return Err(EditError::Invalid("a rest has no arpeggio"));
        }
        e.arpeggio = kind.map(|kind| Arpeggio {
            kind,
            to_staff: to_staff.clone(),
            extra: Default::default(),
        });
    }
    Ok(Outcome::default())
}

pub(super) fn add_grace(
    score: &mut Score,
    section: String,
    event: String,
    note: Note,
    dur: Fraction,
    kind: Grace,
) -> Result<Outcome, EditError> {
    let mut out = Outcome::default();
    let s = section_mut(score, &section)?;
    let (staff, voice, index) =
        find_event(s, &event).ok_or_else(|| EditError::NoEvent(event.clone()))?;
    let id = format!("e{}", next_event_number(s));
    let content = s.staves.get_mut(&staff).expect("found");
    let at = content.voices[voice][index].at;
    let mut grace = rest_event(id.clone(), at, dur);
    grace.notes.push(note);
    grace.grace = Some(kind);
    content.voices[voice].insert(index, grace);
    let staff = staff.clone();
    check_notes_fit(score, &section, &staff)?;
    out.event = Some((section, id));
    Ok(out)
}

pub(super) fn set_stem(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    stem: Option<StemDirection>,
) -> Result<Outcome, EditError> {
    for id in &events {
        event_mut(score, &section, id)?.stem = stem;
    }
    Ok(Outcome::default())
}

pub(super) fn set_beam(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    beam: Option<BeamMode>,
) -> Result<Outcome, EditError> {
    for id in &events {
        event_mut(score, &section, id)?.beam = beam;
    }
    Ok(Outcome::default())
}

pub(super) fn set_slash(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    slash: bool,
) -> Result<Outcome, EditError> {
    for id in &events {
        event_mut(score, &section, id)?.slash = slash;
    }
    Ok(Outcome::default())
}

pub(super) fn move_in_time(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    by: Fraction,
) -> Result<Outcome, EditError> {
    time::move_by(section_mut(score, &section)?, &section, &events, by)?;
    Ok(Outcome::default())
}

pub(super) fn lengthen(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    times: Fraction,
    plus: Fraction,
) -> Result<Outcome, EditError> {
    time::set_lengths(section_mut(score, &section)?, &section, &events, |d| {
        Fraction::new(d.num() * times.num(), d.den() * times.den()) + plus
    })?;
    Ok(Outcome::default())
}

pub(super) fn split(
    score: &mut Score,
    section: String,
    events: Vec<String>,
    at: Option<Fraction>,
    grid: Fraction,
) -> Result<Outcome, EditError> {
    if grid <= Fraction::ZERO {
        return Err(EditError::Invalid("the grid must be positive"));
    }
    let s = section_mut(score, &section)?;
    let bars = s.clone();
    let any = time::split(s, &section, &events, |from, to| match at {
        Some(at) => vec![at],
        None => {
            let mut cuts = Vec::new();
            let mut x = bar_at(&bars, from).0;
            while x < to {
                cuts.push(x);
                x = (x + grid).min(bar_at(&bars, x).1);
            }
            cuts
        }
    })?;
    if !any {
        return Err(EditError::Invalid(
            "these notes are no longer than the grid; Alt+[ makes it finer",
        ));
    }
    Ok(Outcome::default())
}
