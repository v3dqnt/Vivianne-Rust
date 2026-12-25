//! `read` beyond one file's text: several files in one call (sharing one size limit), a file's outline, or just the
//! named symbols. A call with only `path` (and `offset`, `limit`, `pages`, `ocr`) is not handled here.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::builtin::{ReadTool, Tool, ToolResult, resolve_path};
use crate::economy::{budget, outline};

/// Files in one call.
const MAX_PATHS: usize = 30;
/// What all the files of one call may add up to; the same as one file's limit.
const TOTAL_BYTES: usize = 50_000;
/// A symbol longer than this many lines is shown cut, with where to read on.
const MAX_SYMBOL_LINES: usize = 400;
/// A file that is not text this size or less has no outline.
const MAX_OUTLINE_BYTES: u64 = 2 * 1024 * 1024;
/// How many symbols are listed when a name is not found.
const LISTED: usize = 12;

fn fail(text: impl Into<String>) -> ToolResult {
    ToolResult {
        content: text.into(),
        is_error: true,
        details: None,
    }
}

/// `src/a.rs:10-40` as (`src/a.rs`, Some((10, 40))); `C:\a.txt` and plain paths are left whole.
fn split_range(spec: &str) -> (&str, Option<(usize, usize)>) {
    if let Some((path, tail)) = spec.rsplit_once(':') {
        let parse = |t: &str| t.trim().parse::<usize>().ok();
        let range = match tail.split_once('-') {
            Some((a, b)) => parse(a).zip(parse(b)),
            None => parse(tail).map(|a| (a, a)),
        };
        if let Some(range) = range.filter(|_| !path.is_empty() && !path.ends_with('\\')) {
            return (path, Some(range));
        }
    }
    (spec, None)
}

