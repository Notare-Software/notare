//! Checks that go beyond the JSON Schema: id references and timing.

use std::collections::{HashMap, HashSet};

use crate::{Fraction, Score};

mod details;

/// A problem found by [`validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// JSON-pointer-like path to the problem.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

/// Finds broken references, overlapping events and fields that contradict each
/// other. An empty list means the score is consistent.
#[expect(clippy::too_many_lines, reason = "from before the limit")]
pub fn validate(score: &Score) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut issue = |path: String, message: String| issues.push(Issue { path, message });

    let mut ids = HashSet::new();
    let mut staff_ids = HashSet::new();
    let instrument_ids: HashSet<&str> = score.instruments.iter().map(|i| i.id.as_str()).collect();
    for (i, inst) in score.instruments.iter().enumerate() {
        if !ids.insert(inst.id.as_str()) {
            issue(
                format!("/instruments/{i}/id"),
                format!("duplicate id {:?}", inst.id),
            );
        }
        for (s, staff) in inst.staves.iter().enumerate() {
            if !ids.insert(staff.id.as_str()) {
                issue(
                    format!("/instruments/{i}/staves/{s}/id"),
                    format!("duplicate id {:?}", staff.id),
                );
            }
            staff_ids.insert(staff.id.as_str());
        }
    }

    let mut mark_ids = HashSet::new();
    for (sid, section) in &score.sections {
        let base = format!("/sections/{sid}");
        let mut event_ids = HashSet::new();
        for (staff_id, content) in &section.staves {
            if !staff_ids.contains(staff_id.as_str()) {
                issue(
                    format!("{base}/staves/{staff_id}"),
                    "unknown staff id".into(),
                );
            }
            if content.voices.len() > 4 {
                issue(
                    format!("{base}/staves/{staff_id}/voices"),
                    "more than 4 voices".into(),
                );
            }
            let mut voice_of = HashMap::new();
            for (v, voice) in content.voices.iter().enumerate() {
                let mut end = Fraction::ZERO;
                for (e, event) in voice.iter().enumerate() {
                    let path = format!("{base}/staves/{staff_id}/voices/{v}/{e}");
                    if !event_ids.insert(event.id.as_str()) {
                        issue(path.clone(), format!("duplicate event id {:?}", event.id));
                    }
                    voice_of.insert(event.id.as_str(), (v, e));
                    if event.dur <= Fraction::ZERO {
                        issue(path.clone(), "duration must be positive".into());
                    }
                    if event.at < Fraction::ZERO {
                        issue(path.clone(), "position must not be negative".into());
                    }
                    // A grace note takes no time: it sits at the position of the
                    // event it leads into.
                    if event.grace.is_some() {
                        if event.at < end {
                            issue(
                                path,
                                "grace note before the end of the event before it".into(),
                            );
                        }
                        continue;
                    }
                    if event.at < end {
                        issue(path, "event overlaps the one before it".into());
                    }
                    end = event.at + event.dur;
                }
            }
            for (t, tuplet) in content.tuplets.iter().enumerate() {
                let path = format!("{base}/staves/{staff_id}/tuplets/{t}");
                if tuplet.ratio.contains(&0) {
                    issue(path.clone(), "tuplet ratio must be positive".into());
                }
                match (
                    voice_of.get(tuplet.from.as_str()),
                    voice_of.get(tuplet.to.as_str()),
                ) {
                    (Some((v1, e1)), Some((v2, e2))) => {
                        if v1 != v2 || e1 > e2 {
                            issue(path, "tuplet must run forwards within one voice".into());
                        }
                    }
                    _ => issue(path, "tuplet refers to an unknown event".into()),
                }
            }
            for (c, change) in content.clef_changes.iter().enumerate() {
                if change.at < Fraction::ZERO {
                    issue(
                        format!("{base}/staves/{staff_id}/clefChanges/{c}"),
                        "position must not be negative".into(),
                    );
                }
            }
        }
        for (i, change) in section.time_changes.iter().enumerate() {
            if change.at <= Fraction::ZERO {
                issue(
                    format!("{base}/timeChanges/{i}"),
                    "a time change must come after the start of the section".into(),
                );
            }
        }
        for (i, text) in section.texts.iter().enumerate() {
            let path = format!("{base}/texts/{i}");
            match (&text.event, &text.staff, text.at) {
                (Some(event), _, _) => {
                    if !event_ids.contains(event.as_str()) {
                        issue(path, format!("unknown event {event:?}"));
                    }
                }
                (None, Some(staff), Some(_)) => {
                    if !staff_ids.contains(staff.as_str()) {
                        issue(path, format!("unknown staff {staff:?}"));
                    }
                }
                (None, None, Some(_)) if text.system => {}
                _ => issue(
                    path,
                    "text needs an event, or a staff and a position (or system: true and a position)"
                        .into(),
                ),
            }
        }
        for (i, mark) in section.rehearsal_marks.iter().enumerate() {
            if !mark_ids.insert(mark.id.as_str()) {
                issue(
                    format!("{base}/rehearsalMarks/{i}/id"),
                    format!("duplicate id {:?}", mark.id),
                );
            }
        }
        for (i, line) in section.lines.iter().enumerate() {
            for end in [&line.from, &line.to] {
                if !event_ids.contains(end.as_str()) {
                    issue(
                        format!("{base}/lines/{i}"),
                        format!("unknown event {end:?}"),
                    );
                }
            }
        }
        for (i, lyric) in section.lyrics.iter().enumerate() {
            if !event_ids.contains(lyric.event.as_str()) {
                issue(
                    format!("{base}/lyrics/{i}"),
                    format!("unknown event {:?}", lyric.event),
                );
            }
        }
        for inst in &section.hidden_instruments {
            if !instrument_ids.contains(inst.as_str()) {
                issue(
                    format!("{base}/hiddenInstruments"),
                    format!("unknown instrument {inst:?}"),
                );
            }
        }
        if let Some(shared) = &section.ending_of
            && !score.sections.contains_key(shared)
        {
            issue(
                format!("{base}/endingOf"),
                format!("unknown section {shared:?}"),
            );
        }
    }

    for (i, bracket) in score.brackets.iter().enumerate() {
        for inst in &bracket.instruments {
            if !instrument_ids.contains(inst.as_str()) {
                issue(
                    format!("/brackets/{i}/instruments"),
                    format!("unknown instrument {inst:?}"),
                );
            }
        }
    }

    let mut entry_ids = HashSet::new();
    for (i, entry) in score.arrangement.iter().enumerate() {
        if !entry_ids.insert(entry.id.as_str()) {
            issue(
                format!("/arrangement/{i}/id"),
                format!("duplicate id {:?}", entry.id),
            );
        }
        if !score.sections.contains_key(&entry.section_id) {
            issue(
                format!("/arrangement/{i}/sectionId"),
                format!("unknown section {:?}", entry.section_id),
            );
        }
    }

    for (i, view) in score.views.iter().enumerate() {
        for inst in &view.instruments {
            if !instrument_ids.contains(inst.as_str()) {
                issue(
                    format!("/views/{i}/instruments"),
                    format!("unknown instrument {inst:?}"),
                );
            }
        }
    }

    details::details(score, &mut issues);
    issues
}
