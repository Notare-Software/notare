//! The editor canvas as a model: every section laid out as its own Panorama
//! strip, stacked top to bottom in arrangement order, with hit testing.
//!
//! Positions are in staff spaces ("sp") from the board's top left corner;
//! the camera turns them into pixels.
//!
//! - A section's first entry in the arrangement gets a row with a header and
//!   its strip.
//! - Alternate endings sit to the right of their shared section, on its row.
//! - Later entries of a section (linked repeats) are slim placeholder rows.
//!   Expanded, they show the source's music greyed out with their own lyrics.
//! - Sections not in the arrangement (the Shelf) come last.

use std::collections::HashSet;
use std::sync::Arc;

use notare_engine::edit::section_label;
use notare_engine::input::{key_label, time_text};
use notare_layout::{
    BarBox, DisplayList, EditorMap, EventBox, Item, LayoutMode, MarkBox, NoteBox, Options,
    TextStyle,
};
use notare_model::{Clef, Fraction, Pitch, Score};

/// Height of a section header.
pub const HEADER: f32 = 3.5;
/// Height of a collapsed linked repeat or section.
pub const SLIM: f32 = 3.5;
/// Space between rows.
pub const ROW_GAP: f32 = 2.5;
/// Space between a section and its endings on one row.
pub const ENDING_GAP: f32 = 1.0;
/// Left margin of the board.
pub const MARGIN: f32 = 1.0;
/// Room past a strip's end that still clicks into it, staff spaces.
pub const APPEND: f32 = 2.0;
/// Shelf heading height.
pub const SHELF_HEADING: f32 = 3.0;

/// How a block appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// The section's first entry: its own music.
    Source,
    /// An alternate ending, beside its shared section.
    Ending,
    /// A later entry of a section already shown.
    LinkedRepeat {
        /// The arrangement index of the section's first entry.
        source_entry: usize,
        /// Showing the greyed music and its own lyrics.
        expanded: bool,
    },
    /// A section not in the arrangement.
    Shelf,
}

/// A section's music laid out as one strip.
#[derive(Debug, Clone)]
pub struct Strip {
    /// What to paint, in sp from the strip's top left.
    pub list: Arc<DisplayList>,
    /// The lyrics alone, for expanded linked repeats (drawn in black over the
    /// greyed music).
    pub lyrics: Option<Arc<DisplayList>>,
    /// Staves, bars and events.
    pub map: EditorMap,
    /// The instruments in use, by the id of the player's own: from which x,
    /// and its name. Pinned once the section scrolls left.
    pub names: Vec<(String, f32, String)>,
}

impl Strip {
    /// The name of the instrument in use at an x.
    pub fn name_at(&self, instrument: &str, x: f32) -> &str {
        let names = self.names.iter();
        names
            .filter(|n| n.0 == instrument && n.1 <= x)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or("", |n| &n.2)
    }
}

/// Every instrument in use in a section, for [`Strip::names`].
fn names(
    score: &Score,
    section: &notare_model::Section,
    map: &EditorMap,
) -> Vec<(String, f32, String)> {
    let mut names = Vec::new();
    for player in &score.instruments {
        let changes = section.instrument_changes.iter();
        let changes = changes.filter(|c| c.instrument == player.id);
        names.push((player.id.clone(), f32::NEG_INFINITY, player.name.clone()));
        for change in changes {
            let mut bars = map.bars.iter();
            let bar = bars.rfind(|b| b.start <= change.at);
            if let Some(bar) = bar {
                names.push((player.id.clone(), bar.x(change.at), change.name.clone()));
            }
        }
    }
    names
}

/// One section on the board.
#[derive(Debug, Clone)]
pub struct Block {
    /// Arrangement index, or `None` on the Shelf.
    pub entry: Option<usize>,
    /// Section id.
    pub section: String,
    /// How it appears.
    pub kind: BlockKind,
    /// Header title.
    pub title: String,
    /// Header details: key, time, tempo, pick-up.
    pub details: String,
    /// Top left of the header.
    pub x: f32,
    /// Top of the header.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height of header and strip.
    pub height: f32,
    /// The music, unless collapsed.
    pub strip: Option<Strip>,
}

impl Block {
    /// Top left of the strip.
    pub fn strip_origin(&self) -> (f32, f32) {
        (self.x, self.y + HEADER)
    }