/// The answer to a call that asks for several files, an outline or symbols; `None` for an ordinary one-file read.
pub(crate) async fn handle(tool: &ReadTool, cwd: &str, args: &Value) -> Option<ToolResult> {
    let paths: Vec<String> = match args["paths"].as_array() {
        Some(list) => list
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        None => args["path"]
            .as_str()
            .map(|p| vec![p.to_owned()])
            .unwrap_or_default(),
    };
    let outline = args["outline"].as_bool().unwrap_or(false);
    let symbols: Vec<String> = args["symbol"]
        .as_str()
        .map(|s| {
            s.split(',')
                .map(|n| n.trim().to_owned())
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let many = args["paths"].is_array();
    if !many && !outline && symbols.is_empty() {
        return args["path"]
            .as_str()
            .is_none()
            .then(|| fail("give `path`, or `paths` for several files"));
    }
    if paths.is_empty() {
        return Some(fail("give `path`, or `paths` for several files"));
    }
    if paths.len() > MAX_PATHS {
        return Some(fail(format!(
            "at most {MAX_PATHS} files in one call; this asks for {}",
            paths.len()
        )));
    }
    let mut parts = Vec::new();
    for spec in &paths {
        let (path, range) = split_range(spec);
        let part = if outline {
            outline_of(cwd, path).await
        } else if !symbols.is_empty() {
            symbols_of(cwd, path, &symbols).await
        } else {
            let mut one = json!({ "path": path });
            if let Some((a, b)) = range {
                one["offset"] = json!(a);
                one["limit"] = json!(b.saturating_sub(a) + 1);
            }
            let read = tool.execute(&one, cwd).await;
            (read.content, read.is_error)
        };
        parts.push((path.to_owned(), part));
    }
    let sizes: Vec<usize> = parts.iter().map(|(_, (text, _))| text.len()).collect();
    let shares = budget::water_fill(&sizes, TOTAL_BYTES);
    let mut out = Vec::new();
    for ((path, (text, _)), share) in parts.iter().zip(shares) {
        let cut = text.len() > share;
        let shown = budget::clip(text, share.max(200));
        let note = if cut {
            "\n[cut to fit this call's limit; read this file alone, or with offset and limit, for the rest]"
        } else {
            ""
        };
        out.push(if paths.len() > 1 {
            format!("## {path}\n{shown}{note}")
        } else {
            format!("{shown}{note}")
        });
    }
    let all_failed = parts.iter().all(|(_, (_, failed))| *failed);
    Some(ToolResult {
        content: out.join("\n\n"),
        is_error: all_failed,
        details: Some(json!({ "files": parts.len() })),
    })
}

async fn text_of(cwd: &str, path: &str) -> Result<String, String> {
    let full = resolve_path(cwd, path);
    let meta = tokio::fs::metadata(&full)
        .await
        .map_err(|_| format!("Error reading file: {path} not found"))?;
    if meta.is_dir() {
        return Err(format!("{path} is a directory. Use ls."));
    }
    if meta.len() > MAX_OUTLINE_BYTES {
        return Err(format!(
            "{path} is too large for an outline or symbols ({} bytes); read it in windows",
            meta.len()
        ));
    }
    tokio::fs::read_to_string(&full)
        .await
        .map_err(|_| format!("{path} is not text"))
}

async fn outline_of(cwd: &str, path: &str) -> (String, bool) {
    let text = match text_of(cwd, path).await {
        Ok(t) => t,
        Err(e) => return (e, true),
    };
    let total = text.lines().count();
    if !outline::known(path) {
        return (
            format!("no outline for this type of file ({total} lines); read it"),
            false,
        );
    }
    let found = outline::symbols(path, &text);
    if found.is_empty() {
        return (format!("no symbols found ({total} lines); read it"), false);
    }
    (outline::render(path, total, &found), false)
}

async fn symbols_of(cwd: &str, path: &str, wanted: &[String]) -> (String, bool) {
    let text = match text_of(cwd, path).await {
        Ok(t) => t,
        Err(e) => return (e, true),
    };
    if !outline::known(path) {
        return (
            "no symbols for this type of file; read it with offset and limit".to_owned(),
            true,
        );
    }
    let found = outline::symbols(path, &text);
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut missed = false;
    for name in wanted {
        let hits = outline::find(&found, name);
        if hits.is_empty() {
            missed = true;
            let names: Vec<&str> = found.iter().take(LISTED).map(|s| s.name.as_str()).collect();
            out.push(format!(
                "symbol `{name}` not found in {path}; some that are: {}{}",
                names.join(", "),
                if found.len() > LISTED { ", …" } else { "" }
            ));
            continue;
        }
        for sym in hits.iter().take(3) {
            let end = sym
                .end
                .min(sym.start + MAX_SYMBOL_LINES - 1)
                .min(lines.len());
            let mut block = format!(
                "{path} {} `{}` L{}-L{}\n",
                sym.kind, sym.name, sym.start, sym.end
            );
            for (i, line) in lines.iter().enumerate().take(end).skip(sym.start - 1) {
                let _ = writeln!(block, "{:>6}\t{line}", i + 1);
            }
            if end < sym.end {
                let _ = writeln!(
                    block,
                    "[{} more lines; read with offset {}]",
                    sym.end - end,
                    end + 1
                );
            }
            out.push(block.trim_end().to_owned());
        }
    }
    (
        out.join("\n\n"),
        missed && out.len() == wanted.len() && out.iter().all(|o| o.contains("not found in")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_split_off_a_path_but_not_a_drive() {
        assert_eq!(split_range("src/a.rs:10-40"), ("src/a.rs", Some((10, 40))));
        assert_eq!(split_range("src/a.rs:7"), ("src/a.rs", Some((7, 7))));
        assert_eq!(split_range("src/a.rs"), ("src/a.rs", None));
        assert_eq!(split_range("C:\\a.txt"), ("C:\\a.txt", None));
        assert_eq!(split_range("C:/a.txt"), ("C:/a.txt", None));
    }
}

#[cfg(test)]
mod read_tests {
    use super::*;

    fn project(name: &str) -> String {
        let dir = crate::testing::scratch(name);
        std::fs::write(dir.join("a.rs"), "pub struct A {\n    x: u32,\n}\n\nimpl A {\n    pub fn new() -> Self {\n        A { x: 1 }\n    }\n}\n").unwrap();
        std::fs::write(dir.join("b.txt"), "alpha\nbeta\ngamma\n").unwrap();
        dir.display().to_string()
    }

    #[tokio::test]
    async fn several_files_come_back_in_one_call_with_ranges() {
        let cwd = project("read-many");
        let tool = ReadTool::new(cwd).with_economy(crate::economy::Switch::on());
        let out = tool
            .execute(&json!({"paths": ["b.txt:2-3", "a.rs", "missing.txt"]}), "")
            .await;
        assert!(!out.is_error, "{}", out.content);
        assert!(
            out.content
                .contains("## b.txt\n     2\tbeta\n     3\tgamma"),
            "{}",
            out.content
        );
        assert!(!out.content.contains("alpha"));
        assert!(
            out.content.contains("## a.rs") && out.content.contains("not found"),
            "{}",
            out.content
        );
        let none = tool.execute(&json!({}), "").await;
        assert!(none.is_error && none.content.contains("give `path`"));
    }

    #[tokio::test]
    async fn an_outline_and_a_symbol_read_give_the_shape_then_the_part() {
        let cwd = project("read-outline");
        let tool = ReadTool::new(cwd).with_economy(crate::economy::Switch::on());
        let o = tool
            .execute(&json!({"path": "a.rs", "outline": true}), "")
            .await;
        assert!(
            o.content.contains("[struct] A") && o.content.contains("  L6-L8 [fn] new"),
            "{}",
            o.content
        );
        let s = tool
            .execute(&json!({"path": "a.rs", "symbol": "A.new, nothere"}), "")
            .await;
        assert!(
            s.content.contains("     6\t    pub fn new() -> Self {")
                && s.content.contains("`nothere` not found"),
            "{}",
            s.content
        );
        assert!(!s.content.contains("pub struct A"), "{}", s.content);
        let txt = tool
            .execute(&json!({"path": "b.txt", "outline": true}), "")
            .await;
        assert!(
            txt.content.contains("no outline for this type"),
            "{}",
            txt.content
        );
    }

    #[tokio::test]
    async fn the_files_of_one_call_share_one_limit() {
        let dir = crate::testing::scratch("read-share");
        let big = "line of text\n".repeat(8000);
        std::fs::write(dir.join("big.txt"), &big).unwrap();
        std::fs::write(dir.join("big2.txt"), &big).unwrap();
        std::fs::write(dir.join("small.txt"), "tiny\n").unwrap();
        let tool =
            ReadTool::new(dir.display().to_string()).with_economy(crate::economy::Switch::on());
        let out = tool
            .execute(&json!({"paths": ["big.txt", "big2.txt", "small.txt"]}), "")
            .await;
        assert!(
            out.content.contains("tiny") && out.content.contains("cut to fit"),
            "{}",
            &out.content[..200.min(out.content.len())]
        );
        assert!(
            out.content.len() < TOTAL_BYTES + 2000,
            "{}",
            out.content.len()
        );
    }
}
