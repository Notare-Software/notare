//! Pan and zoom.

use iced::Task;
use iced::Vector;

use super::{Editor, Message, ZoomMessage};

impl Editor {
    /// Handles a message about zoom.
    pub(super) fn zoom_message(&mut self, message: ZoomMessage) -> Task<Message> {
        match message {
            ZoomMessage::By(f) => {
                let anchor = Vector::new(self.size.width / 2.0, self.size.height / 2.0);
                self.zoom_at(anchor, f);
            }
            ZoomMessage::FitWidth => {
                let s = (self.size.width / self.board.width.max(1.0)).clamp(4.0, 16.0);
                self.camera.zoom = s / crate::painter::BASE_STAFF_SPACE;
                self.camera.offset = Vector::ZERO;
            }
            ZoomMessage::FitSection => self.fit_section(),
        }
        Task::none()
    }

    pub(super) fn clamp_camera(&mut self) {
        let s = self.camera.staff_space();
        let max_x = (self.board.width * s - self.size.width * 0.5).max(0.0);
        let max_y = (self.board.height * s - self.size.height * 0.5).max(0.0);
        self.camera.offset.x = self.camera.offset.x.clamp(0.0, max_x);
        self.camera.offset.y = self.camera.offset.y.clamp(0.0, max_y);
    }

    pub(super) fn scroll_to_block(&mut self, b: usize) {
        let block = &self.board.blocks[b];
        let (x, y) = self.camera.to_screen(block.x, block.y);
        if y < 0.0 || y > self.size.height * 0.7 {
            self.camera.offset.y += y - 20.0;
        }
        if x < 0.0 || x > self.size.width * 0.7 {
            self.camera.offset.x += x - 20.0;
        }
        self.clamp_camera();
    }

    /// Keeps the caret on screen while typing.
    pub(super) fn follow_caret(&mut self) {
        let marks = self.marks();
        let Some((bi, x, top, _)) = marks.caret else {
            return;
        };
        let block = &self.board.blocks[bi];
        let (sx, sy) = block.strip_origin();
        let (px, py) = self.camera.to_screen(sx + x, sy + top);
        let margin = 80.0;
        if px > self.size.width - margin {
            self.camera.offset.x += px - self.size.width * 0.5;
        } else if px < margin && self.camera.offset.x > 0.0 {
            self.camera.offset.x += px - self.size.width * 0.3;
        }
        if py > self.size.height - margin || py < 20.0 {
            self.camera.offset.y += py - self.size.height * 0.3;
        }
        self.clamp_camera();
    }

    pub(super) fn zoom_at(&mut self, anchor: Vector, factor: f32) {
        let old = self.camera.zoom;
        self.camera.zoom = (old * factor).clamp(0.3, 6.0);
        let k = self.camera.zoom / old;
        self.camera.offset = (self.camera.offset + anchor) * k - anchor;
        self.clamp_camera();
    }

    /// Fits the selected section in the window (Ctrl+0 in Sibelius).
    pub(super) fn fit_section(&mut self) {
        let Some(b) = self.selected_block.or_else(|| {
            self.selected_section()
                .and_then(|s| self.board.block_of_section(s))
        }) else {
            return self.update_fit_width();
        };
        let block = &self.board.blocks[b];
        let (w, h) = (block.width.max(1.0), block.height.max(1.0));
        let space = ((self.size.width - 40.0) / w)
            .min((self.size.height - 40.0) / h)
            .clamp(3.0, 16.0);
        self.camera.zoom = space / crate::painter::BASE_STAFF_SPACE;
        let (bx, by) = (block.x, block.y);
        let s = self.camera.staff_space();
        self.camera.offset = Vector::new(bx * s - 20.0, by * s - 20.0);
        self.clamp_camera();
    }

    pub(super) fn update_fit_width(&mut self) {
        let _ = self.update(Message::Zoom(ZoomMessage::FitWidth));
    }
}
