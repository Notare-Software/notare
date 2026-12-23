//! Adding cue notes: from the resting bars by the name of the instrument to
//! hear, from the clipboard, and from the music to the players who need it.

use notare_model::{Cue, Event};

use super::*;

/// A player who could get cue notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueReader {
    /// The staff the cue goes on.
    pub staff: String,
    /// The instrument, with its staff when it has more than one.
    pub name: String,
    /// They have a rest in the passage. Cue notes only show there.
    pub rests: bool,
}

/// The staves with music of their own, and what to call each: the name of its
/// instrument, with a number when there are more.
fn named_staves(score: &Score) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for inst in &score.instruments {
        let same = score.instruments.iter().filter(|i| i.name == inst.name);
        let name = if same.count() > 1 {
            let before = score.instruments.iter().take_while(|i| i.id != inst.id);
            let n = before.filter(|i| i.name == inst.name).count();
            format!("{} ({})", inst.name, n + 1)
        } else {
            inst.name.clone()
        };
        let own = inst.staves.iter().filter(|s| s.follows.is_none());
        for (n, staff) in own.enumerate() {
            let name = if n == 0 {
                name.clone()
            } else {
                format!("{name}, staff {}", n + 1)
            };
            out.push((staff.id.clone(), name));
        }
    }
    out
}

/// The name an instrument's staff is typed with for a cue.
pub(super) fn cue_source_name(score: &Score, staff: &str) -> Option<String> {
    let mut staves = named_staves(score).into_iter();
    staves.find(|s| s.0 == staff).map(|s| s.1)
}

/// The staff a typed name means: the whole name, a short name, or how one
/// name starts.
fn staff_named(score: &Score, text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    let staves = named_staves(score);
    let whole = staves.iter().find(|s| s.1.to_lowercase() == text);
    let short = || {
        let is_short = |i: &&notare_model::Instrument| {
            let short = i.short_name.as_deref().unwrap_or_default().to_lowercase();
            !short.is_empty() && short.trim_end_matches('.') == text.trim_end_matches('.')
        };
        let inst = score.instruments.iter().find(is_short)?;
        let staff = inst.staves.iter().find(|s| s.follows.is_none())?;
        staves.iter().find(|s| s.0 == staff.id)
    };
    let start = || {
        staves
            .iter()
            .find(|s| s.1.to_lowercase().starts_with(&text))
    };
    whole.or_else(short).or_else(start).map(|s| s.0.clone())
}

/// Whether an event is a note of its player, and not a rest or a small note.
fn is_played(event: &Event) -> bool {
    !event.cue && (event.slash || !event.is_rest())
}

/// Whether a staff has a note that starts in a stretch.
fn plays(section: &Section, staff: &str, from: Fraction, to: Fraction) -> bool {
    let content = section.staves.get(staff);
    let mut events = content.into_iter().flat_map(|c| c.voices.iter().flatten());
    events.any(|e| is_played(e) && e.at >= from && e.at < to)
}

/// Whether a staff rests anywhere in a stretch.
fn rests(section: &Section, staff: &str, from: Fraction, to: Fraction) -> bool {
    let content = section.staves.get(staff);
    let events = content.into_iter().flat_map(|c| c.voices.iter().flatten());
    let mut played: Vec<_> = events
        .filter(|e| is_played(e) && e.grace.is_none())
        .map(|e| (e.at, e.at + e.dur))
        .collect();
    played.sort();
    let mut at = from;
    for (start, end) in played {
        if start > at {
            break;
        }
        at = at.max(end);
    }
    at < to
}

/// A stretch of a section, and the staves of it that are selected.
struct Place {
    section: String,
    staves: Vec<String>,
    from: Fraction,
    to: Fraction,
}

impl NoteInput {
    /// The choices under a popover's field: what each one types, and its
    /// name.
    pub fn choices(&self, score: &Score, popover: Popover) -> Vec<(String, String)> {
        if popover != Popover::Cue {
            return popover.choices();
        }
        let own = self.cue_place(score).map(|p| p.staves).unwrap_or_default();
        named_staves(score)
            .into_iter()
            .filter(|(staff, _)| !own.contains(staff))
            .map(|(_, name)| (name.clone(), name))
            .collect()
    }

    /// Where a cue goes or comes from: the selected passage, or the bar of
    /// the selected note, rest or caret.
    fn cue_place(&self, score: &Score) -> Option<Place> {
        if let Some(r) = self.cursor.range.as_ref().filter(|_| !self.active) {
            return Some(Place {
                section: r.section.clone(),
                staves: r.staves.clone(),
                from: r.from,
                to: r.to,
            });
        }
        let (loc, at) = self.position(score)?;
        let (from, to) = edit::bar_at(score.sections.get(&loc.section)?, at);
        Some(Place {
            section: loc.section,
            staves: vec![loc.staff],
            from,
            to,
        })
    }

