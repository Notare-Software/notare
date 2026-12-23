//! The mouse on the canvas: clicks, drags and the wheel.

use std::time::Instant;

use iced::{Point, Task, Vector};
use notare_engine::edit::{Command, Loc};
use notare_engine::input::{Caret, Marking, Profile, music_staff, music_staves};
use notare_model::Fraction;

use super::{Editor, Message, Mode};
use crate::board::{Block, BlockKind};
use crate::popovers::Step;
use crate::surface::SurfaceEvent;

/// How soon a second click makes a double-click.
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);

impl Editor {
    pub(super) fn surface(&mut self, event: SurfaceEvent) -> Task<Message> {
        if self.mode == Mode::Preview {
            if let SurfaceEvent::Scrolled { dx, dy, .. } = event {
                self.preview.scroll.x =
                    (self.preview.scroll.x - dx - if self.preview.landscape { dy } else { 0.0 })
                        .max(0.0);
                if !self.preview.landscape {
                    self.preview.scroll.y = (self.preview.scroll.y - dy).max(0.0);
                }
            }
            if let SurfaceEvent::Resized(size) = event {
                self.size = size;
            }
            return Task::none();
        }
        match event {
            SurfaceEvent::Resized(size) => {
                self.size = size;
                self.clamp_camera();
            }
            SurfaceEvent::Scrolled {
                at,
                dx,
                dy,
                modifiers,
            } => {
                if modifiers.command() {
                    self.zoom_at(Vector::new(at.x, at.y), 1.0 + dy / 400.0);
                } else if modifiers.shift() {
                    self.camera.offset.x -= dy + dx;
                } else {
                    self.camera.offset.x -= dx;
                    self.camera.offset.y -= dy;
                }
                self.clamp_camera();
            }
            SurfaceEvent::Moved { at } => {
                if let Some((start, offset)) = self.drag {
                    self.camera.offset = offset - Vector::new(at.x - start.x, at.y - start.y);
                    self.clamp_camera();
                }
                self.drag_cue(at);
                self.hover = Some(at);
            }
            SurfaceEvent::Left => self.hover = None,
            SurfaceEvent::Pressed {
                at,
                button,
                modifiers,
            } => {
                if button == iced::mouse::Button::Middle {
                    self.drag = Some((at, self.camera.offset));
                } else if button == iced::mouse::Button::Left && modifiers.alt() {
                    self.shell.context = None;
                    self.alt_click(at);
                } else if button == iced::mouse::Button::Left {
                    self.shell.context = None;
                    // A click outside a popover finishes it, as Return does.
                    if self.text_entry.is_some() {
                        let input = self.input.active;
                        let task = self.text_commit(Step::Close);
                        self.text_entry = None;
                        self.refresh_board();
                        if !input {
                            self.click(at, modifiers.shift());
                        }
                        return task;
                    }
                    let double = self.last_click.take().is_some_and(|(when, p)| {
                        when.elapsed() < DOUBLE_CLICK && (p.x - at.x).hypot(p.y - at.y) < 4.0
                    });
                    if double && let Some((section, marking)) = self.selected_mark.take() {
                        return self.reopen_marking(section, marking);
                    }
                    let typing = self.input.active;
                    self.click(at, modifiers.shift());
                    self.cue_drag = self.grip_cue(at);
                    // In Dorico a double-click on a staff starts note input.
                    if double
                        && !typing
                        && self.input.prefs.profile == Profile::Dorico
                        && self.selected_mark.is_none()
                        && self.block().is_some_and(Block::editable)
                        && (self.input.cursor.range.is_some()
                            || self.input.cursor.selected.is_some())
                        && let Some(caret) = self.input.cursor.caret.clone()
                    {
                        self.input.start(caret);
                    }
                    self.last_click = Some((Instant::now(), at));
                } else if button == iced::mouse::Button::Right {
                    // Select what is under the pointer (outside note input,
                    // where a click would place a note), then offer its
                    // commands.
                    let (bx, by) = self.camera.to_board(at.x, at.y);
                    let hit = self.board.hit(bx, by);
                    let header = hit.as_ref().is_some_and(|h| h.header);
                    let event = hit.as_ref().is_some_and(|h| h.event.is_some());
                    // A right-click inside the bar selection keeps it, so
                    // its commands act on every selected bar.
                    if !self.input.active && !self.in_bar_selection(hit.as_ref()) {
                        self.click(at, false);
                    }
                    let items = self.context_commands(header, event);
                    self.shell.context = Some((self.shell.pointer, items));
                }
            }
            SurfaceEvent::Released { .. } => {
                self.drag = None;
                self.shell.drag = None;
                return self.drop_cue();
            }
        }
        Task::none()
    }

