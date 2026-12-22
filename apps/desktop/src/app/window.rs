//! The window: its panels, its size and the system it runs on.

use iced::{Task, Vector};

use super::{DragTarget, Editor, Message, WindowMessage};
use crate::shell::{Drag, PANEL_MAX, PANEL_MIN};

impl Editor {
    /// Handles a message about the window.
    pub(super) fn window_message(&mut self, message: WindowMessage) -> Task<Message> {
        match message {
            WindowMessage::Panel(p) => self.panel = p,
            WindowMessage::RibbonTab(tab) => {
                if self.shell.tab == tab {
                    // Clicking the open tab again collapses or expands the ribbon.
                    if self.prefs.ribbon_collapsed {
                        self.prefs.ribbon_collapsed = false;
                        self.save_prefs();
                    }
                }
                self.shell.tab = tab;
            }
            WindowMessage::DragStart(target) => {
                let p = self.shell.pointer;
                self.shell.drag = Some(match target {
                    DragTarget::Keypad => Drag::Keypad {
                        from: p,
                        at: self.shell.keypad_at,
                    },
                    DragTarget::LeftPanel => Drag::LeftPanel {
                        from: p.x,
                        width: self.prefs.arrangement_width,
                    },
                    DragTarget::RightPanel => Drag::RightPanel {
                        from: p.x,
                        width: self.prefs.inspector_width,
                    },
                });
            }
            WindowMessage::Pointer(p) => {
                self.shell.pointer = p;
                match self.shell.drag {
                    Some(Drag::Keypad { from, at }) => {
                        self.shell.keypad_at = at + Vector::new(from.x - p.x, from.y - p.y);
                    }
                    Some(Drag::LeftPanel { from, width }) => {
                        self.prefs.arrangement_width =
                            (width + p.x - from).clamp(PANEL_MIN, PANEL_MAX);
                    }
                    Some(Drag::RightPanel { from, width }) => {
                        self.prefs.inspector_width =
                            (width - (p.x - from)).clamp(PANEL_MIN, PANEL_MAX);
                    }
                    None => {}
                }
            }
            WindowMessage::DragEnd => {
                if let Some(drag) = self.shell.drag.take()
                    && !matches!(drag, Drag::Keypad { .. })
                {
                    self.save_prefs();
                }
            }
            WindowMessage::ScaleFactor(s) => self.scale = s,
            WindowMessage::Modifiers(m) => self.modifiers = m,
            WindowMessage::SystemDark(dark) => self.shell.system_dark = dark,
            WindowMessage::ForceCpu(on) => {
                self.prefs.force_cpu_rendering = on;
                self.save_prefs();
                self.status = "Force CPU rendering takes effect when Notare starts again".into();
            }
        }
        Task::none()
    }
}