    /// True if the block can be edited directly (not a greyed repeat).
    pub fn editable(&self) -> bool {
        !matches!(self.kind, BlockKind::LinkedRepeat { .. })
    }
}

/// Everything on the canvas.
#[derive(Debug, Clone, Default)]
pub struct Board {
    /// Blocks in arrangement order, then the Shelf.
    pub blocks: Vec<Block>,
    /// y of the Shelf heading, if there is a Shelf.
    pub shelf_y: Option<f32>,
    /// Total width.
    pub width: f32,
    /// Total height.
    pub height: f32,
}

/// What the board needs to know besides the score.
#[derive(Debug, Clone, Default)]
pub struct BoardOptions {
    /// Instrument pitch (true) or Concert Pitch.
    pub instrument_pitch: bool,
    /// Sections shown as a header only.
    pub collapsed: HashSet<String>,
    /// Linked repeats (arrangement entry ids) shown expanded.
    pub expanded: HashSet<String>,
}

fn details(section: &notare_model::Section) -> String {
    let mut parts = vec![key_label(&section.key), time_text(*section.time)];
    if let Some(t) = &section.tempo {
        let mut s = t.text.clone().unwrap_or_default();
        if t.metronome != Some(false) {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(&format!("{} bpm", t.bpm));
        }
        if !s.is_empty() {
            parts.push(s);
        }
    }
    if let Some(p) = section.pickup {
        parts.push(format!("pick-up {}", p));
    }
    if !section.hidden_instruments.is_empty() {
        parts.push(format!("{} hidden", section.hidden_instruments.len()));
    }
    parts.join(" · ")
}

/// Lays one arrangement entry (or a shelf section) out as a strip.
fn strip(score: &Score, section_id: &str, entry: Option<usize>, options: &BoardOptions) -> Strip {
    let section = score.sections[section_id].clone();
    let hidden = section.hidden_instruments.clone();
    let entry = match entry {
        Some(i) => score.arrangement[i].clone(),
        None => notare_model::ArrangementEntry {
            id: format!("shelf-{section_id}"),
            section_id: section_id.to_owned(),
            lyrics: None,
            extra: Default::default(),
        },
    };
    let mut sections = indexmap::IndexMap::new();
    sections.insert(section_id.to_owned(), section);
    let sub = Score {
        instruments: score
            .instruments
            .iter()
            .filter(|i| !hidden.contains(&i.id))
            .cloned()
            .collect(),
        sections,
        arrangement: vec![entry],
        views: Vec::new(),
        brackets: score.brackets.clone(),
        ..score_shell(score)
    };
    let layout_options = Options {
        layout: LayoutMode::Panorama,
        instrument_pitch: options.instrument_pitch,
        staff_space: Some(1.0),
        // Every bar can be edited.
        multi_bar_rests: false,
        cue_labels: true,
        ..Default::default()
    };
    let (layout, map) = notare_layout::layout_for_editor(&sub, &layout_options);
    Strip {
        list: Arc::new(layout.display_list),
        lyrics: None,
        names: names(&sub, &sub.sections[section_id], &map),
        map,
    }
}

/// A copy of the score's top-level fields without instruments or music.
fn score_shell(score: &Score) -> Score {
    Score {
        format: score.format.clone(),
        schema_version: score.schema_version,
        min_reader_version: None,
        generator: None,
        info: score.info.clone(),
        instruments: Vec::new(),
        sections: Default::default(),
        arrangement: Vec::new(),
        views: Vec::new(),
        chord_diagrams: score.chord_diagrams.clone(),
        brackets: Vec::new(),
        extensions: Default::default(),
        extra: Default::default(),
    }
}

/// The lyrics of a display list alone.
fn lyrics_only(list: &DisplayList) -> DisplayList {
    DisplayList {
        items: list
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    Item::Text {
                        style: TextStyle::Lyric,
                        ..
                    }
                )
            })
            .cloned()
            .collect(),
        ..list.clone()
    }
}

