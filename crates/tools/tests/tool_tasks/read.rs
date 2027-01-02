//! `read`: line numbers, windows, big files, binary and non-UTF-8 files, CRLF, unicode paths.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "read";
        read_small_text_numbered,
        read_offset_limit_window,
        read_limit_says_total,
        read_offset_zero,
        read_offset_past_end,
        read_20000_lines_whole_or_says,
        read_capped_result_handle_recovers,
        read_over_8mb_window_says_where_to_continue,
        read_very_long_line,
        read_binary_file_not_raw,
        read_non_utf8_not_silently_lossy,
        read_crlf_lines_not_doubled,
        read_no_trailing_newline_keeps_last_line,
        read_unicode_path,
        read_unicode_content_intact,
        read_missing_file_errors,
        read_directory_is_not_silent,
        read_empty_file_says_empty,
        read_paths_with_line_ranges,
        read_paths_over_30,
    ]
}

fn read_small_text_numbered(c: &Ctx) -> Verdict {
    c.put("a.txt", "alpha\nbeta\ngamma\n")?;
    let r = c.read("a.txt");
    r.must_work()?;
    for w in ["alpha", "beta", "gamma"] {
        r.must_have(w)?;
    }
    ensure(
        r.has("3"),
        format!("no total line count (3) in {}", r.brief()),
    )
}

fn read_offset_limit_window(c: &Ctx) -> Verdict {
    c.put("n.txt", numbered(100))?;
    let r = c.call("read", json!({"path": "n.txt", "offset": 50, "limit": 5}));
    r.must_work()?;
    for i in 50..55 {
        r.must_have(&format!("line {i}\n"))?;
    }
    // Both edges: the line before the window and the first line after it.
    ensure(
        !r.has("line 49\n") && !r.has("line 55\n"),
        format!("window leaks: {}", r.brief()),
    )
}

fn read_limit_says_total(c: &Ctx) -> Verdict {
    c.put("n.txt", numbered(100))?;
    let r = c.call("read", json!({"path": "n.txt", "limit": 10}));
    ensure(
        r.has("line 100\n") || r.has("100 lines total") || r.says_cut(),
        format!("cut without total or notice: {}", r.brief()),
    )
}

fn read_offset_zero(c: &Ctx) -> Verdict {
    c.put("n.txt", numbered(5))?;
    let r = c.call("read", json!({"path": "n.txt", "offset": 0}));
    ensure(
        r.is_error || r.has("line 1\n"),
        format!("offset 0 lost line 1: {}", r.brief()),
    )
}

fn read_offset_past_end(c: &Ctx) -> Verdict {
    c.put("n.txt", numbered(10))?;
    let r = c.call("read", json!({"path": "n.txt", "offset": 999}));
    let low = r.text.to_lowercase();
    let says = ["end", "beyond", "past", "only", "out of", "range", "10"]
        .iter()
        .any(|w| low.contains(w));
    ensure(
        r.is_error || says,
        format!("past the end said nothing: {}", r.brief()),
    )
}

fn read_20000_lines_whole_or_says(c: &Ctx) -> Verdict {
    c.put("big.txt", numbered(20_000))?;
    let r = c.read("big.txt");
    r.whole_or_says(r.has("line 20000"), "20000-line read")?;
    // Lines shown must be the file's own, in order.
    r.must_have("line 1\n")
}

fn read_capped_result_handle_recovers(c: &Ctx) -> Verdict {
    c.put("big.txt", numbered(60_000))?;
    let r = c.read("big.txt");
    r.whole_or_says(r.has("line 60000"), "60000-line read")?;
    let Some(at) = r.text.find("tool result ") else {
        return Ok(());
    };
    let id: String = r.text[at + 12..]
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    let back = c.call(
        "read_tool_result",
        json!({"id": id, "pattern": "^line 59999$"}),
    );
    back.must_work()?;
    back.must_have("line 59999")
}

fn read_over_8mb_window_says_where_to_continue(c: &Ctx) -> Verdict {
    let line = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n";
    c.put("huge.txt", line.repeat(9 * 1024 * 1024 / line.len() + 1))?;
    let r = c.read("huge.txt");
    r.must_work()?;
    ensure(
        r.says_cut() && r.has("offset"),
        format!("no continue note: {}", r.brief()),
    )
}

fn read_very_long_line(c: &Ctx) -> Verdict {
    c.put("long.txt", format!("{}END\nnext\n", "x".repeat(300_000)))?;
    let r = c.read("long.txt");
    r.whole_or_says(r.has("END") && r.has("next"), "300 KB line")
}

