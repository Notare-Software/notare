//! Find and Go to bar.

use iced::Task;
use notare_engine::edit::section_label;
use notare_model::{Fraction, Score};

use super::{Editor, Message};
use crate::board;
use crate::shell::FindBar;

impl Editor {
    /// Opens the Find bar, or the Go to bar box.
    pub(crate) fn open_find(&mut self, goto: bool) -> Task<Message> {
        self.shell.find = Some(FindBar {
            query: if goto {
                String::new()
            } else {
                self.shell.find_query.clone()
            },
            goto,
            endings: false,
        });
        iced::widget::operation::focus(crate::overlays::FIND_INPUT)
    }

    /// Selects the next match of the Find bar's text: section names,
    /// Rehearsal Marks, text, lyrics and Chord Symbols.
    pub(crate) fn find_next(&mut self) {
        let query = self.shell.find_query.trim().to_lowercase();
        if query.is_empty() {
            return;
        }
        let matches = find_matches(self.doc.score(), &query);
        if matches.is_empty() {
            self.status = format!("No match for “{}”", self.shell.find_query.trim());
            return;
        }
        let i = self.shell.find_index % matches.len();
        self.shell.find_index = i + 1;
        let (section, event, what) = matches[i].clone();
        if let Some(b) = self.board.block_of_section(&section) {
            self.select_block(Some(b));
            self.scroll_to_block(b);
        }
        self.input.cursor.range = None;
        self.input.cursor.selected = event.map(|e| (section, e));
        self.status = format!("{what} ({} of {})", i + 1, matches.len());
    }

    /// Selects the first note of a bar of the selected section (bar 1 is
    /// the first full bar; a pick-up is bar 0).
    pub(super) fn go_to_bar(&mut self, number: &str) {
        let Ok(n) = number.parse::<usize>() else {
            self.status = "Type a bar number".into();
            return;
        };
        let Some(section_id) = self.selected_section().map(str::to_owned) else {
            return;
        };
        let score = self.doc.score();
        let section = &score.sections[&section_id];
        let bars = notare_engine::bars::section_bars(section);
        let pickup = bars.first().is_some_and(|b| b.pickup);
        let index = if pickup { n } else { n.saturating_sub(1) };
        let Some(bar) = bars.get(index) else {
            self.status = format!("This section has {} bars", bars.len() - usize::from(pickup));
            return;
        };
        let first = section
            .staves
            .values()
            .filter_map(|c| c.voices.first())
            .flatten()
            .filter(|e| e.grace.is_none() && e.at >= bar.start && e.at < bar.end())
            .min_by_key(|e| e.at)
            .map(|e| e.id.clone());
        self.input.cursor.range = None;
        self.input.cursor.selected = first.map(|e| (section_id.clone(), e));
        // During note input the caret goes there.
        if self.input.active
            && let Some(c) = self
                .input
                .cursor
                .caret
                .as_mut()
                .filter(|c| c.loc.section == section_id)
        {
            c.at = bar.start;
        }
        if let Some(b) = self.board.block_of_section(&section_id) {
            let strip = self.board.blocks[b].strip.as_ref();
            let x = strip.and_then(|s| board::x_of(&s.map, bar.start));
            if let Some(x) = x {
                let (sx, _) = self.board.blocks[b].strip_origin();
                let (px, _) = self.camera.to_screen(sx + x, 0.0);
                self.camera.offset.x += px - self.size.width * 0.3;
            }
            self.scroll_to_block(b);
        }
        self.status = format!("Bar {n}");
    }
}

/// Matches of a Find: (section id, event to select, what matched), in
/// arrangement order and then the Shelf. `query` is lower case.
fn find_matches(score: &Score, query: &str) -> Vec<(String, Option<String>, String)> {
    let mut order: Vec<String> = Vec::new();
    for e in &score.arrangement {
        if !order.contains(&e.section_id) {
            order.push(e.section_id.clone());
        }
    }
    for id in score.sections.keys() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    let hit = |text: &str| text.to_lowercase().contains(query);
    let mut out = Vec::new();
    for id in order {
        let Some(s) = score.sections.get(&id) else {
            continue;
        };
        let event_at = |at: Fraction| {
            s.staves
                .values()
                .filter_map(|c| c.voices.first())
                .flatten()
                .filter(|e| e.grace.is_none() && e.at >= at)
                .min_by_key(|e| e.at)
                .map(|e| e.id.clone())
        };
        let mut found: Vec<(Fraction, Option<String>, String)> = Vec::new();
        if hit(&s.name) {
            found.push((Fraction::ZERO, None, format!("Section {}", s.name)));
        } else if s.name.trim().is_empty() && hit(&section_label(score, &id)) {
            // Its stand-in name already says "Section".
            found.push((Fraction::ZERO, None, section_label(score, &id)));
        }
        for m in &s.rehearsal_marks {
            if hit(&m.text) {
                found.push((m.at, event_at(m.at), format!("Rehearsal Mark {}", m.text)));
            }
        }
        for c in &s.chord_symbols {
            let text = notare_engine::edit::chord_text(c);
            if hit(&text) {
                found.push((c.at, event_at(c.at), format!("Chord Symbol {text}")));
            }
        }
        let at_of = |event: &str| {
            notare_engine::edit::find_event(s, event)
                .map(|(st, v, i)| s.staves[&st].voices[v][i].at)
                .unwrap_or(Fraction::ZERO)
        };
        for t in &s.texts {
            if hit(&t.text) {
                let at = t
                    .event
                    .as_deref()
                    .map(at_of)
                    .or(t.at)
                    .unwrap_or(Fraction::ZERO);
                let event = t.event.clone().or_else(|| event_at(at));
                found.push((at, event, format!("Text “{}”", t.text)));
            }
        }
        for l in &s.lyrics {
            if hit(&l.text) {
                found.push((
                    at_of(&l.event),
                    Some(l.event.clone()),
                    format!("Lyric “{}”", l.text),
                ));
            }
        }
        found.sort_by_key(|f| f.0);
        out.extend(found.into_iter().map(|(_, e, w)| (id.clone(), e, w)));
    }
    out
}