impl Board {
    /// Lays the whole board out.
    pub fn new(score: &Score, options: &BoardOptions) -> Board {
        // Rows of blocks; y is filled in once each row's height is known.
        let mut rows: Vec<Vec<Block>> = Vec::new();
        let mut first_entry: std::collections::HashMap<&str, usize> = Default::default();
        // Row index of each source section.
        let mut row_of: std::collections::HashMap<&str, usize> = Default::default();
        for (i, entry) in score.arrangement.iter().enumerate() {
            let Some(section) = score.sections.get(&entry.section_id) else {
                continue;
            };
            let id = entry.section_id.as_str();
            if let Some(&source) = first_entry.get(id) {
                let expanded = options.expanded.contains(&entry.id);
                let strip = expanded.then(|| {
                    let mut s = strip(score, id, Some(i), options);
                    s.lyrics = Some(Arc::new(lyrics_only(&s.list)));
                    s
                });
                let verse = score.arrangement[..=i]
                    .iter()
                    .filter(|e| e.section_id == id)
                    .count();
                rows.push(vec![Block {
                    entry: Some(i),
                    section: id.to_owned(),
                    kind: BlockKind::LinkedRepeat {
                        source_entry: source,
                        expanded,
                    },
                    title: format!("{0} ({verse}), linked to {0}", section_label(score, id)),
                    details: if entry.lyrics.is_some() {
                        "own lyrics".into()
                    } else {
                        "same lyrics".into()
                    },
                    x: MARGIN,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                    strip,
                }]);
                continue;
            }
            first_entry.insert(id, i);
            let collapsed = options.collapsed.contains(id);
            let block = Block {
                entry: Some(i),
                section: id.to_owned(),
                kind: if section.ending_of.is_some() {
                    BlockKind::Ending
                } else {
                    BlockKind::Source
                },
                title: section_label(score, id),
                details: details(section),
                x: MARGIN,
                y: 0.0,
                width: 0.0,
                height: 0.0,
                strip: (!collapsed).then(|| strip(score, id, Some(i), options)),
            };
            let base_row = section
                .ending_of
                .as_deref()
                .and_then(|base| row_of.get(base).copied());
            match base_row {
                Some(r) => rows[r].push(block),
                None => {
                    row_of.insert(id, rows.len());
                    rows.push(vec![block]);
                }
            }
        }
        let shelf: Vec<String> = notare_engine::shelf(score)
            .into_iter()
            .map(str::to_owned)
            .collect();

        let mut board = Board::default();
        let mut y = MARGIN;
        for row in rows {
            let mut x = MARGIN;
            let mut height: f32 = 0.0;
            for mut block in row {
                block.x = x;
                block.y = y;
                let (w, h) = match &block.strip {
                    Some(s) => (s.list.width.max(20.0), HEADER + s.list.height),
                    None => (40.0, SLIM),
                };
                block.width = w;
                block.height = h;
                x += w + ENDING_GAP;
                height = height.max(h);
                board.width = board.width.max(x);
                board.blocks.push(block);
            }
            y += height + ROW_GAP;
        }
        if !shelf.is_empty() {
            board.shelf_y = Some(y);
            y += SHELF_HEADING;
            for id in shelf {
                let section = &score.sections[&id];
                let collapsed = options.collapsed.contains(&id);
                let strip = (!collapsed).then(|| strip(score, &id, None, options));
                let (w, h) = match &strip {
                    Some(s) => (s.list.width.max(20.0), HEADER + s.list.height),
                    None => (40.0, SLIM),
                };
                board.blocks.push(Block {
                    entry: None,
                    section: id.clone(),
                    kind: BlockKind::Shelf,
                    title: section_label(score, &id),
                    details: details(section),
                    x: MARGIN,
                    y,
                    width: w,
                    height: h,
                    strip,
                });
                board.width = board.width.max(MARGIN + w);
                y += h + ROW_GAP;
            }
        }
        board.height = y;
        board
    }

    /// The block for an arrangement entry.
    pub fn block_of_entry(&self, entry: usize) -> Option<usize> {
        self.blocks.iter().position(|b| b.entry == Some(entry))
    }

    /// The block that edits a section: its source (or shelf) block.
    pub fn block_of_section(&self, section: &str) -> Option<usize> {
        self.blocks
            .iter()
            .position(|b| b.section == section && b.editable())
    }

