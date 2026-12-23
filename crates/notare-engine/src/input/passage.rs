//! Selecting passages, and what works on a whole selection: repeating,
//! copying, flipping, moving between voices and staves, and bars.

use super::*;
use crate::edit::Passage;

/// A passage selected with Shift and the arrows: staves of one section
/// between two positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    /// Section id.
    pub section: String,
    /// Staff ids, in score order.
    pub staves: Vec<String>,
    /// Start.
    pub from: Fraction,
    /// End.
    pub to: Fraction,
}

/// Music on the clipboard: a passage and the section it was copied from,
/// as it was then.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The section, as it was when copied.
    pub source: Box<Section>,
    /// What was copied.
    pub passage: Passage,
}

impl NoteInput {
    /// The selection as a passage: the range, or the selected event (a whole
    /// tuplet when the event is in one).
    pub(super) fn passage(&self, score: &Score) -> Option<Passage> {
        if let Some(r) = &self.cursor.range {
            return Some(Passage {
                section: r.section.clone(),
                staves: r.staves.clone(),
                voice: None,
                from: r.from,
                to: r.to,
            });
        }
        let (section, event) = self.cursor.selected.as_ref()?;
        let (loc, _) = locate(score, section, event).ok()?;
        let s = score.sections.get(section)?;
        if let Some((staff, at, dur)) = bars::gap_rest(s, event) {
            return Some(Passage {
                section: section.clone(),
                staves: vec![staff],
                voice: Some(0),
                from: at,
                to: at + dur,
            });
        }
        let content = s.staves.get(&loc.staff)?;
        let voice = content.voices.get(loc.voice)?;
        let e = voice.iter().find(|e| e.id == *event)?;
        let i = voice.iter().position(|x| x.id == *event)?;
        let mut from = e.at;
        let mut to = e.at + e.dur;
        for t in &content.tuplets {
            let a = voice.iter().position(|x| x.id == t.from);
            let b = voice.iter().position(|x| x.id == t.to);
            if let (Some(a), Some(b)) = (a, b)
                && a <= i
                && i <= b
            {
                from = from.min(voice[a].at);
                to = to.max(voice[b].at + voice[b].dur);
            }
        }
        Some(Passage {
            section: section.clone(),
            staves: vec![loc.staff],
            voice: Some(loc.voice),
            from,
            to,
        })
    }

    /// R: repeats the selection right after itself.
    pub(super) fn repeat(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(p) = self.passage(doc.score()) else {
            return Ok(Effect::Status(
                "Select a note or a passage to repeat".into(),
            ));
        };
        let len = p.to - p.from;
        let out = doc.apply(Command::CopyPassage {
            passage: p.clone(),
            to_section: p.section.clone(),
            to_staves: p.staves.clone(),
            at: p.to,
        })?;
        if let Some(r) = &mut self.cursor.range {
            r.from = p.to;
            r.to = p.to + len;
        } else if out.event.is_some() {
            // The last event of the copy, so R again repeats once more.
            self.cursor.selected =
                last_event_before(doc.score(), &p, p.to + len).or(out.event.clone());
        }
        if self.active
            && let Some(c) = &mut self.cursor.caret
        {
            c.at = p.to + len;
        }
        Ok(Effect::Edited(out))
    }

    /// Alt+click: copies the selection to a place.
    pub fn copy_to(&mut self, doc: &mut Document, target: &Caret) -> Effect {
        let Some(clip) = self.copy(doc) else {
            return Effect::Status("Select a note or a passage to copy".into());
        };
        self.paste(doc, &clip, target)
    }

    /// Copy: the selected passage (or note) and its music as it is now.
    pub fn copy(&self, doc: &Document) -> Option<Clip> {
        let passage = self.passage(doc.score())?;
        let source = doc.score().sections.get(&passage.section)?.clone();
        Some(Clip {
            source: Box::new(source),
            passage,
        })
    }

    /// Paste: writes a copied passage at a place, over what is there, and
    /// selects what was pasted.
    pub fn paste(&mut self, doc: &mut Document, clip: &Clip, target: &Caret) -> Effect {
        let p = &clip.passage;
        let staves = music_staves(doc.score());
        let Some(first) = staves.iter().position(|s| *s == target.loc.staff) else {
            return Effect::Unhandled;
        };
        let Some(to_staves) = staves.get(first..first + p.staves.len()) else {
            return Effect::Status("Not enough staves below to paste into".into());
        };
        let len = p.to - p.from;
        match doc.apply(Command::PastePassage {
            source: clip.source.clone(),
            passage: p.clone(),
            to_section: target.loc.section.clone(),
            to_staves: to_staves.to_vec(),
            at: target.at,
        }) {
            Ok(out) => {
                if self.cursor.range.is_some() || p.voice.is_none() {
                    self.cursor.selected = None;
                    self.cursor.range = Some(Range {
                        section: target.loc.section.clone(),
                        staves: to_staves.to_vec(),
                        from: target.at,
                        to: target.at + len,
                    });
                } else if out.event.is_some() {
                    self.cursor.selected = out.event.clone();
                }
                Effect::Edited(out)
            }
            Err(e) => Effect::Status(e.to_string()),
        }
    }

