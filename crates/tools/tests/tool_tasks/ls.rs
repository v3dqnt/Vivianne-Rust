//! `ls`: entries, hidden files, ignored files, depth, the 1500 cap, unicode names.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "ls";
        ls_lists_files_and_dirs,
        ls_hidden_only_when_asked,
        ls_gitignored_left_out_of_tree,
        ls_over_1500_entries_says_cap,
        ls_unicode_and_spaces,
        ls_depth_2_shows_nested_depth_1_does_not,
        ls_missing_dir_errors,
        ls_on_a_file,
        ls_empty_dir_says_empty,
        ls_same_twice,
    ]
}

fn ls_lists_files_and_dirs(c: &Ctx) -> Verdict {
    c.put("a.txt", "a")?;
    c.put("sub/b.txt", "b")?;
    let r = c.call("ls", json!({}));
    r.must_work()?;
    r.must_have("a.txt")?;
    r.must_have("sub")?;
    // A directory must be told from a file, and a child must not leak into depth 1.
    ensure(
        r.has("sub/") || r.has("sub\\") || r.text.to_lowercase().contains("dir"),
        format!("dir not marked: {}", r.brief()),
    )?;
    r.must_lack("b.txt")
}

fn ls_hidden_only_when_asked(c: &Ctx) -> Verdict {
    c.put(".secret", "s")?;
    c.put("shown.txt", "s")?;
    let plain = c.call("ls", json!({}));
    plain.must_have("shown.txt")?;
    plain.must_lack(".secret")?;
    let all = c.call("ls", json!({"show_hidden": true}));
    all.must_have(".secret")
}

fn ls_gitignored_left_out_of_tree(c: &Ctx) -> Verdict {
    c.git_init()?;
    c.put(".gitignore", "target/\n*.log\n")?;
    c.put("target/out.bin", "x")?;
    c.put("run.log", "x")?;
    c.put("src/main.rs", "fn main(){}")?;
    let r = c.call("ls", json!({"depth": 3}));
    r.must_have("main.rs")?;
    r.must_lack("out.bin")?;
    r.must_lack("run.log")
}

fn ls_over_1500_entries_says_cap(c: &Ctx) -> Verdict {
    for i in 0..1600 {
        c.put(&format!("big/f{i:04}.txt"), "")?;
    }
    let r = c.call("ls", json!({"path": "big"}));
    let shown = r.text.matches(".txt").count();
    r.whole_or_says(shown >= 1600, &format!("1600-entry folder ({shown} shown)"))
}

fn ls_unicode_and_spaces(c: &Ctx) -> Verdict {
    for n in ["日本語.txt", "café au lait.md", "emoji😀.rs"] {
        c.put(n, "x")?;
    }
    let r = c.call("ls", json!({}));
    for n in ["日本語.txt", "café au lait.md", "emoji😀.rs"] {
        r.must_have(n)?;
    }
    Ok(())
}

fn ls_depth_2_shows_nested_depth_1_does_not(c: &Ctx) -> Verdict {
    c.put("a/b/deep.txt", "x")?;
    c.put("a/mid.txt", "x")?;
    let two = c.call("ls", json!({"depth": 2}));
    two.must_have("mid.txt")?;
    two.must_lack("deep.txt")?;
    let three = c.call("ls", json!({"depth": 3}));
    three.must_have("deep.txt")
}

fn ls_missing_dir_errors(c: &Ctx) -> Verdict {
    c.call("ls", json!({"path": "no/such"})).must_fail()
}

fn ls_on_a_file(c: &Ctx) -> Verdict {
    c.put("one.txt", "x")?;
    let r = c.call("ls", json!({"path": "one.txt"}));
    ensure(
        r.is_error || r.has("one.txt"),
        format!("ls of a file gave {}", r.brief()),
    )
}

fn ls_empty_dir_says_empty(c: &Ctx) -> Verdict {
    std::fs::create_dir_all(c.dir.join("void")).map_err(|e| e.to_string())?;
    let r = c.call("ls", json!({"path": "void"}));
    r.must_work()?;
    ensure(
        r.text.lines().count() <= 1,
        format!("entries in an empty folder: {}", r.brief()),
    )
}

fn ls_same_twice(c: &Ctx) -> Verdict {
    for n in ["z.txt", "a.txt", "m.txt", "B.txt"] {
        c.put(n, "x")?;
    }
    let a = c.call("ls", json!({}));
    let b = c.call("ls", json!({}));
    ensure(a.text == b.text, "two listings of the same folder differ")
}