    /// What is under a board position.
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (index, block) = self.blocks.iter().enumerate().find(|(_, b)| {
            // A little room past the right edge, to add notes after the last.
            x >= b.x - 0.5 && x <= b.x + b.width + APPEND && y >= b.y && y <= b.y + b.height
        })?;
        if y < block.y + HEADER || block.strip.is_none() {
            return Some(Hit {
                block: index,
                header: true,
                staff: None,
                bar: None,
                event: None,
                note: None,
                column: None,
                mark: None,
                local: (x - block.x, y - block.y),
            });
        }
        let strip = block.strip.as_ref().expect("checked");
        let (ox, oy) = block.strip_origin();
        let (lx, ly) = (x - ox, y - oy);
        // The nearest staff by its middle line.
        let staff = strip
            .map
            .staves
            .iter()
            .enumerate()
            .min_by(|a, b| {
                let da = (a.1.top + a.1.height / 2.0 - ly).abs();
                let db = (b.1.top + b.1.height / 2.0 - ly).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i);
        let bar = strip
            .map
            .bars
            .iter()
            .position(|b| lx >= b.left && lx < b.right)
            .or_else(|| {
                // Right of the last bar: the end of the section.
                strip
                    .map
                    .bars
                    .last()
                    .filter(|b| lx >= b.right)
                    .map(|_| strip.map.bars.len() - 1)
            });
        let in_column = |e: &&EventBox| lx >= e.x - 0.3 && lx <= e.x + e.width + 0.3;
        let on_staff = |s: usize| {
            let staff_id = strip.map.staves[s].staff.clone();
            strip.map.events.iter().filter(move |e| e.staff == staff_id)
        };
        let event = staff.and_then(|s| {
            on_staff(s)
                .filter(in_column)
                .find(|e| ly >= e.top - 0.7 && ly <= e.bottom + 0.7)
                .map(|e| e.id.clone())
        });
        let note = event
            .as_ref()
            .and_then(|e| note_at(&strip.map, staff.unwrap_or_default(), e, lx, ly));
        let column = staff.and_then(|s| on_staff(s).find(in_column).map(|e| e.id.clone()));
        Some(Hit {
            block: index,
            header: false,
            staff,
            bar,
            event,
            note,
            column,
            mark: mark_at(&strip.map, lx, ly),
            local: (lx, ly),
        })
    }
}

/// Which note of an event has its notehead at a strip position. Noteheads a
/// step apart overlap a little: the nearest centre wins.
fn note_at(map: &EditorMap, staff: usize, event: &str, x: f32, y: f32) -> Option<usize> {
    let staff = &map.staves[staff].staff;
    let off = |n: &NoteBox| ((n.top + n.bottom) / 2.0 - y).abs();
    map.notes
        .iter()
        .filter(|n| n.event == event && n.staff == *staff)
        .filter(|n| x >= n.left - 0.15 && x <= n.right + 0.15)
        .filter(|n| y >= n.top - 0.15 && y <= n.bottom + 0.15)
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .map(|n| n.note)
}

/// The smallest mark at a strip position, unless a notehead is there.
fn mark_at(map: &EditorMap, x: f32, y: f32) -> Option<usize> {
    let on_note = map
        .events
        .iter()
        .any(|e| x >= e.x && x <= e.x + e.width && y >= e.top && y <= e.bottom);
    if on_note {
        return None;
    }
    let area = |m: &MarkBox| (m.right - m.left) * (m.bottom - m.top);
    map.marks
        .iter()
        .enumerate()
        .filter(|(_, m)| x >= m.left && x <= m.right && y >= m.top && y <= m.bottom)
        .min_by(|a, b| area(a.1).total_cmp(&area(b.1)))
        .map(|(i, _)| i)
}

/// What a board position falls on.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Block index.
    pub block: usize,
    /// On the header (or a collapsed block).
    pub header: bool,
    /// Index into the strip's staves.
    pub staff: Option<usize>,
    /// Index into the strip's bars.
    pub bar: Option<usize>,
    /// The event under the pointer.
    pub event: Option<String>,
    /// The event's note whose notehead is under the pointer.
    pub note: Option<usize>,
    /// The event in the pointer's column on that staff, at any height.
    pub column: Option<String>,
    /// The text, line, clef or signature under the pointer: an index into
    /// the strip's marks.
    pub mark: Option<usize>,
    /// Position relative to the strip (or the block, on the header).
    pub local: (f32, f32),
}

/// The written pitch at a height on a staff (`y` from the staff's top line,
/// in sp), snapped to the nearest line or space, natural.
pub fn pitch_at(clef: Clef, y: f32) -> Pitch {
    let half_spaces = ((4.0 - y) * 2.0).round() as i32;
    notare_engine::input::diatonic_shift(clef.bottom_line(), half_spaces, 0)
}

