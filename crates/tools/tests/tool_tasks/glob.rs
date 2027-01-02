//! `glob`: patterns, the 100-match cap, ignored files, unicode, paths that feed back into read.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "glob";
        glob_star_is_one_level_doublestar_recurses,
        glob_over_100_says_truncated,
        glob_no_match_says_so,
        glob_gitignored_excluded,
        glob_unicode_names,
        glob_question_mark,
        glob_path_argument,
        glob_braces_work_or_error,
        glob_result_feeds_read,
        glob_exactly_100_is_not_cut,
        glob_nested_dirs_prefix,
    ]
}

fn names(r: &Out) -> Vec<String> {
    r.text
        .lines()
        .map(|l| l.trim().replace('\\', "/"))
        .filter(|l| !l.is_empty())
        .collect()
}

fn glob_star_is_one_level_doublestar_recurses(c: &Ctx) -> Verdict {
    c.put("a.rs", "")?;
    c.put("src/b.rs", "")?;
    c.put("src/deep/c.rs", "")?;
    let top = c.call("glob", json!({"pattern": "*.rs"}));
    ensure(
        names(&top).iter().any(|n| n.ends_with("a.rs")),
        format!("a.rs missing: {}", top.brief()),
    )?;
    top.must_lack("b.rs")?;
    let all = c.call("glob", json!({"pattern": "**/*.rs"}));
    for n in ["a.rs", "b.rs", "c.rs"] {
        all.must_have(n)?;
    }
    Ok(())
}

fn glob_over_100_says_truncated(c: &Ctx) -> Verdict {
    for i in 0..150 {
        c.put(&format!("f/{i:03}.txt"), "")?;
    }
    let r = c.call("glob", json!({"pattern": "**/*.txt"}));
    let shown = r.text.matches(".txt").count();
    ensure(
        shown <= 100 + 1,
        format!("{shown} matches, over the documented 100"),
    )?;
    r.whole_or_says(shown >= 150, "150 matches")
}

fn glob_exactly_100_is_not_cut(c: &Ctx) -> Verdict {
    for i in 0..100 {
        c.put(&format!("g/{i:03}.txt"), "")?;
    }
    let r = c.call("glob", json!({"pattern": "g/*.txt"}));
    let shown = r.text.matches(".txt").count();
    ensure(
        shown == 100,
        format!("exactly 100 files, {shown} shown: {}", r.brief()),
    )?;
    ensure(
        !r.text.contains("Results truncated"),
        "called exactly 100 matches truncated",
    )
}

fn glob_no_match_says_so(c: &Ctx) -> Verdict {
    c.put("a.txt", "")?;
    let r = c.call("glob", json!({"pattern": "*.nothing"}));
    ensure(!r.text.trim().is_empty(), "an empty result for no match")
}

fn glob_gitignored_excluded(c: &Ctx) -> Verdict {
    c.git_init()?;
    c.put(".gitignore", "build/\n")?;
    c.put("build/o.js", "")?;
    c.put("src/i.js", "")?;
    let r = c.call("glob", json!({"pattern": "**/*.js"}));
    r.must_have("i.js")?;
    r.must_lack("o.js")
}

fn glob_unicode_names(c: &Ctx) -> Verdict {
    c.put("日本/ファイル.txt", "")?;
    c.put("café.txt", "")?;
    let r = c.call("glob", json!({"pattern": "**/*.txt"}));
    r.must_have("ファイル.txt")?;
    r.must_have("café.txt")
}

fn glob_question_mark(c: &Ctx) -> Verdict {
    c.put("a1.txt", "")?;
    c.put("a2.txt", "")?;
    c.put("a10.txt", "")?;
    let r = c.call("glob", json!({"pattern": "a?.txt"}));
    r.must_have("a1.txt")?;
    r.must_have("a2.txt")?;
    r.must_lack("a10.txt")
}

fn glob_path_argument(c: &Ctx) -> Verdict {
    c.put("one/x.md", "")?;
    c.put("two/y.md", "")?;
    let r = c.call("glob", json!({"pattern": "*.md", "path": "two"}));
    r.must_have("y.md")?;
    r.must_lack("x.md")
}

fn glob_braces_work_or_error(c: &Ctx) -> Verdict {
    c.put("a.rs", "")?;
    c.put("b.toml", "")?;
    c.put("c.md", "")?;
    let r = c.call("glob", json!({"pattern": "*.{rs,toml}"}));
    ensure(
        r.is_error || (r.has("a.rs") && r.has("b.toml") && !r.has("c.md")),
        format!("brace pattern quietly wrong: {}", r.brief()),
    )
}

fn glob_result_feeds_read(c: &Ctx) -> Verdict {
    c.put("deep/er/with space.txt", "payload\n")?;
    let r = c.call("glob", json!({"pattern": "**/*.txt"}));
    let first = names(&r).into_iter().next().unwrap_or_default();
    let back = c.read(&first);
    back.must_work()?;
    back.must_have("payload")
}

fn glob_nested_dirs_prefix(c: &Ctx) -> Verdict {
    c.put("src/a/x.ts", "")?;
    c.put("src/b/y.ts", "")?;
    c.put("lib/z.ts", "")?;
    let r = c.call("glob", json!({"pattern": "src/**/*.ts"}));
    r.must_have("x.ts")?;
    r.must_have("y.ts")?;
    r.must_lack("z.ts")
}
