//! The popover's messages. The popovers themselves are in
//! [`crate::popovers`].

use iced::Task;

use super::{Editor, Message, PopoverMessage};
use crate::popovers::Step;

impl Editor {
    /// Handles a message about the open popover.
    pub(super) fn popover_message(&mut self, message: PopoverMessage) -> Task<Message> {
        match message {
            PopoverMessage::Input(value) => return self.text_input(value),
            PopoverMessage::Submit => return self.text_commit(Step::Close),
            PopoverMessage::Cancel => self.text_entry = None,
            PopoverMessage::Pick(i) => {
                self.choose(i);
                return self.text_commit(Step::Close);
            }
        }
        Task::none()
    }
}