/// The height (sp from the top line) of a written pitch on a staff.
pub fn y_of(clef: Clef, pitch: Pitch) -> f32 {
    let steps = pitch.diatonic_index() - clef.bottom_line().diatonic_index();
    4.0 - steps as f32 / 2.0
}

/// Snaps an x in a bar to the nearest position on a grid of `step` from the
/// bar's start. A position right of the bar's end snaps to the end.
pub fn snap(bar: &BarBox, x: f32, step: Fraction) -> Fraction {
    if x >= bar.right {
        return bar.end;
    }
    let mut best = bar.start;
    let mut best_d = f32::INFINITY;
    let mut at = bar.start;
    while at < bar.end {
        let d = (bar.x(at) - x).abs();
        if d < best_d {
            best_d = d;
            best = at;
        }
        at = at + step;
    }
    best
}

/// x of a section time in a strip: on its bar, or just after the last bar.
pub fn x_of(map: &EditorMap, at: Fraction) -> Option<f32> {
    if let Some(bar) = map.bars.iter().find(|b| b.start <= at && at < b.end) {
        return Some(bar.x(at));
    }
    map.bars.last().map(|b| b.right + 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notare_model::Step;

    fn fixture(name: &str) -> Score {
        let path = format!(
            "{}/../../fixtures/{name}.notare.json",
            env!("CARGO_MANIFEST_DIR")
        );
        notare_model::load_str(&std::fs::read_to_string(path).unwrap())
            .unwrap()
            .score
    }

    #[test]
    fn rows_repeats_endings_and_shelf() {
        let score = fixture("two-endings");
        let board = Board::new(
            &score,
            &BoardOptions {
                instrument_pitch: true,
                ..Default::default()
            },
        );
        let kinds: Vec<_> = board
            .blocks
            .iter()
            .map(|b| (b.section.as_str(), b.kind))
            .collect();
        assert_eq!(kinds[0], ("sec-a", BlockKind::Source));
        assert_eq!(kinds[1], ("sec-a-end1", BlockKind::Ending));
        // Blocks come row by row: both endings share the first row.
        assert_eq!(kinds[2], ("sec-a-end2", BlockKind::Ending));
        assert!(matches!(
            kinds[3].1,
            BlockKind::LinkedRepeat {
                source_entry: 0,
                ..
            }
        ));
        assert_eq!(kinds[4], ("sec-sketch", BlockKind::Shelf));
        // Endings sit on the shared section's row, to its right.
        assert_eq!(board.blocks[1].y, board.blocks[0].y);
        assert!(board.blocks[1].x > board.blocks[0].x + board.blocks[0].width);
        assert!(board.blocks[2].x > board.blocks[1].x);
        // The linked repeat is a slim row below.
        assert!(board.blocks[3].y > board.blocks[0].y);
        assert_eq!(board.blocks[3].height, SLIM);
        assert_eq!(board.block_of_entry(2), Some(3));
        assert!(board.shelf_y.is_some());
    }

    #[test]
    fn hits_staves_bars_and_events() {
        let score = fixture("morning-song");
        let board = Board::new(
            &score,
            &BoardOptions {
                instrument_pitch: true,
                ..Default::default()
            },
        );
        let block = &board.blocks[0];
        let strip = block.strip.as_ref().unwrap();
        let ev = &strip.map.events[0];
        let (ox, oy) = block.strip_origin();
        let hit = board
            .hit(ox + ev.x + ev.width / 2.0, oy + (ev.top + ev.bottom) / 2.0)
            .unwrap();
        assert_eq!(hit.block, 0);
        assert_eq!(hit.event.as_deref(), Some(ev.id.as_str()));
        let header = board.hit(block.x + 2.0, block.y + 1.0).unwrap();
        assert!(header.header);
    }

    #[test]
    fn pitches_from_heights() {
        let e4 = pitch_at(Clef::Treble, 4.0);
        assert_eq!((e4.step, e4.octave), (Step::E, 4));
        let f5 = pitch_at(Clef::Treble, 0.1);
        assert_eq!((f5.step, f5.octave), (Step::F, 5));
        let c4 = pitch_at(Clef::Treble, 5.0);
        assert_eq!((c4.step, c4.octave), (Step::C, 4));
        assert_eq!(y_of(Clef::Bass, pitch_at(Clef::Bass, 1.5)), 1.5);
    }
}