    /// A pitch clicked on a staff line or space, with the Keypad's chosen
    /// accidental (used up) or the one in force there.
    pub(super) fn spelled(
        &mut self,
        caret: &Caret,
        pitch: notare_model::Pitch,
    ) -> notare_model::Pitch {
        self.input
            .spell(self.doc.score(), &caret.loc, caret.at, pitch)
    }

    /// A click on the canvas.
    pub fn click(&mut self, at: Point, shift: bool) {
        self.selected_mark = None;
        let (bx, by) = self.camera.to_board(at.x, at.y);
        let Some(hit) = self.board.hit(bx, by) else {
            self.input.cursor.clear_selection();
            return;
        };
        let block = self.board.blocks[hit.block].clone();
        if hit.header {
            if let BlockKind::LinkedRepeat { .. } = block.kind {
                let id = self.doc.score().arrangement[block.entry.expect("in arrangement")]
                    .id
                    .clone();
                if !self.board_options.expanded.remove(&id) {
                    self.board_options.expanded.insert(id);
                }
            }
            self.select_block(Some(hit.block));
            return;
        }
        self.select_block(Some(hit.block));
        // Texts, lines, clefs and signatures are selected on their own.
        if let Some(m) = hit
            .mark
            .filter(|_| !shift && !self.input.active && block.editable())
        {
            let strip = block.strip.as_ref().expect("not a header");
            let hit = &strip.map.marks[m];
            let marking = crate::popovers::marking(hit);
            self.input.cursor.clear_selection();
            // A Chord Symbol is over several instruments. The one that was
            // clicked is the one whose diagram is changed. A change of
            // instrument is replaced where it stands.
            if let Marking::Chord(at) | Marking::Instrument(_, at) = marking {
                self.input.cursor.caret = Some(Caret {
                    loc: Loc {
                        section: block.section.clone(),
                        staff: hit.staff.clone(),
                        voice: 0,
                    },
                    at,
                    pitch: None,
                });
            }
            self.selected_mark = Some((block.section.clone(), marking));
            return;
        }
        let strip = block.strip.as_ref().expect("not a header");
        // On a tab staff, the string under the pointer.
        let shown = hit.staff.map(|s| &strip.map.staves[s]);
        let string = shown.and_then(|s| Self::string_at(s, hit.local.1));
        if let Some(shown) = shown.filter(|_| self.input.active && block.editable())
            && string.is_some()
        {
            self.click_string(at, &shown.staff, string);
            return;
        }
        if self.input.active && block.editable() {
            self.click_note(at, &hit, &block.section, shift);
            return;
        }
        // Otherwise select the event, or place the caret for note input.
        // Shift-click extends the selection to a passage.
        let chosen = self.input.cursor.chord_note.take();
        if shift
            && let Some(event) = &hit.event
            && let Some(range) = self.passage_to(&block.section, event)
        {
            self.input.cursor.range = Some(range);
            return;
        }
        // What a Shift-click in a bar extends from.
        let anchor = (
            self.input.cursor.range.take(),
            self.input.cursor.selected.clone(),
        );
        let staff = shown.map(|s| {
            let of_note = hit.event.as_ref().zip(hit.note).and_then(|(event, note)| {
                let score = self.doc.score();
                self.input.string_of(score, &block.section, event, note)
            });
            let string = string.map(|s| of_note.unwrap_or(s));
            self.input.enter_staff(self.doc.score(), &s.staff, string)
        });
        if let Some(event) = hit.event {
            self.input.cursor.selected = Some((block.section.clone(), event.clone()));
            // A notehead of a chord is that note alone; clicked again, it is
            // the whole chord.
            let chord = strip.map.notes.iter().filter(|n| n.event == event).count() > 1;
            self.input.cursor.chord_note = hit
                .note
                .filter(|_| chord)
                .map(|note| (event.clone(), note))
                .filter(|note| chosen.as_ref() != Some(note));
            if let Ok((loc, at)) =
                notare_engine::input::locate(self.doc.score(), &block.section, &event)
            {
                self.input.cursor.caret = Some(Caret {
                    loc,
                    at,
                    pitch: None,
                });
            }
        } else {
            self.input.cursor.selected = None;
            // A click in a bar's empty space selects the bar; Shift-click
            // extends a bar selection to it.
            if let (Some(staff), Some(b)) = (staff, hit.bar) {
                let bar = &strip.map.bars[b];
                self.input.cursor.range = Some(self.bar_range(
                    &anchor,
                    &block.section,
                    &staff,
                    bar.start,
                    bar.end,
                    shift,
                ));
                let at = if hit.local.0 >= bar.right {
                    bar.end
                } else {
                    bar.start
                };
                self.input.cursor.caret = Some(Caret {
                    loc: Loc {
                        section: block.section.clone(),
                        staff,
                        voice: self.input.cursor.caret.as_ref().map_or(0, |c| c.loc.voice),
                    },
                    at,
                    pitch: None,
                });
            }
        }
    }

