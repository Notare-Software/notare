//! Checks that go beyond the JSON Schema: id references and timing.

use std::collections::HashSet;

use crate::{Fraction, Score};

/// A problem found by [`validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// JSON-pointer-like path to the problem.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

/// Finds broken references and overlapping events. An empty list means the score is consistent.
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
            for (v, voice) in content.voices.iter().enumerate() {
                let mut end = Fraction::ZERO;
                for (e, event) in voice.iter().enumerate() {
                    let path = format!("{base}/staves/{staff_id}/voices/{v}/{e}");
                    if !event_ids.insert(event.id.as_str()) {
                        issue(path.clone(), format!("duplicate event id {:?}", event.id));
                    }
                    if event.at < end {
                        issue(path.clone(), "event overlaps the one before it".into());
                    }
                    if event.dur <= Fraction::ZERO {
                        issue(path, "duration must be positive".into());
                    }
                    end = event.at + event.dur;
                }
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

    issues
}
