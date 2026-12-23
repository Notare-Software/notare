//! What is drawn over the board: the selection, the caret and the shadow note.

use iced::Point;
use notare_engine::edit::{EntryMode, Loc};
use notare_engine::input::{Caret, drum_near, music_staff};
use notare_layout::STRING_GAP;
use notare_model::{Clef, Fraction, Staff};

use super::Editor;
use crate::board;
use crate::painter::{CaretShape, Marks};

impl Editor {
    /// The marks to draw: selection, caret, shadow note.
    pub fn marks(&self) -> Marks {
        let mut marks = Marks {
            block: self.selected_block,
            ..Default::default()
        };
        // The selected event, on the selected block when it shows that
        // section (a linked repeat), otherwise on the section's own block.
        // During note input only the caret shows: it often runs ahead of the
        // selected note, and two marks read as two places.
        let hidden = self.input.active && self.input.cursor.caret.is_some();
        if let Some((section, event)) = self.input.cursor.selected.as_ref().filter(|_| !hidden) {
            let block = self
                .selected_block
                .filter(|b| {
                    self.board.blocks[*b].section == *section
                        && self.board.blocks[*b].strip.is_some()
                })
                .or_else(|| self.board.block_of_section(section));
            if let Some(bi) = block
                && let Some(strip) = &self.board.blocks[bi].strip
                && let Some(ev) = strip.map.events.iter().find(|e| e.id == *event)
            {
                let voice = self
                    .doc
                    .score()
                    .sections
                    .get(section)
                    .and_then(|s| notare_engine::edit::find_event(s, event))
                    .map_or(0, |(_, v, _)| v);
                marks.events.push((bi, ev.clone(), voice));
                marks.note = self
                    .input
                    .cursor
                    .chord_note
                    .as_ref()
                    .filter(|(id, _)| id == event)
                    .and_then(|(id, note)| {
                        let notes = &strip.map.notes;
                        notes.iter().find(|n| n.event == *id && n.note == *note)
                    })
                    .map(|note| (bi, note.clone(), voice));
            }
        }
        if let Some(r) = &self.input.cursor.range
            && let Some(bi) = self
                .selected_block
                .filter(|b| self.board.blocks[*b].section == r.section)
                .or_else(|| self.board.block_of_section(&r.section))
            && let Some(strip) = &self.board.blocks[bi].strip
        {
            let score = self.doc.score();
            let staves: Vec<(f32, f32)> = strip
                .map
                .staves
                .iter()
                .filter(|s| r.staves.iter().any(|r| r == music_staff(score, &s.staff)))
                .map(|s| (s.top, s.top + s.height))
                .collect();
            if let (Some(top), Some(bottom), Some(left), Some(right)) = (
                staves.iter().map(|s| s.0).reduce(f32::min),
                staves.iter().map(|s| s.1).reduce(f32::max),
                board::x_of(&strip.map, r.from),
                board::x_of(&strip.map, r.to),
            ) {
                marks.ranges.push((
                    bi,
                    left - 0.5,
                    top - 1.0,
                    right.max(left + 1.0) - 0.3,
                    bottom + 1.0,
                ));
            }
        }
        if let Some(p) = self.hover {
            let (bx, by) = self.camera.to_board(p.x, p.y);
            marks.hover = self.board.hit(bx, by).map(|h| h.block);
        }
        if let Some((section, marking)) = &self.selected_mark
            && let Some((bi, mut m)) = self.mark_box(section, marking)
        {
            // A cue held by one of its ends shows where that would go.
            if let Some(drag) = self.cue_drag.as_ref().filter(|d| d.marking == *marking)
                && let Some(strip) = &self.board.blocks[bi].strip
                && let Some(x) = board::x_of(&strip.map, drag.to)
            {
                if drag.end {
                    m.right = (x - 0.5).max(m.left + 0.5);
                } else {
                    m.left = x.min(m.right - 0.5);
                }
            }
            marks
                .ranges
                .push((bi, m.left - 0.3, m.top - 0.3, m.right + 0.3, m.bottom + 0.3));
        }
        marks.caret_shape = CaretShape {
            locked: self.input.reinput,
            insert: self.input.mode == EntryMode::Insert,
            chord: self.input.dorico.chord_mode,
            rest: self.input.dorico.rest_mode,
            grace: self.input.next.grace.is_some(),
            forced: self.doc.force_duration,
        };
        if self.input.active {
            marks.input_block = self
                .input
                .cursor
                .caret
                .as_ref()
                .and_then(|c| self.board.block_of_section(&c.loc.section));
            let shown = self.input.shown_staff(self.doc.score());
            if let Some(caret) = &self.input.cursor.caret
                && let Some(bi) = self.board.block_of_section(&caret.loc.section)
                && let Some(strip) = &self.board.blocks[bi].strip
            {
                let staff = strip
                    .map
                    .staves
                    .iter()
                    .find(|s| Some(&s.staff) == shown.as_ref())
                    .map(|s| (s.top, s.height));
                if let (Some(x), Some((top, height))) = (board::x_of(&strip.map, caret.at), staff) {
                    marks.caret = Some((bi, x, top, height));
                    let tab = self.input.tab(self.doc.score());
                    marks.string = tab.map(|t| top + f32::from(t.string - 1) * STRING_GAP);
                    let score = self.doc.score();
                    if let (Some(kit), Some(drum)) = (self.input.kit(score), self.input.drum(score))
                    {
                        let position = kit.drums.get(&drum).map_or(0, |d| d.position);
                        marks.string = Some(top + Self::drum_y(kit, position));
                    }
                }
            }
            if let Some(p) = self.hover {
                marks.shadow = match self.mouse_target(p) {
                    // A click there chooses a string.
                    Some((.., Clef::Tab)) => None,
                    Some((.., Clef::Percussion)) => {
                        self.drum_target(p).map(|(bi, x, y, ..)| (bi, x, y))
                    }
                    target => target.map(|(bi, x, y, ..)| (bi, x, y)),
                };
            }
        }
        marks
    }

