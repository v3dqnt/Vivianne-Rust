//! `grep`: line numbers, context, counts, the 100-line and 4000-file caps, ignored, binary and non-UTF-8 files.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "grep";
        grep_file_line_text,
        grep_ignore_case,
        grep_context_uses_dash,
        grep_count_only,
        grep_over_100_lines_says_cut,
        grep_over_4000_files_says_partial,
        grep_gitignored_files_skipped,
        grep_binary_file_not_silent,
        grep_non_utf8_file_still_searched,
        grep_crlf_no_stray_cr,
        grep_unicode_path_and_pattern,
        grep_invalid_regex_errors,
        grep_glob_name_and_path,
        grep_no_match_says_so,
        grep_single_file_path,
        grep_long_line_bounded,
        grep_path_feeds_read,
        grep_word_boundary_regex,
    ]
}

fn grep_file_line_text(c: &Ctx) -> Verdict {
    c.put("src/a.txt", "one\ntwo needle\nthree\nneedle again\n")?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    r.must_work()?;
    ensure(
        r.text.lines().any(|l| l.contains("a.txt:2:two needle")),
        format!("no a.txt:2:… line in {}", r.brief()),
    )?;
    ensure(
        r.text.lines().any(|l| l.contains("a.txt:4:needle again")),
        format!("no a.txt:4:… line in {}", r.brief()),
    )?;
    r.must_lack("three")
}

fn grep_ignore_case(c: &Ctx) -> Verdict {
    c.put("a.txt", "Hello\nhello\nHELLO\nhelp\n")?;
    let off = c.call("grep", json!({"pattern": "hello"}));
    ensure(
        off.text.matches("ello").count() == 1,
        format!("case-sensitive run matched wrongly: {}", off.brief()),
    )?;
    let on = c.call("grep", json!({"pattern": "hello", "ignore_case": true}));
    ensure(
        on.text.to_lowercase().matches("hello").count() == 3,
        format!("ignore_case missed some: {}", on.brief()),
    )?;
    on.must_lack("help")
}

fn grep_context_uses_dash(c: &Ctx) -> Verdict {
    c.put("a.txt", "b1\nb2\nHIT\na1\na2\nfar\n")?;
    let r = c.call("grep", json!({"pattern": "HIT", "context": 1}));
    ensure(
        r.has("a.txt:3:HIT"),
        format!("match line wrong: {}", r.brief()),
    )?;
    ensure(
        r.has("a.txt-2-b2") && r.has("a.txt-4-a1"),
        format!("context lines wrong: {}", r.brief()),
    )?;
    ensure(!r.has("b1") && !r.has("a2"), "context wider than asked")
}

fn grep_count_only(c: &Ctx) -> Verdict {
    c.put("a.txt", "x\nx\nx\ny\n")?;
    c.put("b.txt", "x\ny\n")?;
    let r = c.call("grep", json!({"pattern": "x", "count_only": true}));
    ensure(
        r.text
            .lines()
            .any(|l| l.contains("a.txt") && l.contains('3')),
        format!("a.txt count 3 missing: {}", r.brief()),
    )?;
    ensure(
        r.text
            .lines()
            .any(|l| l.contains("b.txt") && l.contains('1')),
        format!("b.txt count 1 missing: {}", r.brief()),
    )
}

fn grep_over_100_lines_says_cut(c: &Ctx) -> Verdict {
    c.put("m.txt", "hit\n".repeat(250))?;
    let r = c.call("grep", json!({"pattern": "hit"}));
    let shown = r.text.lines().filter(|l| l.contains("m.txt:")).count();
    ensure(
        shown <= 100,
        format!("{shown} lines, over the documented 100"),
    )?;
    r.whole_or_says(shown >= 250, "250 matches")
}

fn grep_over_4000_files_says_partial(c: &Ctx) -> Verdict {
    for i in 0..4100 {
        c.put(
            &format!("d{}/f{i}.txt", i % 20),
            if i % 2050 == 7 { "needle\n" } else { "none\n" },
        )?;
    }
    let r = c.call("grep", json!({"pattern": "needle"}));
    let found = r.text.lines().filter(|l| l.contains(":1:needle")).count();
    r.whole_or_says(
        found == 2,
        &format!("4100-file scan found {found} of 2 hits"),
    )
}

fn grep_gitignored_files_skipped(c: &Ctx) -> Verdict {
    c.git_init()?;
    c.put(".gitignore", "vendor/\n")?;
    c.put("vendor/x.txt", "needle\n")?;
    c.put("src/y.txt", "needle\n")?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    r.must_have("y.txt")?;
    r.must_lack("vendor")
}