    /// A click on a tab staff in note input: the next fret goes there.
    fn click_string(&mut self, at: Point, staff: &str, string: Option<u8>) {
        let Some((_, _, _, caret, _, _)) = self.mouse_target(at) else {
            return;
        };
        self.input.enter_staff(self.doc.score(), staff, string);
        self.input.cursor.caret = Some(Caret {
            pitch: None,
            ..caret
        });
    }

    /// Mouse entry in note input: a click places a note or drum, and a
    /// Shift-click adds one to the chord under the pointer.
    fn click_note(&mut self, at: Point, hit: &crate::board::Hit, section: &str, shift: bool) {
        if let Some((_, _, _, caret, drum)) = self.drum_target(at) {
            let event = hit.event.as_ref().or(hit.column.as_ref()).filter(|_| shift);
            self.click_drum(&caret, event.map(String::as_str), &drum);
            return;
        }
        // Like a typed letter, the note takes the Keypad's accidental if one
        // is chosen, else the one in force.
        if let (Some(event), true) = (hit.event.as_ref().or(hit.column.as_ref()), shift) {
            // Shift-click adds the pitch to the chord under the pointer.
            if let Some((_, _, _, caret, pitch, _)) = self.mouse_target(at) {
                let pitch = self.spelled(&caret, pitch);
                let stored = self
                    .input
                    .to_stored(self.doc.score(), &caret.loc, caret.at, pitch);
                self.apply(Command::AddPitch {
                    section: section.to_owned(),
                    event: event.clone(),
                    pitch: stored,
                });
            }
            return;
        }
        if let Some((_, _, _, caret, pitch, _)) = self.mouse_target(at) {
            self.input
                .enter_staff(self.doc.score(), &caret.loc.staff, None);
            let pitch = self.spelled(&caret, pitch);
            let stored = self
                .input
                .to_stored(self.doc.score(), &caret.loc, caret.at, pitch);
            let dur = self.input.value();
            if let Some(out) = self.apply(Command::PlaceEvent {
                loc: caret.loc.clone(),
                at: caret.at,
                dur,
                pitches: vec![stored],
                mode: self.input.mode,
            }) {
                self.input.cursor.caret = Some(Caret {
                    at: out.next_at.unwrap_or(caret.at),
                    ..caret
                });
                self.input.cursor.selected = out.event;
            }
        }
    }

    /// Enters a drum at a place, or with an event adds it to that.
    fn click_drum(&mut self, caret: &Caret, event: Option<&str>, drum: &str) {
        if self.refuses_edits() {
            return;
        }
        let effect = if let Some(event) = event {
            let section = &caret.loc.section;
            self.input.add_drum(&mut self.doc, section, event, drum)
        } else {
            self.input
                .enter_staff(self.doc.score(), &caret.loc.staff, None);
            self.input.cursor.caret = Some(caret.clone());
            self.input.enter_drum(&mut self.doc, drum)
        };
        let _ = self.effect(effect);
    }

    /// True when a hit falls inside the selected bars.
    pub(super) fn in_bar_selection(&self, hit: Option<&crate::board::Hit>) -> bool {
        let (Some(hit), Some(r)) = (hit, &self.input.cursor.range) else {
            return false;
        };
        let Some(block) = self.board.blocks.get(hit.block) else {
            return false;
        };
        let (Some(strip), Some(s), Some(b)) = (block.strip.as_ref(), hit.staff, hit.bar) else {
            return false;
        };
        let bar = &strip.map.bars[b];
        block.section == r.section
            && r.staves
                .iter()
                .any(|r| r == music_staff(self.doc.score(), &strip.map.staves[s].staff))
            && bar.start >= r.from
            && bar.start < r.to
    }

