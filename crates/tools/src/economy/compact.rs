//! What a finished command printed, cut to what the model needs.
//!
//! A pass is one line (a short output is left whole: there is nothing to save). A failure keeps the lines around each
//! error, the first few and the last ones, and folds the rest; whatever is still over the budget is cut from the middle,
//! keeping more of the end, where a build or test run says what went wrong.

use super::budget::clip;
use std::fmt::Write as _;

/// A passing output at or under this many bytes is returned as it is.
const WHOLE_BYTES: usize = 300;
/// The line that says how a passing run ended is cut to this.
const SUMMARY_CHARS: usize = 200;
const BEFORE: usize = 1;
const AFTER: usize = 3;
const FIRST_LINES: usize = 3;
const LAST_LINES: usize = 15;
/// With no error line to go by, the end alone is kept: this many lines.
const LAST_LINES_UNMARKED: usize = 40;

const MARKERS: [&str; 9] = [
    "error",
    "failed",
    "fail:",
    "panicked",
    "traceback",
    "exception",
    "assertion",
    "fatal",
    "✗",
];

/// Whether a line reports a problem. "0 errors" and "0 failed" are good news and do not count.
fn is_error_line(line: &str) -> bool {
    let low = line.to_lowercase();
    let low = low
        .replace("0 errors", "")
        .replace("0 failed", "")
        .replace("no errors", "")
        .replace("error_count: 0", "");
    MARKERS.iter().any(|m| low.contains(m))
}

/// `body`, the output of a command that `ok` says passed or failed, in at most about `budget` bytes.
#[must_use]
pub fn compact(body: &str, ok: bool, budget: usize) -> String {
    let body = body.trim_end();
    if body.is_empty() {
        return if ok { "ok" } else { "no output" }.to_owned();
    }
    if ok {
        return passed(body);
    }
    failed(body, budget)
}

fn passed(body: &str) -> String {
    if body.len() <= WHOLE_BYTES {
        return body.to_owned();
    }
    let lines: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
    let last = lines.last().map_or("", |l| l.trim());
    let warnings = lines
        .iter()
        .filter(|l| l.to_lowercase().contains("warning"))
        .count();
    let extra = if warnings > 0 {
        format!(", {warnings} warning lines")
    } else {
        String::new()
    };
    format!(
        "ok: {} ({} lines{extra})",
        clip(last, SUMMARY_CHARS),
        lines.len()
    )
}

fn failed(body: &str, budget: usize) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let mut keep = vec![false; lines.len()];
    let marked: Vec<usize> = (0..lines.len())
        .filter(|&i| is_error_line(lines[i]))
        .collect();
    for &i in &marked {
        for slot in keep
            .iter_mut()
            .take((i + AFTER + 1).min(lines.len()))
            .skip(i.saturating_sub(BEFORE))
        {
            *slot = true;
        }
    }
    let (first, last) = if marked.is_empty() {
        (0, LAST_LINES_UNMARKED)
    } else {
        (FIRST_LINES, LAST_LINES)
    };
    for slot in keep.iter_mut().take(first) {
        *slot = true;
    }
    for slot in keep.iter_mut().skip(lines.len().saturating_sub(last)) {
        *slot = true;
    }
    let mut out = String::new();
    let mut folded = 0usize;
    for (line, kept) in lines.iter().zip(&keep) {
        if *kept {
            if folded > 0 {
                let _ = writeln!(out, "[… {folded} lines folded]");
                folded = 0;
            }
            out.push_str(line);
            out.push('\n');
        } else {
            folded += 1;
        }
    }
    if folded > 0 {
        let _ = writeln!(out, "[… {folded} lines folded]");
    }
    fit(out.trim_end(), budget)
}

/// `text` in at most about `budget` bytes: 38% from the start and the rest from the end.
fn fit(text: &str, budget: usize) -> String {
    if text.len() <= budget {
        return text.to_owned();
    }
    let head_len = budget * 38 / 100;
    let tail_len = budget - head_len;
    let mut head_end = head_len;
    while head_end > 0 && !text.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = text.len() - tail_len;
    while tail_start < text.len() && !text.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    format!(
        "{}\n[… {} bytes folded; {} in all]\n{}",
        &text[..head_end],
        tail_start - head_end,
        text.len(),
        &text[tail_start..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_pass_is_left_whole_and_a_long_one_is_a_line() {
        assert_eq!(compact("3 passed", true, 1000), "3 passed");
        assert_eq!(compact("", true, 1000), "ok");
        let long = format!("{}\ntest result: ok. 90 passed", "compiling x\n".repeat(60));
        let one = compact(&long, true, 1000);
        assert!(
            one.starts_with("ok: test result: ok. 90 passed (61 lines"),
            "{one}"
        );
        assert!(!one.contains('\n'));
    }

    #[test]
    fn a_failure_keeps_the_error_with_its_neighbours_and_folds_the_rest() {
        let mut text = String::new();
        for i in 0..200 {
            let _ = writeln!(text, "noise line {i}");
            if i == 100 {
                text.push_str("error[E0308]: mismatched types\n --> src/a.rs:5:9\n  |\n");
            }
        }
        let out = compact(&text, false, 4000);
        assert!(out.contains("mismatched types") && out.contains("src/a.rs:5:9"));
        assert!(out.contains("lines folded"));
        assert!(
            out.contains("noise line 100")
                && !out.contains("noise line 98")
                && !out.contains("noise line 50")
        );
        assert!(out.contains("noise line 199"));
        assert!(
            out.len() < text.len() / 3,
            "{} vs {}",
            out.len(),
            text.len()
        );
    }

    #[test]
    fn zero_errors_is_not_an_error() {
        assert!(!is_error_line("build finished: 0 errors, 2 warnings"));
        assert!(is_error_line("thread 'x' panicked at src/lib.rs:3"));
    }

    #[test]
    fn what_is_still_over_the_budget_is_cut_from_the_middle() {
        let text = (0..400)
            .map(|i| format!("error: number {i} went wrong badly"))
            .collect::<Vec<_>>()
            .join("\n");
        let out = compact(&text, false, 800);
        assert!(out.len() < 1000, "{}", out.len());
        assert!(out.contains("bytes folded") && out.contains("number 399"));
    }

    #[test]
    fn a_failure_with_no_error_word_keeps_the_end() {
        let text = (0..100)
            .map(|i| format!("row {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let out = compact(&text, false, 4000);
        assert!(
            out.contains("row 99") && out.contains("lines folded") && !out.contains("row 30\n")
        );
    }
}