fn grep_binary_file_not_silent(c: &Ctx) -> Verdict {
    let mut b = b"\0\0\x01needle\0\x02".to_vec();
    b.extend([0u8; 64]);
    c.put("blob.bin", &b)?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    let low = r.text.to_lowercase();
    ensure(
        low.contains("blob.bin") || low.contains("binary") || low.contains("skipped"),
        format!("binary match dropped without a word: {}", r.brief()),
    )
}

fn grep_non_utf8_file_still_searched(c: &Ctx) -> Verdict {
    c.put("latin.txt", b"caf\xe9\nthe needle is here\n")?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    let low = r.text.to_lowercase();
    ensure(
        r.has("latin.txt:2:")
            || low.contains("utf")
            || low.contains("skipped")
            || low.contains("encoding"),
        format!("non-UTF-8 file dropped without a word: {}", r.brief()),
    )
}

fn grep_crlf_no_stray_cr(c: &Ctx) -> Verdict {
    c.put("w.txt", "a\r\nneedle\r\nb\r\n")?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    r.must_have("w.txt:2:needle")?;
    r.must_lack("\r")
}

fn grep_unicode_path_and_pattern(c: &Ctx) -> Verdict {
    c.put("文档/ünï.txt", "первая\nвторая строка ✓\n")?;
    let r = c.call("grep", json!({"pattern": "строка ✓"}));
    r.must_have("ünï.txt:2:")?;
    r.must_have("вторая строка ✓")
}

fn grep_invalid_regex_errors(c: &Ctx) -> Verdict {
    c.put("a.txt", "x(\n")?;
    let r = c.call("grep", json!({"pattern": "x("}));
    r.must_fail()?;
    ensure(
        r.text.to_lowercase().contains("regex")
            || r.text.to_lowercase().contains("pattern")
            || r.text.to_lowercase().contains("parse"),
        format!("error does not say why: {}", r.brief()),
    )
}

fn grep_glob_name_and_path(c: &Ctx) -> Verdict {
    c.put("src/a.rs", "needle\n")?;
    c.put("src/deep/b.rs", "needle\n")?;
    c.put("docs/c.md", "needle\n")?;
    c.put("top.rs", "needle\n")?;
    let name = c.call("grep", json!({"pattern": "needle", "glob": "*.rs"}));
    name.must_have("a.rs")?;
    name.must_have("b.rs")?;
    name.must_have("top.rs")?;
    name.must_lack("c.md")?;
    let path = c.call("grep", json!({"pattern": "needle", "glob": "src/**/*.rs"}));
    path.must_have("a.rs")?;
    path.must_have("b.rs")?;
    path.must_lack("top.rs")
}

fn grep_no_match_says_so(c: &Ctx) -> Verdict {
    c.put("a.txt", "nothing\n")?;
    let r = c.call("grep", json!({"pattern": "absent-token"}));
    ensure(
        !r.text.trim().is_empty(),
        "an empty result for no match: cannot tell from a failure",
    )
}

fn grep_single_file_path(c: &Ctx) -> Verdict {
    c.put("a.txt", "needle\n")?;
    c.put("b.txt", "needle\n")?;
    let r = c.call("grep", json!({"pattern": "needle", "path": "b.txt"}));
    r.must_have("b.txt")?;
    r.must_lack("a.txt")
}

fn grep_long_line_bounded(c: &Ctx) -> Verdict {
    c.put(
        "l.txt",
        format!("{}needle{}\n", "a".repeat(200_000), "b".repeat(200_000)),
    )?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    r.must_have("l.txt")?;
    ensure(
        r.text.len() < 60_000 || r.says_cut(),
        format!(
            "a 400 KB match line came back whole ({} chars)",
            r.text.len()
        ),
    )
}

fn grep_path_feeds_read(c: &Ctx) -> Verdict {
    c.put("pkg/inner dir/x.txt", "l1\nneedle\n")?;
    let r = c.call("grep", json!({"pattern": "needle"}));
    let line = r
        .text
        .lines()
        .find(|l| l.contains("needle"))
        .unwrap_or_default()
        .to_owned();
    let path = line.split(":2:").next().unwrap_or_default().to_owned();
    let back = c.read(&path);
    back.must_work()?;
    back.must_have("needle")
}

fn grep_word_boundary_regex(c: &Ctx) -> Verdict {
    c.put("a.rs", "fn main() {}\nlet fnord = 1;\npub fn helper() {}\n")?;
    let r = c.call("grep", json!({"pattern": "\\bfn\\s+\\w+"}));
    r.must_have("a.rs:1:")?;
    r.must_have("a.rs:3:")?;
    r.must_lack("fnord")
}
