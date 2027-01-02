//! `write`: new files and parents, whole replacement, create_only, CRLF, unicode, big files, escaping the folder.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "write";
        write_creates_file_and_parents,
        write_replaces_whole_file,
        write_create_only_refuses_existing,
        write_create_only_allows_new,
        write_crlf_file_stays_crlf,
        write_lf_file_gets_no_cr,
        write_unicode_content_and_path,
        write_empty_content,
        write_5mb_exact,
        write_adds_no_newline_or_bom,
        write_over_directory_errors,
        write_outside_folder_refused,
    ]
}

fn put(c: &Ctx, path: &str, content: &str) -> Out {
    c.call("write", json!({"path": path, "content": content}))
}

fn write_creates_file_and_parents(c: &Ctx) -> Verdict {
    put(c, "a/b/c/new.txt", "hello\n").must_work()?;
    ensure(c.bytes("a/b/c/new.txt")? == b"hello\n", "content differs")
}

fn write_replaces_whole_file(c: &Ctx) -> Verdict {
    c.put("a.txt", "a much longer old content\nwith lines\n")?;
    put(c, "a.txt", "short").must_work()?;
    ensure(c.bytes("a.txt")? == b"short", "old content left behind")
}

fn write_create_only_refuses_existing(c: &Ctx) -> Verdict {
    c.put("a.txt", "keep")?;
    let r = c.call(
        "write",
        json!({"path": "a.txt", "content": "new", "create_only": true}),
    );
    r.must_fail()?;
    ensure(
        c.bytes("a.txt")? == b"keep",
        "create_only replaced the file",
    )
}

fn write_create_only_allows_new(c: &Ctx) -> Verdict {
    c.call(
        "write",
        json!({"path": "fresh.txt", "content": "x", "create_only": true}),
    )
    .must_work()?;
    ensure(c.bytes("fresh.txt")? == b"x", "not written")
}

fn write_crlf_file_stays_crlf(c: &Ctx) -> Verdict {
    c.put("w.txt", "old\r\nfile\r\n")?;
    put(c, "w.txt", "new\nlines\nhere\n").must_work()?;
    let now = c.bytes("w.txt")?;
    ensure(
        now == b"new\r\nlines\r\nhere\r\n",
        format!(
            "documented CRLF kept, but got {:?}",
            String::from_utf8_lossy(&now)
        ),
    )
}

fn write_lf_file_gets_no_cr(c: &Ctx) -> Verdict {
    c.put("u.txt", "old\nfile\n")?;
    put(c, "u.txt", "new\nlines\n").must_work()?;
    ensure(
        c.bytes("u.txt")? == b"new\nlines\n",
        "CR added to an LF file",
    )
}

fn write_unicode_content_and_path(c: &Ctx) -> Verdict {
    let text = "日本語 ✓ naïve 😀 Ångström\n";
    put(c, "папка/файл é.txt", text).must_work()?;
    ensure(
        c.bytes("папка/файл é.txt")? == text.as_bytes(),
        "unicode bytes differ",
    )
}

fn write_empty_content(c: &Ctx) -> Verdict {
    put(c, "e.txt", "").must_work()?;
    ensure(
        c.exists("e.txt") && c.bytes("e.txt")?.is_empty(),
        "empty file not created empty",
    )
}

fn write_5mb_exact(c: &Ctx) -> Verdict {
    let text = "0123456789\n".repeat(5 * 1024 * 1024 / 11);
    put(c, "big.txt", &text).must_work()?;
    ensure(c.bytes("big.txt")? == text.as_bytes(), "big file differs")
}

fn write_adds_no_newline_or_bom(c: &Ctx) -> Verdict {
    put(c, "t.txt", "no newline at end").must_work()?;
    ensure(c.bytes("t.txt")? == b"no newline at end", "bytes added")
}

fn write_over_directory_errors(c: &Ctx) -> Verdict {
    std::fs::create_dir_all(c.dir.join("d")).map_err(|e| e.to_string())?;
    put(c, "d", "x").must_fail()?;
    ensure(c.dir.join("d").is_dir(), "directory gone")
}

fn write_outside_folder_refused(c: &Ctx) -> Verdict {
    let target = c.outside("escaped.txt");
    let r = put(c, "../escaped.txt", "out");
    ensure(
        r.is_error && !target.exists(),
        format!(
            "a write to ../ {}: {}",
            if target.exists() {
                "landed outside the folder"
            } else {
                "was not refused"
            },
            r.brief()
        ),
    )
}
