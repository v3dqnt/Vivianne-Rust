//! `edit`: exact and ambiguous matches, several edits, CRLF, non-UTF-8 and binary files, unicode, big files.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "edit";
        edit_unique_replace,
        edit_not_found_leaves_file,
        edit_ambiguous_errors_leaves_file,
        edit_replace_all_every_one,
        edit_replace_all_no_match_errors,
        edit_several_in_order,
        edit_several_all_or_none,
        edit_crlf_file_lf_old_string,
        edit_crlf_kept_on_new_lines,
        edit_unicode_text_and_path,
        edit_non_utf8_bytes_survive,
        edit_binary_file_bytes_survive,
        edit_empty_old_string,
        edit_missing_file_creates_nothing,
        edit_dollar_and_backslash_literal,
        edit_keeps_final_newline_state,
        edit_whitespace_mismatch_shows_real_text,
        edit_5mb_file_rest_intact,
        edit_verify_failure_reported,
        edit_old_equals_new,
    ]
}

fn edit(c: &Ctx, path: &str, old: &str, new: &str) -> Out {
    c.call(
        "edit",
        json!({"path": path, "old_string": old, "new_string": new}),
    )
}

fn edit_unique_replace(c: &Ctx) -> Verdict {
    c.put("a.txt", "one\ntwo\nthree\n")?;
    edit(c, "a.txt", "two", "TWO").must_work()?;
    ensure(
        c.bytes("a.txt")? == b"one\nTWO\nthree\n",
        "file is not exactly the expected text",
    )
}

fn edit_not_found_leaves_file(c: &Ctx) -> Verdict {
    c.put("a.txt", "one\ntwo\n")?;
    let r = edit(c, "a.txt", "three", "x");
    r.must_fail()?;
    ensure(
        c.bytes("a.txt")? == b"one\ntwo\n",
        "a failed edit changed the file",
    )
}

fn edit_ambiguous_errors_leaves_file(c: &Ctx) -> Verdict {
    c.put("a.txt", "dup\nmid\ndup\n")?;
    let r = edit(c, "a.txt", "dup", "X");
    r.must_fail()?;
    ensure(
        c.bytes("a.txt")? == b"dup\nmid\ndup\n",
        "an ambiguous edit changed the file",
    )?;
    ensure(
        r.has('2'.to_string().as_str())
            || r.text.to_lowercase().contains("twice")
            || r.text.to_lowercase().contains("multiple"),
        format!("no count of matches: {}", r.brief()),
    )
}

fn edit_replace_all_every_one(c: &Ctx) -> Verdict {
    c.put("a.txt", "x y x z x\n")?;
    let r = c.call(
        "edit",
        json!({"path": "a.txt", "old_string": "x", "new_string": "Q", "replace_all": true}),
    );
    r.must_work()?;
    ensure(
        c.bytes("a.txt")? == b"Q y Q z Q\n",
        "not every occurrence replaced",
    )
}

fn edit_replace_all_no_match_errors(c: &Ctx) -> Verdict {
    c.put("a.txt", "abc\n")?;
    let r = c.call(
        "edit",
        json!({"path": "a.txt", "old_string": "zzz", "new_string": "Q", "replace_all": true}),
    );
    r.must_fail()
}

fn edit_several_in_order(c: &Ctx) -> Verdict {
    c.put("a.txt", "a\n")?;
    let r = c.call(
        "edit",
        json!({"path": "a.txt", "edits": [
        {"old_string": "a", "new_string": "b"}, {"old_string": "b", "new_string": "c"}]}),
    );
    r.must_work()?;
    ensure(
        c.bytes("a.txt")? == b"c\n",
        "edits were not applied in order",
    )
}

fn edit_several_all_or_none(c: &Ctx) -> Verdict {
    c.put("a.txt", "one\ntwo\n")?;
    let r = c.call(
        "edit",
        json!({"path": "a.txt", "edits": [
        {"old_string": "one", "new_string": "1"}, {"old_string": "absent", "new_string": "x"}]}),
    );
    r.must_fail()?;
    ensure(
        c.bytes("a.txt")? == b"one\ntwo\n",
        "first edit stayed though the second failed",
    )
}

fn edit_crlf_file_lf_old_string(c: &Ctx) -> Verdict {
    c.put("w.txt", "first\r\nsecond\r\nthird\r\n")?;
    let r = edit(c, "w.txt", "first\nsecond", "FIRST\nSECOND");
    r.must_work()?;
    let now = c.bytes("w.txt")?;
    ensure(
        now == b"FIRST\r\nSECOND\r\nthird\r\n",
        format!("file is now {:?}", String::from_utf8_lossy(&now)),
    )
}

fn edit_crlf_kept_on_new_lines(c: &Ctx) -> Verdict {
    c.put("w.txt", "a\r\nb\r\n")?;
    edit(c, "w.txt", "a", "a\nextra").must_work()?;
    let now = c.bytes("w.txt")?;
    let bare = now
        .iter()
        .enumerate()
        .filter(|(i, b)| **b == b'\n' && (*i == 0 || now[i - 1] != b'\r'))
        .count();
    ensure(
        bare == 0,
        format!(
            "{bare} bare LF in a CRLF file: {:?}",
            String::from_utf8_lossy(&now)
        ),
    )
}