    /// Where a mouse click in note input would put a note: (block, x, y of
    /// the notehead in the strip, caret, written pitch, staff clef). On a tab
    /// staff the place is what counts, not the pitch.
    #[allow(clippy::type_complexity)]
    pub(super) fn mouse_target(
        &self,
        p: Point,
    ) -> Option<(
        usize,
        f32,
        f32,
        Caret,
        notare_model::Pitch,
        notare_model::Clef,
    )> {
        let (bx, by) = self.camera.to_board(p.x, p.y);
        let hit = self.board.hit(bx, by)?;
        let block = &self.board.blocks[hit.block];
        if hit.header || !block.editable() {
            return None;
        }
        let strip = block.strip.as_ref()?;
        let staff = &strip.map.staves[hit.staff?];
        let bar = &strip.map.bars[hit.bar?];
        let step = self.input.value().min(bar.end - bar.start);
        // Past the end of the section's last bar: the note goes after it.
        let voice = self.input.cursor.caret.as_ref().map_or(0, |c| c.loc.voice);
        let mut at = if hit.local.0 >= bar.right && hit.bar? + 1 == strip.map.bars.len() {
            bar.end
        } else {
            board::snap(bar, hit.local.0, step)
        };
        let music = music_staff(self.doc.score(), &staff.staff);
        // Over a tuplet, notes go on its members' places (a triplet's thirds
        // are not on the plain grid).
        if let Some(member) = self.tuplet_place(&block.section, music, voice, bar, hit.local.0) {
            at = member;
        }
        let x = board::x_of(&strip.map, at)?;
        let pitch = board::pitch_at(staff.clef, hit.local.1 - staff.top);
        let y = staff.top + board::y_of(staff.clef, pitch);
        let caret = Caret {
            loc: Loc {
                section: block.section.clone(),
                staff: music.to_owned(),
                voice,
            },
            at,
            pitch: Some(pitch),
        };
        Some((hit.block, x, y, caret, pitch, staff.clef))
    }

    /// Where a mouse click in note input would put a drum: (block, x, y of
    /// the notehead in the strip, caret, drum). It is the drum written nearest
    /// the pointer. `None` on staves without a drum map.
    pub(super) fn drum_target(&self, p: Point) -> Option<(usize, f32, f32, Caret, String)> {
        let (bi, x, _, caret, ..) = self.mouse_target(p)?;
        let (_, kit) = self.doc.score().staff(&caret.loc.staff)?;
        let (bx, by) = self.camera.to_board(p.x, p.y);
        let hit = self.board.hit(bx, by)?;
        let strip = self.board.blocks[bi].strip.as_ref()?;
        let top = strip.map.staves[hit.staff?].top;
        // The same line as in `drum_y`, solved for the position.
        let position = (Self::drum_y(kit, 0) - (hit.local.1 - top)) * 2.0;
        let drum = drum_near(kit, position)?;
        let y = top + Self::drum_y(kit, kit.drums[drum].position);
        let drum = drum.to_owned();
        let caret = Caret {
            pitch: None,
            ..caret
        };
        Some((bi, x, y, caret, drum))
    }

    /// The height of a drum's place, in spaces below the top of the staff.
    /// Fewer lines than five are in the middle of the space of five.
    fn drum_y(kit: &Staff, position: i8) -> f32 {
        let lines = f32::from(kit.lines.unwrap_or(5).max(1));
        4.0 - (5.0 - lines + f32::from(position)) / 2.0
    }

    /// The string of a tab staff at a height in the strip. `None` on any
    /// other staff.
    pub(super) fn string_at(staff: &notare_layout::StaffBox, y: f32) -> Option<u8> {
        let lines = (staff.height / STRING_GAP).round();
        let line = ((y - staff.top) / STRING_GAP).round().clamp(0.0, lines);
        (staff.clef == Clef::Tab).then_some(line as u8 + 1)
    }

    /// The tuplet member place nearest `x`, when `x` is over a tuplet in
    /// this bar on the staff and voice.
    pub(super) fn tuplet_place(
        &self,
        section: &str,
        staff: &str,
        voice: usize,
        bar: &notare_layout::BarBox,
        x: f32,
    ) -> Option<Fraction> {
        let content = self.doc.score().sections.get(section)?.staves.get(staff)?;
        let events = content.voices.get(voice)?;
        content.tuplets.iter().find_map(|t| {
            let a = events.iter().position(|e| e.id == t.from)?;
            let b = events.iter().position(|e| e.id == t.to)?;
            let members: Vec<Fraction> = events[a..=b]
                .iter()
                .filter(|e| e.grace.is_none())
                .map(|e| e.at)
                .collect();
            let (start, end) = (events[a].at, events[b].at + events[b].dur);
            if start < bar.start || end > bar.end || x < bar.x(start) || x >= bar.x(end) {
                return None;
            }
            members
                .into_iter()
                .min_by(|p, q| (bar.x(*p) - x).abs().total_cmp(&(bar.x(*q) - x).abs()))
        })
    }
}
