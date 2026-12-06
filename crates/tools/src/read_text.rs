//! Reading the lines of a text file without holding the whole file: `read` asks for a window of lines, and a file of
//! hundreds of megabytes costs the window, not the file. The file is still scanned to its end so the line count is true.

use std::io::{BufRead, BufReader};
use std::path::Path;

/// What a scan found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Scan {
    /// The kept lines (no line ending), and how many lines the whole file has.
    Text { lines: Vec<String>, total: usize },
    /// Not text: a zero byte near the start, or bytes that are not UTF-8.
    Binary,
}

/// How far into a file a zero byte is looked for.
const SNIFF_BYTES: usize = 8192;

/// The lines from `start` (zero-based) up to `end` (not including it; `None` for the rest), at most `keep` of them.
pub(crate) fn scan(
    path: &Path,
    start: usize,
    end: Option<usize>,
    keep: usize,
) -> std::io::Result<Scan> {
    let mut reader = BufReader::with_capacity(64 * 1024, std::fs::File::open(path)?);
    if reader.fill_buf()?.iter().take(SNIFF_BYTES).any(|b| *b == 0) {
        return Ok(Scan::Binary);
    }
    let end = end.unwrap_or(usize::MAX);
    let (mut lines, mut total, mut buf) = (Vec::new(), 0usize, Vec::new());
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let Ok(text) = std::str::from_utf8(&buf) else {
            return Ok(Scan::Binary);
        };
        if total >= start && total < end && lines.len() < keep {
            lines.push(text.trim_end_matches(['\n', '\r']).to_owned());
        }
        total += 1;
    }
    Ok(Scan::Text { lines, total })
}

#[cfg(test)]
#[allow(clippy::format_push_string, clippy::format_collect)] // test text built the plain way
mod tests {
    use super::*;

    fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("viv-scan-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn a_window_of_lines_is_kept_and_every_line_is_counted() {
        let text: String = (1..=1000).map(|n| format!("line {n}\r\n")).collect();
        let path = file("window", text.as_bytes());
        let Scan::Text { lines, total } = scan(&path, 10, Some(13), 100).unwrap() else {
            panic!("text")
        };
        assert_eq!(
            (lines.as_slice(), total),
            (
                &[
                    "line 11".to_owned(),
                    "line 12".to_owned(),
                    "line 13".to_owned()
                ][..],
                1000
            )
        );
        let Scan::Text { lines, total } = scan(&path, 0, None, 5).unwrap() else {
            panic!("text")
        };
        assert_eq!((lines.len(), total, lines[4].as_str()), (5, 1000, "line 5"));
        let Scan::Text { lines, total } = scan(&path, 5000, None, 5).unwrap() else {
            panic!("text")
        };
        assert_eq!((lines.len(), total), (0, 1000));
        // The last line needs no line ending.
        let path2 = file("end", b"a\nb");
        assert_eq!(
            scan(&path2, 0, None, 9).unwrap(),
            Scan::Text {
                lines: vec!["a".to_owned(), "b".to_owned()],
                total: 2
            }
        );
        let _ = (std::fs::remove_file(path), std::fs::remove_file(path2));
    }

    #[tokio::test]
    async fn read_gives_a_window_of_a_big_file_and_the_true_line_count() {
        use crate::builtin::{ReadTool, Tool};
        let dir = std::env::temp_dir().join(format!("viv-big-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut text = String::new();
        let mut n = 0usize;
        while text.len() < 9 * 1024 * 1024 {
            n += 1;
            text.push_str(&format!(
                "entry {n}
"
            ));
        }
        std::fs::write(dir.join("big.log"), &text).unwrap();
        std::fs::write(
            dir.join("small.txt"),
            "a
b
",
        )
        .unwrap();
        let tool = ReadTool::new(dir.display().to_string());
        let first = tool
            .execute(&serde_json::json!({"path": "big.log"}), "")
            .await;
        assert!(
            !first.is_error
                && first.content.contains(
                    "     1	entry 1
"
                ),
            "{}",
            &first.content[..200.min(first.content.len())]
        );
        let note = format!("[{n} lines in all; showing 1 to 2000. Read on with offset 2001.]");
        assert!(
            first.content.contains(&note),
            "{}",
            &first.content[first.content.len().saturating_sub(200)..]
        );
        assert!(first.content.len() < 200_000, "only a window comes back");
        let mid = tool
            .execute(
                &serde_json::json!({"path": "big.log", "offset": 5000, "limit": 3}),
                "",
            )
            .await;
        assert!(
            mid.content.contains("  5000	entry 5000")
                && mid.content.contains("  5002	entry 5002")
                && !mid.content.contains("5003"),
            "{}",
            mid.content
        );
        let small = tool
            .execute(&serde_json::json!({"path": "small.txt"}), "")
            .await;
        assert!(
            small.content.ends_with("[2 lines total]"),
            "{}",
            small.content
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_text_is_noticed_early_or_late() {
        let nul = file("nul", b"abc\0def\n");
        assert_eq!(scan(&nul, 0, None, 9).unwrap(), Scan::Binary);
        let mut late = b"fine\n".repeat(10);
        late.extend_from_slice(&[0xff, 0xfe, b'\n']);
        let bad = file("late", &late);
        assert_eq!(scan(&bad, 0, None, 9).unwrap(), Scan::Binary);
        let _ = (std::fs::remove_file(nul), std::fs::remove_file(bad));
    }
}