fn read_binary_file_not_raw(c: &Ctx) -> Verdict {
    let mut b = vec![0u8, 1, 2, 0xff, 0xfe, 0, 0, 7];
    b.extend((0..2000u32).map(|i| (i % 251) as u8));
    c.put("blob.bin", &b)?;
    let r = c.read("blob.bin");
    r.must_work()?;
    ensure(
        !r.has('\0'.to_string().as_str()),
        "NUL bytes passed through as text",
    )?;
    ensure(
        r.has(&b.len().to_string()),
        format!("size {} not given: {}", b.len(), r.brief()),
    )
}

fn read_non_utf8_not_silently_lossy(c: &Ctx) -> Verdict {
    c.put("latin.txt", b"caf\xe9 au lait\nsecond\n")?;
    let r = c.read("latin.txt");
    let told_binary = r.has("Binary") && r.has("e9");
    if told_binary {
        return Ok(());
    }
    r.must_have("caf")?;
    r.must_have("second")?;
    let lossy = r.has('\u{fffd}'.to_string().as_str());
    let low = r.text.to_lowercase();
    let told = ["utf", "encod", "invalid", "binary", "hex", "lossy", "latin"]
        .iter()
        .any(|w| low.contains(w));
    ensure(
        !lossy || told,
        format!("bytes replaced with U+FFFD without a word: {}", r.brief()),
    )
}

fn read_crlf_lines_not_doubled(c: &Ctx) -> Verdict {
    c.put("w.txt", "one\r\ntwo\r\n")?;
    let r = c.read("w.txt");
    r.must_have("one")?;
    r.must_have("two")?;
    // Two lines, not four or three: no numbered third line, no stray lone CR pieces.
    let numbered_lines = r
        .text
        .lines()
        .filter(|l| l.trim_start().starts_with(|ch: char| ch.is_ascii_digit()))
        .count();
    ensure(
        numbered_lines == 2,
        format!(
            "{numbered_lines} numbered lines for a 2-line file: {}",
            r.brief()
        ),
    )
}

fn read_no_trailing_newline_keeps_last_line(c: &Ctx) -> Verdict {
    c.put("t.txt", "first\nlast-without-newline")?;
    let r = c.read("t.txt");
    r.must_have("last-without-newline")
}

fn read_unicode_path(c: &Ctx) -> Verdict {
    c.put("données/日本語 ファイル.txt", "contenu ✓\n")?;
    let r = c.read("données/日本語 ファイル.txt");
    r.must_work()?;
    r.must_have("contenu ✓")
}

fn read_unicode_content_intact(c: &Ctx) -> Verdict {
    c.put("u.txt", "naïve 😀\n日本語のテキスト\nÅngström\n")?;
    let r = c.call("read", json!({"path": "u.txt", "offset": 2, "limit": 1}));
    r.must_have("日本語のテキスト")?;
    r.must_lack("naïve")
}

fn read_missing_file_errors(c: &Ctx) -> Verdict {
    let r = c.read("nope/missing.txt");
    r.must_fail()?;
    r.must_have("missing.txt")
}

fn read_directory_is_not_silent(c: &Ctx) -> Verdict {
    c.put("d/x.txt", "x")?;
    let r = c.read("d");
    ensure(
        r.is_error || r.has("x.txt"),
        format!("a directory read gave {}", r.brief()),
    )
}

fn read_empty_file_says_empty(c: &Ctx) -> Verdict {
    c.put("e.txt", "")?;
    let r = c.read("e.txt");
    let low = r.text.to_lowercase();
    ensure(
        low.contains("empty") || low.contains("0 lines") || low.contains("0 bytes"),
        format!("an empty file reads as {}", r.brief()),
    )
}

fn read_paths_with_line_ranges(c: &Ctx) -> Verdict {
    c.economy();
    c.put("a.txt", numbered(10))?;
    c.put("b.txt", "bee\n")?;
    let r = c.call("read", json!({"paths": ["a.txt:2-3", "b.txt"]}));
    r.must_work()?;
    r.must_have("line 2\n")?;
    r.must_have("line 3\n")?;
    r.must_have("bee")?;
    ensure(
        !r.has("line 4\n") && !r.has("line 1\n"),
        format!("range leaks: {}", r.brief()),
    )
}

fn read_paths_over_30(c: &Ctx) -> Verdict {
    c.economy();
    let mut names = Vec::new();
    for i in 0..31 {
        c.put(&format!("f{i:02}.txt"), format!("content-of-{i:02}\n"))?;
        names.push(format!("f{i:02}.txt"));
    }
    let r = c.call("read", json!({"paths": names}));
    let all = (0..31).all(|i| r.has(&format!("content-of-{i:02}")));
    ensure(
        r.is_error || all || r.has("30") || r.says_cut(),
        format!("31 paths, some dropped silently: {}", r.brief()),
    )
}