    /// The bar selection a click in a bar makes: the bar, or with Shift the
    /// passage from the current selection to it.
    pub(super) fn bar_range(
        &self,
        anchor: &(
            Option<notare_engine::input::Range>,
            Option<(String, String)>,
        ),
        section: &str,
        staff: &str,
        from: Fraction,
        to: Fraction,
        shift: bool,
    ) -> notare_engine::input::Range {
        let one = notare_engine::input::Range {
            section: section.to_owned(),
            staves: vec![staff.to_owned()],
            from,
            to,
        };
        let anchor = match anchor {
            (Some(r), _) if shift && r.section == section => (
                r.staves.first().cloned(),
                r.staves.last().cloned(),
                r.from,
                r.to,
            ),
            (_, Some((sec, ev))) if shift && sec == section => {
                match notare_engine::input::locate(self.doc.score(), sec, ev) {
                    Ok((loc, at)) => (Some(loc.staff.clone()), Some(loc.staff), at, at),
                    Err(_) => return one,
                }
            }
            _ => return one,
        };
        let order = music_staves(self.doc.score());
        let pos = |id: &Option<String>| {
            id.as_ref()
                .and_then(|id| order.iter().position(|x| x == id))
        };
        let (Some(a), Some(b), Some(c)) = (
            pos(&anchor.0),
            pos(&anchor.1),
            order.iter().position(|x| x == staff),
        ) else {
            return one;
        };
        let (top, bottom) = (a.min(c), b.max(c));
        notare_engine::input::Range {
            section: section.to_owned(),
            staves: order[top..=bottom].to_vec(),
            from: anchor.2.min(from),
            to: anchor.3.max(to),
        }
    }

    /// The passage from the selection (or the current passage) to an event,
    /// for Shift-click.
    pub(super) fn passage_to(
        &self,
        section: &str,
        event: &str,
    ) -> Option<notare_engine::input::Range> {
        let score = self.doc.score();
        let extent = |event: &str| notare_engine::input::extent(score, section, event);
        let (staff, _, at, dur) = extent(event)?;
        let (anchor_staff, from, to) = match (&self.input.cursor.range, &self.input.cursor.selected)
        {
            (Some(r), _) if r.section == section => (r.staves.first()?.clone(), r.from, r.to),
            (_, Some((sec, sel))) if sec == section => {
                let (staff, _, at, dur) = extent(sel)?;
                (staff, at, at + dur)
            }
            _ => return None,
        };
        let order = music_staves(score);
        let a = order.iter().position(|x| *x == anchor_staff)?;
        let b = order.iter().position(|x| *x == staff)?;
        let staves = order[a.min(b)..=a.max(b)].to_vec();
        Some(notare_engine::input::Range {
            section: section.to_owned(),
            staves,
            from: from.min(at),
            to: to.max(at + dur),
        })
    }

    /// Alt+click: copies the selection to where the pointer is.
    pub(super) fn alt_click(&mut self, at: Point) {
        if !self.editing() {
            return;
        }
        let (bx, by) = self.camera.to_board(at.x, at.y);
        let Some(hit) = self.board.hit(bx, by) else {
            return;
        };
        let block = &self.board.blocks[hit.block];
        if !block.editable() || hit.header {
            return;
        }
        let Some(strip) = block.strip.as_ref() else {
            return;
        };
        let target_at = if let Some(event) = &hit.event {
            notare_engine::input::locate(self.doc.score(), &block.section, event)
                .ok()
                .map(|(_, a)| a)
        } else {
            hit.bar.map(|b| strip.map.bars[b].start)
        };
        let (Some(s), Some(target_at)) = (hit.staff, target_at) else {
            return;
        };
        let voice = self
            .input
            .cursor
            .selected
            .as_ref()
            .and_then(|(sec, e)| notare_engine::input::locate(self.doc.score(), sec, e).ok())
            .map_or(0, |(l, _)| l.voice);
        let target = Caret {
            loc: Loc {
                section: block.section.clone(),
                staff: music_staff(self.doc.score(), &strip.map.staves[s].staff).to_owned(),
                voice,
            },
            at: target_at,
            pitch: None,
        };
        let effect = self.input.copy_to(&mut self.doc, &target);
        let _ = self.effect(effect);
    }
}
