//! `grep`: search files for a regex, with the options a person would reach for (ignore case, lines around a match, only
//! some files, only counts). The walk, the caps and the partial-scan warning are the shared ones in `builtin`.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde_json::{Value, json};

use crate::builtin::{
    MAX_GREP_BYTES, MAX_GREP_LINE_CHARS, MAX_GREP_MATCHES, MAX_SEARCH_FILES_SCANNED, Tool,
    ToolResult, display_path, glob_to_regex, resolve_path, walk_files,
};

/// The most lines shown around a match.
const MAX_CONTEXT: usize = 5;
/// Bigger binary files are not read to look for the pattern.
const MAX_SKIPPED_READ: u64 = 20_000_000;

#[derive(Debug)]
pub struct GrepTool {
    cwd: String,
}

impl GrepTool {
    #[must_use]
    pub fn new(cwd: String) -> Self {
        Self { cwd }
    }
}

/// What a call asks for besides the pattern.
struct Options {
    ignore_case: bool,
    context: usize,
    /// Only files whose path (or, for a pattern with no `/`, name) matches.
    files: Option<regex::Regex>,
    files_by_name: bool,
    count_only: bool,
}

impl Options {
    fn from_args(args: &Value) -> Result<Self, String> {
        let glob = args["glob"]
            .as_str()
            .map(str::trim)
            .filter(|g| !g.is_empty());
        let files = match glob {
            Some(g) => Some(glob_to_regex(g).map_err(|e| format!("Invalid glob: {e}"))?),
            None => None,
        };
        Ok(Self {
            ignore_case: args["ignore_case"].as_bool().unwrap_or(false),
            context: usize::try_from(args["context"].as_u64().unwrap_or(0))
                .unwrap_or(MAX_CONTEXT)
                .min(MAX_CONTEXT),
            files_by_name: glob.is_some_and(|g| !g.contains('/')),
            files,
            count_only: args["count_only"].as_bool().unwrap_or(false),
        })
    }

    fn wants(&self, shown: &str) -> bool {
        let Some(files) = &self.files else {
            return true;
        };
        let name = if self.files_by_name {
            shown.rsplit('/').next().unwrap_or(shown)
        } else {
            shown
        };
        files.is_match(name)
    }
}

/// What an empty search says: where it looked, so that "nothing" is not read as "nothing anywhere".
#[allow(clippy::format_push_string)]
fn no_match(pattern: &str, path: &str, glob: &str, ignore_case: bool) -> String {
    let mut said = format!("No match for `{pattern}` in `{path}`");
    if !glob.trim().is_empty() {
        said.push_str(&format!(" among files matching `{}`", glob.trim()));
    }
    said.push('.');
    if !ignore_case {
        said.push_str(" The search is case-sensitive; set ignore_case to fold case.");
    }
    said
}

/// What a search has found so far.
#[derive(Default)]
struct Found {
    lines: Vec<String>,
    /// Every matching line, shown or not.
    total: usize,
    /// The matching lines that are in `lines`.
    shown: usize,
    bytes: usize,
    /// Binary or non-UTF-8 files that hold the pattern: not searched line by line, but not silently dropped.
    skipped: Vec<String>,
}

impl Found {
    fn full(&self) -> bool {
        self.lines.len() >= MAX_GREP_MATCHES || self.bytes >= MAX_GREP_BYTES
    }

    fn push(&mut self, entry: String) {
        self.bytes += entry.len();
        self.lines.push(entry);
    }
}

