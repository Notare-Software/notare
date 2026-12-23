//! Preview: the score as the viewer lays it out.

use std::sync::Arc;

use iced::Task;
use iced::Vector;

use super::{Editor, Message, Mode, PreviewMessage};
use crate::painter::PreviewPainter;

/// Preview settings.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewState {
    /// `None` for the full score, or a view or instrument id.
    pub target: Option<String>,
    /// Half steps.
    pub transpose: i32,
    /// Index into [`crate::painter::DEVICES`].
    pub device: usize,
    /// Landscape (Panorama) rather than portrait (Wrapped).
    pub landscape: bool,
    /// Multi-bar rests in the part of one instrument.
    pub multi_bar_rests: bool,
    /// Scroll inside the device.
    pub scroll: Vector,
}

impl Editor {
    /// Handles a message about what Preview shows.
    pub(super) fn preview_message(&mut self, message: PreviewMessage) -> Task<Message> {
        match message {
            PreviewMessage::Target(t) => self.preview.target = t,
            PreviewMessage::Transpose(d) => {
                self.preview.transpose = (self.preview.transpose + d).clamp(-11, 11)
            }
            PreviewMessage::Device(d) => {
                self.preview.device = d;
                self.preview.scroll = Vector::ZERO;
            }
            PreviewMessage::MultiBarRests(on) => {
                self.preview.multi_bar_rests = on;
                self.preview.scroll = Vector::ZERO;
            }
            PreviewMessage::Landscape(l) => {
                self.preview.landscape = l;
                self.preview.scroll = Vector::ZERO;
            }
        }
        Task::none()
    }

    /// Lays out Preview again when the score or its settings changed.
    pub(super) fn refresh_preview(&mut self) {
        if self.mode != Mode::Preview {
            return;
        }
        let (_, w, h) = crate::painter::DEVICES[self.preview.device];
        let device = if self.preview.landscape {
            (h, w)
        } else {
            (w, h)
        };
        let key = self.doc.revision();
        let fresh = matches!(&self.preview_cache, Some((k, p, _, _)) if *k == key && p.target == self.preview.target && p.transpose == self.preview.transpose && p.device == self.preview.device && p.landscape == self.preview.landscape && p.multi_bar_rests == self.preview.multi_bar_rests);
        if !fresh {
            let options = notare_layout::Options {
                target: self.preview.target.clone(),
                transpose: self.preview.transpose,
                multi_bar_rests: self.preview.multi_bar_rests,
                instrument_pitch: self.input.prefs.instrument_pitch,
                viewport: Some(notare_layout::Viewport {
                    width: device.0,
                    height: device.1,
                }),
                ..Default::default()
            };
            let layout = notare_layout::layout(self.doc.score(), &options);
            self.preview_cache = Some((
                key,
                self.preview.clone(),
                Arc::new(layout.display_list),
                layout.staff_space,
            ));
        }
    }

    /// The Preview painter, once Preview has been laid out.
    pub fn preview_painter(&self, palette: crate::painter::Palette) -> Option<PreviewPainter> {
        let (_, w, h) = crate::painter::DEVICES[self.preview.device];
        let device = if self.preview.landscape {
            (h, w)
        } else {
            (w, h)
        };
        let key = self.doc.revision();
        let (_, _, list, staff_space) = self.preview_cache.clone()?;
        Some(PreviewPainter {
            list,
            staff_space,
            device,
            scroll: self.preview.scroll,
            revision: key
                ^ (self.preview.device as u64) << 50
                ^ u64::from(self.preview.landscape) << 55
                ^ u64::from(self.preview.multi_bar_rests) << 56
                ^ ((self.preview.transpose + 20) as u64 * 7919)
                ^ self
                    .preview
                    .target
                    .as_ref()
                    .map_or(0, |t| t.len() as u64 * 104_729),
            palette,
        })
    }
}
