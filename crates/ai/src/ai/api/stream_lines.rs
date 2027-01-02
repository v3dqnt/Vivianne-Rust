//! The lines of a streamed answer. A network packet can end in the middle of a line, and in the middle of a character:
//! decoding each packet by itself lost or garbled every one that did. Bytes are kept until their line is whole, and a
//! line break is never part of a longer character, so a whole line is always whole text.

/// Bytes read and not yet given out as lines.
#[derive(Debug, Default)]
pub struct StreamLines {
    bytes: Vec<u8>,
}

impl StreamLines {
    /// The lines that `packet` completes, without their endings. A line longer than any real one is given up on: what
    /// there is of it is dropped, so that an answer that never ends one cannot fill the memory.
    pub fn push(&mut self, packet: &[u8]) -> Vec<String> {
        const LONGEST: usize = 32 * 1024 * 1024;
        if self.bytes.len() + packet.len() > LONGEST {
            self.bytes.clear();
        }
        let searched = self.bytes.len();
        self.bytes.extend_from_slice(packet);
        // Only the new bytes can hold a line break: what was kept has none.
        let Some(last) = self.bytes[searched..].iter().rposition(|b| *b == b'\n') else {
            return Vec::new();
        };
        let whole: Vec<u8> = self.bytes.drain(..=searched + last).collect();
        whole[..whole.len() - 1]
            .split(|b| *b == b'\n')
            .map(text)
            .collect()
    }

    /// What is left when the answer ends without a line break.
    pub fn rest(&mut self) -> Option<String> {
        let left = std::mem::take(&mut self.bytes);
        (!left.is_empty()).then(|| text(&left))
    }
}

fn text(line: &[u8]) -> String {
    String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::StreamLines;

    #[test]
    fn text_split_anywhere_comes_back_whole() {
        let sent = "event: a\r\ndata: na\u{ef}ve \u{1f600} \u{65e5}\u{672c}\r\n\r\ndata: b\nlast";
        let want = [
            "event: a",
            "data: na\u{ef}ve \u{1f600} \u{65e5}\u{672c}",
            "",
            "data: b",
            "last",
        ];
        for size in 1..sent.len() {
            let mut lines = StreamLines::default();
            let mut got: Vec<String> = sent
                .as_bytes()
                .chunks(size)
                .flat_map(|p| lines.push(p))
                .collect();
            got.extend(lines.rest());
            assert_eq!(got, want, "in packets of {size}");
        }
    }
}