    /// Where a paste goes: the start of the selected passage or note, or the
    /// caret.
    pub fn paste_target(&self, score: &Score) -> Option<Caret> {
        if let Some(r) = &self.cursor.range {
            return Some(Caret {
                loc: Loc {
                    section: r.section.clone(),
                    staff: r.staves.first()?.clone(),
                    voice: 0,
                },
                at: r.from,
                pitch: None,
            });
        }
        if let Some((section, event)) = &self.cursor.selected {
            let (loc, at) = locate(score, section, event).ok()?;
            return Some(Caret {
                loc,
                at,
                pitch: None,
            });
        }
        self.cursor.caret.clone()
    }

    /// Delete on a passage: clears it to rests and keeps it selected.
    pub fn clear_passage(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(passage) = self.cursor.range.as_ref().map(|r| Passage {
            section: r.section.clone(),
            staves: r.staves.clone(),
            voice: None,
            from: r.from,
            to: r.to,
        }) else {
            return Ok(Effect::Unhandled);
        };
        let out = doc.apply(Command::ClearPassage { passage })?;
        Ok(Effect::Edited(out))
    }

    /// The events a passage covers (notes and rests, not grace notes).
    pub(super) fn passage_events(score: &Score, p: &Passage) -> Vec<String> {
        let Some(s) = score.sections.get(&p.section) else {
            return Vec::new();
        };
        p.staves
            .iter()
            .filter_map(|staff| s.staves.get(staff))
            .flat_map(|c| {
                c.voices.iter().enumerate().flat_map(|(v, events)| {
                    events.iter().filter(move |e| {
                        p.voice.is_none_or(|pv| pv == v) && e.at >= p.from && e.at < p.to
                    })
                })
            })
            .filter(|e| e.grace.is_none())
            .map(|e| e.id.clone())
            .collect()
    }

