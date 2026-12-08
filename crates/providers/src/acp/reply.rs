//! The reply of a turn as one text, put together from what streamed.

use super::turn::AcpEvent;

/// The text a turn's reply is saved as: words split by a tool call become separate paragraphs.
#[derive(Debug, Default)]
pub struct Reply {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn words_on_either_side_of_a_tool_are_separate_paragraphs() {
        let mut reply = Reply::default();
        reply.hear(&AcpEvent::Text("Step 1 is done.".into()));
        reply.hear(&AcpEvent::ToolStart {
            id: "t".into(),
            name: "bash".into(),
            args: json!({}),
        });
        reply.hear(&AcpEvent::Text("Step 2".into()));
        reply.hear(&AcpEvent::Text(" is next.".into()));
        assert_eq!(reply.text, "Step 1 is done.\n\nStep 2 is next.");
    }
}