#[async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn timeout(&self) -> Option<std::time::Duration> {
        Some(crate::builtin::FILE_TOOL_LIMIT)
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let fail = |content: String| ToolResult {
            content,
            is_error: true,
            details: None,
        };
        let pattern = args["pattern"].as_str().unwrap_or("").to_string();
        let path = args["path"].as_str().unwrap_or(".").to_string();
        let search_path = resolve_path(&self.cwd, &path);
        let options = match Options::from_args(args) {
            Ok(options) => options,
            Err(why) => return fail(why),
        };
        let regex = match regex::RegexBuilder::new(&pattern)
            .case_insensitive(options.ignore_case)
            .build()
        {
            Ok(r) => r,
            Err(e) => return fail(format!("Invalid regex pattern: {e}")),
        };
        let base = PathBuf::from(&self.cwd);
        let count_only = options.count_only;
        let nothing = no_match(
            &pattern,
            &path,
            args["glob"].as_str().unwrap_or(""),
            options.ignore_case,
        );
        let result = tokio::task::spawn_blocking(move || {
            let mut found = Found::default();
            let mut scan_capped = false;
            if search_path.is_file() {
                grep_one_file(&search_path, &base, &regex, &options, &mut found);
            } else {
                // Capped like `code_search`'s walk, so a sparse search of a huge repository does not touch every file.
                scan_capped = walk_files(&search_path, MAX_SEARCH_FILES_SCANNED, |file_path| {
                    grep_one_file(file_path, &base, &regex, &options, &mut found);
                    !found.full()
                });
            }
            (found, scan_capped)
        })
        .await;
        match result {
            Ok((found, scan_capped)) => {
                let full = found.full();
                let mut lines = found.lines;
                let truncated = found.total > found.shown;
                if truncated && !count_only {
                    lines.push(format!(
                        "... {} more matches (limit {})",
                        found.total - found.shown,
                        MAX_GREP_MATCHES
                    ));
                } else if full {
                    // The walk stops when the output is full: say so, or the files after it look as if they had no match.
                    lines.push(format!("... stopped at the limit ({MAX_GREP_MATCHES} lines or {} KB); narrow `path` or `glob` to see the rest", MAX_GREP_BYTES / 1000));
                }
                if scan_capped {
                    // Never let a partial scan look exhaustive: a model that stopped at file #4000 of a much larger tree
                    // used to report that something was used nowhere.
                    lines.push(format!(
                        "\n[WARNING: scan stopped after {MAX_SEARCH_FILES_SCANNED} files — results are PARTIAL, \
                         not exhaustive. Narrow `path` and retry to search the rest of the tree.]"
                    ));
                }
                if !found.skipped.is_empty() {
                    let list: Vec<&str> =
                        found.skipped.iter().take(10).map(String::as_str).collect();
                    lines.push(format!(
                        "[skipped {} binary or non-UTF-8 file(s) that contain the pattern: {}{}]",
                        found.skipped.len(),
                        list.join(", "),
                        if found.skipped.len() > list.len() {
                            ", …"
                        } else {
                            ""
                        }
                    ));
                }
                if lines.is_empty() {
                    lines.push(nothing);
                }
                ToolResult {
                    content: lines.join("\n"),
                    is_error: false,
                    details: Some(
                        json!({ "pattern": pattern, "path": path, "matches": found.total, "truncated": truncated, "scan_capped": scan_capped }),
                    ),
                }
            }
            Err(e) => fail(format!("Internal error running grep: {e}")),
        }
    }
}