    /// The commands that show `source` to the players of a place.
    fn cue_from(&self, score: &Score, place: &Place, source: &str) -> Result<Vec<Command>, String> {
        let section = score
            .sections
            .get(&place.section)
            .ok_or("The section is gone")?;
        let name = |staff: &str| cue_source_name(score, staff).unwrap_or_default();
        if !plays(section, source, place.from, place.to) {
            return Err(format!("{} has no notes here", name(source)));
        }
        let mut players: Vec<&str> = Vec::new();
        let mut commands = Vec::new();
        for staff in &place.staves {
            let Some((player, _)) = score.staff(staff) else {
                continue;
            };
            // One staff of a piano is enough.
            if staff == source || players.contains(&player.id.as_str()) {
                continue;
            }
            players.push(&player.id);
            if rests(section, staff, place.from, place.to) {
                commands.push(Command::AddCue {
                    section: place.section.clone(),
                    staff: staff.clone(),
                    from: source.to_owned(),
                    at: place.from,
                    dur: place.to - place.from,
                });
            }
        }
        match (players.first(), commands.is_empty()) {
            (None, _) => Err("A cue comes from another instrument".into()),
            (Some(_), true) => Err("Cue notes go over rests, and there are none here".into()),
            _ => Ok(commands),
        }
    }

    /// The commands of a cue typed as the name of an instrument.
    pub(super) fn cue_entry(&self, score: &Score, text: &str) -> Result<Vec<Command>, String> {
        let source = staff_named(score, text)
            .ok_or_else(|| format!("“{text}” is not an instrument of this score"))?;
        let place = self
            .cue_place(score)
            .ok_or("Select the resting bars first")?;
        self.cue_from(score, &place, &source)
    }

    /// Paste as Cue: shows the music that was copied to the player of the
    /// selected bars. It is not a copy, so it stays the same as its source.
    pub fn paste_as_cue(&self, doc: &mut Document, clip: &Clip) -> Effect {
        let score = doc.score();
        let Some(source) = clip.passage.staves.first() else {
            return Effect::State;
        };
        let place = self.cue_place(score);
        let Some(mut place) = place else {
            return Effect::Status("Select the resting bars first".into());
        };
        let copied = &clip.passage;
        if place.section != copied.section || place.from >= copied.to || place.to <= copied.from {
            return Effect::Status(
                "A cue plays along with its source: select rests under the music you copied".into(),
            );
        }
        // One bar selected is only where to paste, as with Paste.
        (place.from, place.to) = match &self.cursor.range {
            Some(r) if r.to > edit::bar_at(&score.sections[&r.section], r.from).1 => {
                (place.from.max(copied.from), place.to.min(copied.to))
            }
            _ => (copied.from, copied.to),
        };
        match self.cue_from(score, &place, source) {
            Ok(commands) => apply_cues(doc, commands),
            Err(why) => Effect::Status(why),
        }
    }

    /// The players who can get cue notes of the selected music. `None` when
    /// no notes are selected.
    pub fn cue_readers(&self, score: &Score) -> Option<Vec<CueReader>> {
        let place = self.cue_place(score)?;
        let section = score.sections.get(&place.section)?;
        let source = place.staves.first()?;
        if !plays(section, source, place.from, place.to) {
            return None;
        }
        let (player, _) = score.staff(source)?;
        let staves = named_staves(score).into_iter();
        let others = staves.filter(|(staff, _)| player.staves.iter().all(|s| s.id != *staff));
        Some(
            others
                .map(|(staff, name)| CueReader {
                    rests: rests(section, &staff, place.from, place.to),
                    staff,
                    name,
                })
                .collect(),
        )
    }

    /// Shows the selected music as cue notes on staves of other players.
    pub fn add_cues(&self, doc: &mut Document, readers: &[String]) -> Effect {
        let score = doc.score();
        let Some(place) = self.cue_place(score) else {
            return Effect::Status("Select the music to show first".into());
        };
        let Some(source) = place.staves.first().cloned() else {
            return Effect::State;
        };
        let commands = readers.iter().map(|staff| Command::AddCue {
            section: place.section.clone(),
            staff: staff.clone(),
            from: source.clone(),
            at: place.from,
            dur: place.to - place.from,
        });
        apply_cues(doc, commands.collect())
    }

    /// Moves the end of a cue, or its start, to the bar or beat before or
    /// after.
    pub fn resize_cue(
        &self,
        doc: &mut Document,
        section: &str,
        marking: &Marking,
        end: bool,
        to: Fraction,
    ) -> Effect {
        let score = doc.score();
        let Some(cue) = cue_of(score, section, marking) else {
            return Effect::State;
        };
        let last = cue.at + cue.dur;
        let (at, dur) = if end {
            (cue.at, to - cue.at)
        } else {
            (to, last - to)
        };
        let length = bars::section_length(&score.sections[section]);
        let fits = at >= Fraction::ZERO && dur > Fraction::ZERO && at + dur <= length;
        let Marking::Cue(staff, id) = marking else {
            return Effect::State;
        };
        if !fits || (at, dur) == (cue.at, cue.dur) {
            return Effect::State;
        }
        let command = Command::SetCueRange {
            section: section.to_owned(),
            staff: staff.clone(),
            id: id.clone(),
            at,
            dur,
        };
        match doc.apply(command) {
            Ok(out) => Effect::Edited(out),
            Err(e) => Effect::Status(e.to_string()),
        }
    }
}

/// The cue a marking is.
pub fn cue_of<'a>(score: &'a Score, section: &str, marking: &Marking) -> Option<&'a Cue> {
    let Marking::Cue(staff, id) = marking else {
        return None;
    };
    let content = score.sections.get(section)?.staves.get(staff)?;
    content.cues.iter().find(|c| c.id == *id)
}

fn apply_cues(doc: &mut Document, commands: Vec<Command>) -> Effect {
    if commands.is_empty() {
        return Effect::State;
    }
    match doc.apply_all("Add cue", commands) {
        Ok(_) => Effect::Edited(Outcome::default()),
        Err(e) => Effect::Status(e.to_string()),
    }
}