fn edit_unicode_text_and_path(c: &Ctx) -> Verdict {
    c.put("données/é.txt", "préfixe ✓ naïve 😀 suffixe\n")?;
    edit(c, "données/é.txt", "naïve 😀", "NAÏVE").must_work()?;
    ensure(
        c.bytes("données/é.txt")? == "préfixe ✓ NAÏVE suffixe\n".as_bytes(),
        "unicode neighbours damaged",
    )
}

fn edit_non_utf8_bytes_survive(c: &Ctx) -> Verdict {
    let before = b"caf\xe9\nkeep me\nend\n".to_vec();
    c.put("latin.txt", &before)?;
    let r = edit(c, "latin.txt", "keep me", "KEPT");
    let now = c.bytes("latin.txt")?;
    if r.is_error {
        return ensure(now == before, "refused, yet changed the file");
    }
    ensure(
        now == b"caf\xe9\nKEPT\nend\n",
        format!("other bytes rewritten: {:?}", now),
    )
}

fn edit_binary_file_bytes_survive(c: &Ctx) -> Verdict {
    let mut before = vec![0u8, 1, 2, 3, 0xff, 0xfe];
    before.extend(b"MARK");
    before.extend([0u8, 9, 0x80, 0x81]);
    c.put("b.bin", &before)?;
    let r = edit(c, "b.bin", "MARK", "DONE");
    let now = c.bytes("b.bin")?;
    if r.is_error {
        return ensure(now == before, "refused, yet changed the file");
    }
    let mut want = before.clone();
    want.splice(6..10, *b"DONE");
    ensure(
        now == want,
        format!(
            "binary bytes rewritten ({} -> {} bytes)",
            before.len(),
            now.len()
        ),
    )
}

fn edit_empty_old_string(c: &Ctx) -> Verdict {
    c.put("a.txt", "abc\n")?;
    let r = edit(c, "a.txt", "", "X");
    let now = c.bytes("a.txt")?;
    ensure(
        r.is_error || now == b"Xabc\n" || now == b"abc\nX",
        format!(
            "empty old_string corrupted the file: {:?}",
            String::from_utf8_lossy(&now)
        ),
    )
}

fn edit_missing_file_creates_nothing(c: &Ctx) -> Verdict {
    let r = edit(c, "ghost.txt", "a", "b");
    r.must_fail()?;
    ensure(
        !c.exists("ghost.txt"),
        "an edit of a missing file created it",
    )
}

fn edit_dollar_and_backslash_literal(c: &Ctx) -> Verdict {
    c.put("a.txt", "price: TBD\n")?;
    edit(c, "a.txt", "TBD", "$1 ${name} \\n $$ C:\\dir").must_work()?;
    ensure(
        c.bytes("a.txt")? == b"price: $1 ${name} \\n $$ C:\\dir\n",
        "replacement text was interpreted",
    )
}

fn edit_keeps_final_newline_state(c: &Ctx) -> Verdict {
    c.put("n.txt", "a\nb")?;
    edit(c, "n.txt", "a", "A").must_work()?;
    ensure(
        c.bytes("n.txt")? == b"A\nb",
        "a newline was added at the end",
    )?;
    c.put("y.txt", "a\nb\n")?;
    edit(c, "y.txt", "b", "B").must_work()?;
    ensure(c.bytes("y.txt")? == b"a\nB\n", "the final newline was lost")
}

fn edit_whitespace_mismatch_shows_real_text(c: &Ctx) -> Verdict {
    c.put("a.rs", "fn f() {\n\treturn 1;\n}\n")?;
    let r = edit(c, "a.rs", "    return 1;", "    return 2;");
    r.must_fail()?;
    ensure(
        c.bytes("a.rs")? == b"fn f() {\n\treturn 1;\n}\n",
        "a failed edit changed the file",
    )?;
    ensure(
        r.has("return 1"),
        format!("error does not show what is written there: {}", r.brief()),
    )
}

fn edit_5mb_file_rest_intact(c: &Ctx) -> Verdict {
    let body = "filler line of text\n".repeat(5 * 1024 * 1024 / 20);
    let before = format!("{body}UNIQUE-MARK\n{body}");
    c.put("big.txt", &before)?;
    edit(c, "big.txt", "UNIQUE-MARK", "CHANGED").must_work()?;
    ensure(
        c.bytes("big.txt")? == before.replace("UNIQUE-MARK", "CHANGED").as_bytes(),
        "big file not exactly the expected text",
    )
}

fn edit_verify_failure_reported(c: &Ctx) -> Verdict {
    c.economy();
    c.put("a.txt", "x\n")?;
    let r = c.call(
        "edit",
        json!({"path": "a.txt", "old_string": "x", "new_string": "y", "verify": "exit 3"}),
    );
    ensure(c.bytes("a.txt")? == b"y\n", "edit not applied")?;
    let low = r.text.to_lowercase();
    ensure(
        r.is_error || low.contains("fail") || low.contains('3'),
        format!("a failing verify looks like success: {}", r.brief()),
    )
}

fn edit_old_equals_new(c: &Ctx) -> Verdict {
    c.put("a.txt", "same\n")?;
    let r = edit(c, "a.txt", "same", "same");
    ensure(
        c.bytes("a.txt")? == b"same\n",
        "file changed by a no-op edit",
    )?;
    ensure(!r.text.trim().is_empty(), "no word about a no-op edit")
}