    /// X: flips stems, and hairpins and ottavas in a passage. Slurs, ties and
    /// tuplets follow the stems.
    pub(super) fn flip(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(p) = self.passage(score) else {
            return Ok(Effect::Unhandled);
        };
        let events = if self.cursor.range.is_some() {
            Self::passage_events(score, &p)
        } else {
            vec![self.cursor.selected.clone().expect("a passage").1]
        };
        let lines = if self.cursor.range.is_some() {
            score.sections[&p.section]
                .lines
                .iter()
                .filter(|l| l.kind() != Some(LineKind::Slur) && events.contains(&l.from))
                .map(|l| l.id.clone())
                .collect()
        } else {
            Vec::new()
        };
        let out = doc.apply(Command::Flip {
            section: p.section,
            events,
            lines,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Shift+V: swaps voices 1 and 2 over the selection.
    pub(super) fn swap_voices(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(p) = self.passage(doc.score()) else {
            return Ok(Effect::Unhandled);
        };
        let commands = p.staves.iter().map(|staff| Command::SwapVoices {
            section: p.section.clone(),
            staff: staff.clone(),
            from: p.from,
            to: p.to,
        });
        let out = doc.apply_all("Swap voices", commands.collect::<Vec<_>>())?;
        if let Some((section, event)) = &self.cursor.selected
            && let Ok((loc, _)) = locate(doc.score(), section, event)
            && let Some(c) = &mut self.cursor.caret
        {
            c.loc.voice = loc.voice;
        }
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    /// Ctrl+Shift+Up and Down: moves the selection to the staff above or below.
    pub(super) fn move_staff(&mut self, doc: &mut Document, up: bool) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(p) = self.passage(score) else {
            return Ok(Effect::Unhandled);
        };
        let staves = music_staves(score);
        let mut order: Vec<String> = p.staves.clone();
        if !up {
            order.reverse();
        }
        let mut commands = Vec::new();
        let mut moved = Vec::new();
        for staff in &order {
            let i = staves.iter().position(|s| s == staff).unwrap_or(0);
            let target = if up {
                i.checked_sub(1).and_then(|j| staves.get(j))
            } else {
                staves.get(i + 1)
            };
            let Some(target) = target else {
                return Ok(Effect::Status(
                    if up {
                        "There is no staff above"
                    } else {
                        "There is no staff below"
                    }
                    .into(),
                ));
            };
            let one = Passage {
                staves: vec![staff.clone()],
                ..p.clone()
            };
            let events = if self.cursor.range.is_some() {
                Self::passage_events(score, &one)
            } else {
                vec![self.cursor.selected.clone().expect("a passage").1]
            };
            commands.push(Command::MoveToStaff {
                section: p.section.clone(),
                events,
                staff: target.clone(),
            });
            moved.push((staff.clone(), target.clone()));
        }
        let out = doc.apply_all("Move to staff", commands)?;
        if let Some(r) = &mut self.cursor.range {
            for s in &mut r.staves {
                if let Some((_, t)) = moved.iter().find(|(f, _)| f == s) {
                    *s = t.clone();
                }
            }
        }
        if let Some(c) = &mut self.cursor.caret
            && let Some((_, t)) = moved.iter().find(|(f, _)| *f == c.loc.staff)
        {
            c.loc.staff = t.clone();
        }
        Ok(Effect::Edited(out.into_iter().next().unwrap_or_default()))
    }

    pub(super) fn section_of_selection(&self) -> Option<String> {
        self.cursor
            .range
            .as_ref()
            .map(|r| r.section.clone())
            .or_else(|| self.cursor.caret.as_ref().map(|c| c.loc.section.clone()))
            .or_else(|| self.cursor.selected.as_ref().map(|s| s.0.clone()))
    }

    /// Ctrl+B: a bar at the end of the section.
    pub(super) fn add_bar(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(section) = self.section_of_selection() else {
            return Ok(Effect::Status("Select a section first".into()));
        };
        let Some(staff) = music_staves(doc.score()).into_iter().next() else {
            return Ok(Effect::Status("Add an instrument first".into()));
        };
        let out = doc.apply(Command::AddBar { section, staff })?;
        Ok(Effect::Edited(Outcome { event: None, ..out }))
    }

    /// Ctrl+Shift+B: a bar before the selected one.
    pub(super) fn insert_bar(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some((loc, at)) = self.position(doc.score()) else {
            return Ok(Effect::Status("Select a bar first".into()));
        };
        let s = doc
            .score()
            .sections
            .get(&loc.section)
            .ok_or_else(|| EditError::NoSection(loc.section.clone()))?;
        let at = edit::bar_at(s, at).0;
        let out = doc.apply(Command::InsertBar {
            section: loc.section,
            at,
        })?;
        Ok(Effect::Edited(out))
    }

    /// Ctrl+Backspace: deletes the bars the selection covers.
    pub(super) fn delete_bars(&mut self, doc: &mut Document) -> Result<Effect, EditError> {
        let Some(p) = self.passage(doc.score()) else {
            return Ok(Effect::Status("Select the bars to delete".into()));
        };
        let s = doc
            .score()
            .sections
            .get(&p.section)
            .ok_or_else(|| EditError::NoSection(p.section.clone()))?;
        let from = edit::bar_at(s, p.from).0;
        let (last_start, last_end) = edit::bar_at(s, p.to);
        let to = if last_start == p.to { p.to } else { last_end };
        let out = doc.apply(Command::DeleteBars {
            section: p.section.clone(),
            from,
            to,
        })?;
        self.cursor.clear_selection();
        if let Some(c) = &mut self.cursor.caret
            && c.loc.section == p.section
        {
            c.at = from;
        }
        Ok(Effect::Edited(out))
    }

    /// Tab and Shift+Tab: the next or previous object in the section, across
    /// staves and voices.
    pub(super) fn cycle(&mut self, doc: &mut Document, forward: bool) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some(section) = self.section_of_selection() else {
            return Ok(Effect::Unhandled);
        };
        let Some(s) = score.sections.get(&section) else {
            return Ok(Effect::Unhandled);
        };
        let staves = music_staves(score);
        let mut all: Vec<(Fraction, usize, usize, bool, String)> = Vec::new();
        for (staff, content) in &s.staves {
            let order = staves.iter().position(|x| x == staff).unwrap_or(usize::MAX);
            for (v, events) in content.voices.iter().enumerate() {
                for e in events {
                    all.push((e.at, order, v, e.grace.is_none(), e.id.clone()));
                }
            }
        }
        if all.is_empty() {
            return Ok(Effect::State);
        }
        all.sort();
        let current = self
            .cursor
            .selected
            .as_ref()
            .filter(|(sec, _)| *sec == section)
            .and_then(|(_, id)| all.iter().position(|x| x.4 == *id));
        let n = all.len();
        let next = match (current, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.cursor.selected = Some((section, all[next].4.clone()));
        self.cursor.range = None;
        self.cursor.chord_note = None;
        Ok(Effect::State)
    }

    /// Alt+Up and Down: one note of the selected chord.
    pub(super) fn chord_step(&mut self, doc: &mut Document, up: bool) -> Result<Effect, EditError> {
        let Some((section, event)) = self.cursor.selected.clone() else {
            return Ok(Effect::Unhandled);
        };
        let n = event_ref(doc.score(), &section, &event)?.notes.len();
        if n < 2 {
            return Ok(Effect::Status("Select a chord to choose its notes".into()));
        }
        let current = self
            .cursor
            .chord_note
            .as_ref()
            .filter(|(id, _)| *id == event)
            .map(|(_, i)| *i);
        let i = match (current, up) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1).min(n - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        self.cursor.chord_note = Some((event, i));
        Ok(Effect::State)
    }

    /// The range, or a new one around the selected event.
    pub(super) fn range_or_selection(&self, score: &Score) -> Option<(Range, usize)> {
        if let Some(r) = &self.cursor.range {
            return Some((r.clone(), 0));
        }
        let (section, event) = self.cursor.selected.as_ref()?;
        let (loc, at) = locate(score, section, event).ok()?;
        let e = event_ref(score, section, event).ok()?;
        Some((
            Range {
                section: section.clone(),
                staves: vec![loc.staff],
                from: at,
                to: at + e.dur,
            },
            loc.voice,
        ))
    }

    /// Shift+Left and Right extend the selection by a note; with Ctrl or
    /// Cmd, by a bar.
    pub(super) fn extend(
        &mut self,
        doc: &mut Document,
        forward: bool,
        by_bar: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((mut r, voice)) = self.range_or_selection(score) else {
            return Ok(Effect::Unhandled);
        };
        let Some(s) = score.sections.get(&r.section) else {
            return Ok(Effect::Unhandled);
        };
        if by_bar {
            if forward {
                r.to = edit::bar_at(s, r.to).1;
            } else {
                let (start, _) = edit::bar_at(s, r.to);
                let back = if start == r.to {
                    edit::bar_at(s, r.to - Fraction::new(1, 1024)).0
                } else {
                    start
                };
                if back > r.from {
                    r.to = back;
                } else {
                    let (bar_start, _) = edit::bar_at(s, r.from);
                    r.from = if bar_start < r.from {
                        bar_start
                    } else if r.from > Fraction::ZERO {
                        edit::bar_at(s, r.from - Fraction::new(1, 1024)).0
                    } else {
                        r.from
                    };
                }
            }
        } else {
            let staff = r.staves.first().cloned().unwrap_or_default();
            let events: Vec<(Fraction, Fraction)> = rests::shown_events(s, &staff, voice)
                .into_iter()
                .map(|(_, at, dur)| (at, at + dur))
                .collect();
            if forward {
                if let Some((_, end)) = events.iter().find(|(at, _)| *at >= r.to) {
                    r.to = *end;
                }
            } else {
                let inside: Vec<&(Fraction, Fraction)> = events
                    .iter()
                    .filter(|(at, end)| *at >= r.from && *end <= r.to)
                    .collect();
                if inside.len() > 1 {
                    r.to = inside.last().expect("two").0;
                } else if let Some((at, _)) = events.iter().rev().find(|(_, end)| *end <= r.from) {
                    r.from = *at;
                }
            }
        }
        self.cursor.range = Some(r);
        Ok(Effect::State)
    }

    /// Shift+Up and Down extend the selection by a staff.
    pub(super) fn extend_staff(
        &mut self,
        doc: &mut Document,
        up: bool,
    ) -> Result<Effect, EditError> {
        let score = doc.score();
        let Some((mut r, _)) = self.range_or_selection(score) else {
            return Ok(Effect::Unhandled);
        };
        let staves = music_staves(score);
        let index = |id: &String| staves.iter().position(|s| s == id).unwrap_or(0);
        let edge = if up {
            r.staves.iter().map(index).min()
        } else {
            r.staves.iter().map(index).max()
        }
        .unwrap_or(0);
        let next = if up {
            edge.checked_sub(1)
        } else {
            Some(edge + 1).filter(|i| *i < staves.len())
        };
        if let Some(i) = next {
            r.staves.push(staves[i].clone());
            r.staves.sort_by_key(index);
        }
        self.cursor.range = Some(r);
        Ok(Effect::State)
    }
}

/// The last event of a passage's first staff that starts before `end`
/// (after a repeat, the end of the copy).
fn last_event_before(score: &Score, p: &Passage, end: Fraction) -> Option<(String, String)> {
    let s = score.sections.get(&p.section)?;
    let content = s.staves.get(p.staves.first()?)?;
    let voice = content.voices.get(p.voice.unwrap_or(0))?;
    voice
        .iter()
        .rfind(|e| e.grace.is_none() && e.at < end)
        .map(|e| (p.section.clone(), e.id.clone()))
}