fn grep_one_file(
    path: &Path,
    base: &Path,
    regex: &regex::Regex,
    options: &Options,
    found: &mut Found,
) {
    if found.full() {
        return;
    }
    let shown_path = display_path(path, base);
    if !options.wants(&shown_path) {
        return;
    }
    // A binary file (a zero byte near the start, or bytes that are not UTF-8) is not listed line by line; it is named.
    let Ok(crate::read_text::Scan::Text { lines: owned, .. }) =
        crate::read_text::scan(path, 0, None, usize::MAX)
    else {
        let small = path.metadata().is_ok_and(|m| m.len() <= MAX_SKIPPED_READ);
        if small && std::fs::read(path).is_ok_and(|b| regex.is_match(&String::from_utf8_lossy(&b)))
        {
            found.skipped.push(shown_path);
        }
        return;
    };
    let lines: Vec<&str> = owned.iter().map(String::as_str).collect();
    let hits: Vec<bool> = lines.iter().map(|line| regex.is_match(line)).collect();
    let (mut counted, mut next_unshown) = (0usize, 0usize);
    for idx in (0..lines.len()).filter(|i| hits[*i]) {
        found.total += 1;
        counted += 1;
        if options.count_only || found.full() {
            continue;
        }
        // The lines around a match, not repeating any that an earlier match already showed.
        let from = idx.saturating_sub(options.context).max(next_unshown);
        let to = (idx + options.context + 1).min(lines.len());
        for at in from..to {
            let sep = if hits[at] { ':' } else { '-' };
            let mut text = lines[at].to_string();
            if text.len() > MAX_GREP_LINE_CHARS {
                text.truncate(crate::results::floor_boundary(&text, MAX_GREP_LINE_CHARS));
                text.push_str("...");
            }
            found.push(format!("{shown_path}{sep}{}{sep}{text}", at + 1));
        }
        found.shown += 1;
        next_unshown = to;
    }
    if options.count_only && counted > 0 {
        found.push(format!("{shown_path}:{counted}"));
        found.shown += counted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("viv-grep-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("src/a.rs"),
            "one\nNeedle two\nthree\nfour\nneedle five\nsix\n",
        )
        .unwrap();
        std::fs::write(dir.join("notes.txt"), "a needle here\n").unwrap();
        dir
    }

    async fn grep(dir: &Path, args: Value) -> String {
        let out = GrepTool::new(dir.display().to_string())
            .execute(&args, "")
            .await;
        assert!(!out.is_error, "{}", out.content);
        out.content
    }

    #[tokio::test]
    async fn an_empty_search_says_where_it_looked() {
        let dir = tree();
        let none = grep(
            &dir,
            json!({"pattern": "absent", "glob": "*.rs", "path": "src"}),
        )
        .await;
        assert!(
            none.contains("`absent` in `src`")
                && none.contains("`*.rs`")
                && none.contains("ignore_case"),
            "{none}"
        );
        let folded = grep(&dir, json!({"pattern": "absent", "ignore_case": true})).await;
        assert!(!folded.contains("case-sensitive"), "{folded}");
    }

    #[tokio::test]
    async fn case_files_context_and_counts_are_options() {
        let dir = tree();
        let plain = grep(&dir, json!({"pattern": "needle"})).await;
        assert!(
            plain.contains("src/a.rs:5:needle five") && !plain.contains("Needle two"),
            "{plain}"
        );
        let folded = grep(&dir, json!({"pattern": "needle", "ignore_case": true})).await;
        assert!(folded.contains("src/a.rs:2:Needle two"), "{folded}");
        let only_rs = grep(
            &dir,
            json!({"pattern": "needle", "ignore_case": true, "glob": "*.rs"}),
        )
        .await;
        assert!(
            only_rs.contains("a.rs") && !only_rs.contains("notes.txt"),
            "{only_rs}"
        );
        let around = grep(
            &dir,
            json!({"pattern": "five", "context": 1, "path": "src"}),
        )
        .await;
        let around: Vec<&str> = around.lines().collect();
        assert_eq!(
            around,
            [
                "src/a.rs-4-four",
                "src/a.rs:5:needle five",
                "src/a.rs-6-six"
            ]
        );
        let counts = grep(
            &dir,
            json!({"pattern": "needle", "ignore_case": true, "count_only": true}),
        )
        .await;
        assert!(
            counts.contains("src/a.rs:2") && counts.contains("notes.txt:1"),
            "{counts}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_count_over_more_files_than_the_limit_says_it_stopped() {
        let dir =
            std::env::temp_dir().join(format!("viv-grepcap-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..130 {
            std::fs::write(
                dir.join(format!("f{n}.txt")),
                "needle
",
            )
            .unwrap();
        }
        let out = grep(&dir, json!({"pattern": "needle", "count_only": true})).await;
        assert!(out.contains("stopped at the limit"), "{out}");
        assert!(
            out.lines().count() <= MAX_GREP_MATCHES + 1,
            "{}",
            out.lines().count()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_match_inside_anothers_context_is_still_marked_as_a_match() {
        let dir = tree();
        let out = grep(
            &dir,
            json!({"pattern": "eedle", "ignore_case": true, "context": 2, "path": "src"}),
        )
        .await;
        assert!(
            out.contains("src/a.rs:2:Needle two") && out.contains("src/a.rs:5:needle five"),
            "{out}"
        );
        assert_eq!(
            out.lines().filter(|l| l.contains("-3-three")).count(),
            1,
            "a line is shown once: {out}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
