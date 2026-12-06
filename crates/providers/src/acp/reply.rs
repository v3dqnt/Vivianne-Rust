//! The reply of a turn as one text, put together from what streamed.

use super::turn::AcpEvent;

#[derive(Default)]
pub(super) struct Reply {
    pub text: String,
    /// A tool ran since the last words: what comes next is a new paragraph, not the rest of the sentence.
    gap: bool,
}

impl Reply {
    pub fn hear(&mut self, event: &AcpEvent) {
        match event {
            AcpEvent::Text(piece) => {
                if std::mem::take(&mut self.gap)
                    && !self.text.is_empty()
                    && !self.text.ends_with('\n')
                    && !piece.starts_with('\n')
                {
                    self.text.push_str("\n\n");
                }
                self.text.push_str(piece);
            }
            AcpEvent::ToolStart { .. } => self.gap = true,
            _ => {}
        }
    }
}
