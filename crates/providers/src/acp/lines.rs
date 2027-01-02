//! Reading what an agent writes, a line at a time. A byte that is not UTF-8 (a Windows program writing in the old code
//! page) is replaced rather than taken for the end, and a line has a longest length, so that an agent gone wrong cannot
//! fill the memory.

use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// The longest line. A picture or a whole file travels in one, so it is large.
pub(super) const LONGEST: usize = 64 * 1024 * 1024;

/// The next line without its ending, or `None` at the end.
///
/// # Errors
/// The pipe failed, or the line is longer than `longest`: what follows cannot be trusted to start at a line.
pub(super) async fn next(
    reader: &mut (impl AsyncBufRead + Unpin + ?Sized),
    longest: usize,
) -> Result<Option<String>, String> {
    let mut line: Vec<u8> = Vec::new();
    loop {
        let read = reader.fill_buf().await.map_err(|e| e.to_string())?;
        if read.is_empty() {
            return Ok((!line.is_empty()).then(|| text(line)));
        }
        let end = read.iter().position(|byte| *byte == b'\n');
        let taken = end.unwrap_or(read.len());
        if line.len() + taken > longest {
            return Err(format!("it wrote a line longer than {} MB", longest >> 20));
        }
        line.extend_from_slice(&read[..taken]);
        let used = end.map_or(taken, |at| at + 1);
        reader.consume(used);
        if end.is_some() {
            return Ok(Some(text(line)));
        }
    }
}

fn text(mut line: Vec<u8>) -> String {
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8(line).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use tokio::io::BufReader;

    use super::next;

    #[tokio::test]
    async fn a_bad_byte_is_not_the_end_and_a_line_split_over_reads_is_one() {
        let mut from = BufReader::with_capacity(4, &b"first line\r\ncaf\xe9 au lait\n\nlast"[..]);
        let mut got = Vec::new();
        while let Some(line) = next(&mut from, 100).await.unwrap() {
            got.push(line);
        }
        assert_eq!(got, ["first line", "caf\u{fffd} au lait", "", "last"]);
    }

    #[tokio::test]
    async fn a_line_that_does_not_end_is_refused_at_the_limit() {
        let endless = vec![b'x'; 10_000];
        let mut from = BufReader::new(&endless[..]);
        assert!(next(&mut from, 1_000).await.is_err());
    }
}
