// Copied from Vivianne's original tools (agent/tools/builtin.rs).
// Kept as close to the original as possible; do not restyle.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, clippy::expect_used, clippy::todo, clippy::dbg_macro, unsafe_code, missing_debug_implementations)]

use async_trait::async_trait;
use serde_json::json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod ignore;
pub use ignore::*;
mod read;
pub use read::*;

pub use crate::grep::GrepTool;

/// How long a file tool may run before the agent stops it with a message: a walk of a huge tree ends there instead of
/// running to its own caps.
pub(crate) const FILE_TOOL_LIMIT: Duration = Duration::from_secs(60);
const READ_LIMIT: Duration = Duration::from_secs(180);

/// Result of executing a tool.
#[derive(Debug, Clone)]
pub struct ToolResult {
    pub content: String,
    pub is_error: bool,
    pub details: Option<serde_json::Value>,
}

impl ToolResult {
    /// A result that worked.
    pub fn ok(content: impl Into<String>) -> Self {
        Self { content: content.into(), is_error: false, details: None }
    }

    /// A result that failed, said as it is.
    pub fn error(content: impl Into<String>) -> Self {
        Self { content: content.into(), is_error: true, details: None }
    }

    /// A result that failed, in the older tools' form: `Error: <what>`.
    pub fn failure(content: impl Into<String>) -> Self {
        Self::error(format!("Error: {}", content.into()))
    }

    /// The same result with what a UI may show beside the text.
    #[must_use]
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }
}

/// Trait for tool implementations.
///
/// Deliberately just `name` + `execute` — this used to also carry
/// `description()`/`parameters()`, but nothing ever called them: every
/// schema the model actually sees comes from `agent::tools::schemas::
/// static_tool_definitions()`. Two copies of every tool's schema, one of
/// them silently dead, is how they drifted (the dead copy of `bash`
/// documented a `timeout` param the live one didn't expose at all — the
/// code honored it either way, the model just couldn't discover it existed).
/// One schema, one place to keep it accurate.
#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    /// The tool's definition (`name`, `description`, `parameters`), for a tool defined outside this crate. The ones
    /// here are looked up by name instead.
    fn definition(&self) -> Option<serde_json::Value> {
        None
    }
    async fn execute(&self, args: &serde_json::Value, cwd: &str) -> ToolResult;
    /// How long a call may run before the agent gives up on it and answers with an error; `None` leaves it to the
    /// tool (a command has its own limit) and to the agent's default.
    fn timeout(&self) -> Option<Duration> {
        None
    }
}

/// Factory for creating the default set of coding tools. Called fresh on
/// every `execute_tool_calls` (see that function) rather than built once at
/// startup — which is what makes playbooks (below) hot-reload for free: a
// ── Shared limits & helpers ─────────────────────────────────────────────

pub(crate) const MAX_GREP_MATCHES: usize = 100;
pub(crate) const MAX_GREP_BYTES: usize = 256_000;
pub(crate) const MAX_GREP_LINE_CHARS: usize = 1000;

/// Directories that are always skipped during recursive walks — shared by
/// every walker in this module (`walk_files` here, `IgnoreSet::always_skip`
/// below, `repo_tools::walk_structure`). These used to be three
/// separately-maintained lists with three different contents (`.turbo` and
/// `.cache` were only in one of them), so `grep` and `list_dir` could
/// genuinely disagree about what exists in the repo. One list now.
pub(crate) const ALWAYS_SKIP_DIRS: &[&str] = &[
    ".git", "node_modules", "target", "dist", "build", ".next", ".venv", "venv", "__pycache__",
    ".turbo", ".cache", "vendor",
];

/// Truncate `text` to at most `max_lines` lines AND `max_bytes` bytes (whichever
/// limit is hit first), UTF-8-safely, appending a notice when truncated.
pub(crate) fn truncate_text(text: &str, max_lines: usize, max_bytes: usize) -> (String, bool) {
    let lines: Vec<&str> = text.lines().collect();
    let line_truncated = lines.len() > max_lines;
    let head_lines = if line_truncated { &lines[..max_lines] } else { &lines[..] };
    let mut joined = head_lines.join("\n");

    let mut byte_truncated = false;
    if joined.len() > max_bytes {
        byte_truncated = true;
        let mut cut = max_bytes;
        // Never split a multi-byte UTF-8 char.
        while cut > 0 && !joined.is_char_boundary(cut) {
            cut -= 1;
        }
        joined.truncate(cut);
    }

    let truncated = line_truncated || byte_truncated;
    if truncated {
        joined.push_str(&format!(
            "\n\n[... output truncated ({} lines / {} bytes shown; original had {} lines) ...]",
            joined.lines().count(),
            joined.len(),
            lines.len()
        ));
    }
    (joined, truncated)
}

/// Resolve `path` against `cwd`, rejecting absolute escapes is out of scope
/// here (the agent operates within a trusted workspace) but we still
/// normalize `.` to the cwd itself.
pub(crate) fn resolve_path(cwd: &str, path: &str) -> PathBuf {
    if path.is_empty() || path == "." {
        return PathBuf::from(cwd);
    }
    Path::new(cwd).join(path)
}

/// Convert a simple glob (`*`, `**`, `?`) into an anchored regex.
///
/// `*` matches within one path segment (`[^/]*`); `**` crosses segment
/// boundaries (`.*`), the usual meaning of "at any depth". Both used to
/// compile to plain `.*`, so `glob("src/*.rs")` wrongly matched
/// `src/foo/bar.rs` — a single `*` reaching across a `/` the caller never
/// asked it to cross. `?` is one non-separator character for the same
/// reason. Returns `Result` rather than falling back to a permanently
/// non-matching regex on a compile failure — every character this function
/// emits into the pattern is already escaped or a fixed, valid snippet, so a
/// failure isn't expected in practice, but a caller that gets one should see
/// a real error instead of a search that silently, indistinguishably found
/// nothing.
pub(crate) fn glob_to_regex(glob: &str) -> Result<regex::Regex, regex::Error> {
    const REGEX_META: &str = r".+()|[]{}^$\";
    let mut out = String::from("^");
    let mut chars = glob.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => {
                if chars.peek() == Some(&'*') {
                    chars.next();
                    // `**/` at any depth is the standard idiom for "this
                    // segment, or any number of segments, or none at all" —
                    // gitignore and most glob implementations treat it as
                    // matching zero directories too (`**/foo` also matches a
                    // root-level `foo`), so the trailing `/` has to be
                    // optional along with the `.*`, not a separate literal
                    // that would force at least one path segment to exist.
                    if chars.peek() == Some(&'/') {
                        chars.next();
                        out.push_str("(?:.*/)?");
                    } else {
                        out.push_str(".*");
                    }
                } else {
                    out.push_str("[^/]*");
                }
            }
            '?' => out.push_str("[^/]"),
            c if REGEX_META.contains(c) => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push('$');
    regex::Regex::new(&out)
}

/// Recursively collect files under `root`, skipping noisy directories.
/// Bounded by `limit` to avoid pathological trees; runs synchronously and is
/// always called from within `spawn_blocking`.
///
/// Returns whether the walk was cut short by `limit` — distinct from `visit`
/// returning `false` (the caller decided it already has enough, e.g. grep
/// hit its own match cap) or the tree being exhausted naturally. A caller
/// that only checked "were there more matches than I displayed" used to miss
/// this entirely: a search with few or zero matches could still silently
/// stop at file #4000 of a much larger tree, and nothing distinguished that
/// from "the whole tree really has no matches" — the model would report a
/// false negative with full confidence.
pub(crate) fn walk_files(root: &Path, limit: usize, mut visit: impl FnMut(&Path) -> bool) -> bool {
    // The repository's own .gitignore applies even when the search starts in a folder below its top; a folder that is
    // searched on purpose is searched, even when it is ignored. ponytail: the top-level file only, not one per folder.
    let base = root
        .ancestors()
        .find(|p| p.join(".git").exists())
        .unwrap_or(root)
        .to_path_buf();
    let rel_of = |path: &Path| path.strip_prefix(&base).ok().map(|p| p.to_string_lossy().replace('\\', "/"));
    let ignore = IgnoreSet::from_root(&base);
    let root_ignored = rel_of(root).is_some_and(|rel| !rel.is_empty() && ignore.is_ignored(&rel, true));
    let ignored = |path: &Path, is_dir: bool| {
        !root_ignored && rel_of(path).is_some_and(|rel| ignore.is_ignored(&rel, is_dir))
    };
    let mut stack = vec![root.to_path_buf()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if visited >= limit {
                return true;
            }
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            if file_type.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                if ALWAYS_SKIP_DIRS.contains(&name.as_str()) || ignored(&path, true) {
                    continue;
                }
                stack.push(path);
            } else if file_type.is_file() {
                if ignored(&path, false) {
                    continue;
                }
                visited += 1;
                if !visit(&path) {
                    return false;
                }
            }
        }
    }
    false
}

/// A path as the model should see it: relative to the workspace when it's
/// inside it (with forward slashes), absolute otherwise. An absolute Windows
/// path on every result line cost the model tens of characters per match and
/// told it nothing it didn't already know.
pub(crate) fn display_path(path: &Path, base: &Path) -> String {
    match path.strip_prefix(base) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().replace('\\', "/"),
        _ => path.display().to_string(),
    }
}

/// How many files grep scans before stopping and saying its result is partial.
pub(crate) const MAX_SEARCH_FILES_SCANNED: usize = 4000;

// ── Code search ──────────────────────────────────────────────────────────
// Semantic + BM25 hybrid search over a per-project embedding index — see
// `agent::tools::code::semantic_index` for how it works and why.

pub struct CodeSearchTool {
    cwd: String,
}

impl CodeSearchTool {
    pub fn new(cwd: String) -> Self {
        Self { cwd }
    }
}

#[async_trait]
impl Tool for CodeSearchTool {
    fn name(&self) -> &str {
        "code_search"
    }

    async fn execute(&self, args: &serde_json::Value, _cwd: &str) -> ToolResult {
        let query = args["query"].as_str().unwrap_or("").trim().to_string();
        if crate::code::semantic_index::tokens(&query).is_empty() && query.len() < 3 {
            return ToolResult { content: "'query' must describe what to look for".to_string(), is_error: true, details: None };
        }
        let path = args["path"].as_str().unwrap_or(".").to_string();
        let root = resolve_path(&self.cwd, &path);
        if !root.is_dir() {
            return ToolResult { content: format!("Not a folder: {}", root.display()), is_error: true, details: None };
        }

        let (hits, status) = crate::code::semantic_index::search(&root, &query, 10).await;
        let mode = match status.embedder {
            Some(e) => format!("semantic ({}) + keyword", e.label()),
            None => "keyword only".to_string(),
        };
        let mut notes = Vec::new();
        if let Some(err) = &status.embed_error {
            notes.push(format!("embedding failed ({err}); ranked by keywords"));
        }
        if status.incomplete {
            notes.push("the index is still being built — results cover part of the project; search again to include the rest".to_string());
        }
        if status.embedder.is_none() && status.embed_error.is_none() {
            notes.push("no embedding key (OpenAI or NVIDIA) is set, so this is keyword ranking; exact names still work best with grep".to_string());
        }

        if hits.is_empty() {
            let mut msg = format!("No relevant code found for: {query} [{mode}, {} files indexed]", status.files);
            for n in &notes {
                msg.push_str(&format!("\n({n})"));
            }
            return ToolResult { content: msg, is_error: false, details: None };
        }

        let mut out = format!("{} results for: {query} [{mode}, {} files indexed]\n", hits.len(), status.files);
        for h in &hits {
            out.push_str(&format!("\n{}:{}-{}  (score {:.2})\n", h.path, h.start, h.end, h.score));
            for line in h.preview.lines() {
                let mut l = line.to_string();
                if l.len() > MAX_GREP_LINE_CHARS {
                    l.truncate(MAX_GREP_LINE_CHARS);
                    l.push_str("...");
                }
                out.push_str(&format!("    {l}\n"));
            }
        }
        for n in &notes {
            out.push_str(&format!("\n({n})"));
        }
        ToolResult {
            content: out.trim_end().to_string(),
            is_error: false,
            details: Some(json!({ "query": query, "results": hits.len(), "semantic": status.embedder.is_some() })),
        }
    }
}

// ═══ glob, powershell, notebooks, web, sleep, todos, diagnostics ═══

const MAX_GLOB_RESULTS: usize = 100;

pub(crate) fn err(msg: impl Into<String>) -> ToolResult {
    ToolResult::failure(msg)
}
fn ok(content: impl Into<String>) -> ToolResult {
    ToolResult::ok(content)
}

// ── glob ───────────────────────────────────────────────────────────────────

pub struct GlobTool { cwd: String }
impl GlobTool { pub fn new(cwd: String) -> Self { Self { cwd } } }

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &str { "glob" }
    fn timeout(&self) -> Option<Duration> {
        Some(FILE_TOOL_LIMIT)
    }
    async fn execute(&self, args: &serde_json::Value, _cwd: &str) -> ToolResult {
        let pattern = args["pattern"].as_str().unwrap_or("").to_string();
        if pattern.is_empty() { return err("'pattern' is required"); }
        let path = args["path"].as_str().unwrap_or(".").to_string();
        let root = resolve_path(&self.cwd, &path);
        let matcher = match glob_to_regex(&pattern) {
            Ok(r) => r,
            Err(e) => return err(format!("invalid glob pattern '{pattern}': {e}")),
        };
        let root_for_rel = root.clone();
        let base = std::path::PathBuf::from(&self.cwd);

        let result = tokio::task::spawn_blocking(move || -> (Vec<String>, usize) {
            let mut found = Vec::new();
            let mut total = 0usize;
            walk_files(&root, usize::MAX, |file_path| {
                let rel = file_path
                    .strip_prefix(&root_for_rel)
                    .unwrap_or(file_path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let name = file_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if matcher.is_match(&rel) || matcher.is_match(&name) {
                    total += 1;
                    if found.len() < MAX_GLOB_RESULTS {
                        found.push(display_path(file_path, &base));
                    }
                }
                total < MAX_GLOB_RESULTS * 8
            });
            (found, total)
        }).await;

        match result {
            Ok((lines, total)) => {
                if lines.is_empty() { return ok(format!("No files found matching `{pattern}` in `{path}`.")); }
                let mut out = lines.join("\n");
                if total > lines.len() {
                    out.push_str(&format!("\n(Results truncated: showing {} of {}+ — use a more specific pattern.)", lines.len(), total));
                }
                ok(out)
            }
            Err(e) => err(format!("glob failed: {e}")),
        }
    }
}

// ── diagnostics ──────────────────────────────────────────────────────────────

pub struct DiagnosticsTool { cwd: String }
impl DiagnosticsTool { pub fn new(cwd: String) -> Self { Self { cwd } } }

#[async_trait]
impl Tool for DiagnosticsTool {
    fn name(&self) -> &str { "diagnostics" }
    async fn execute(&self, args: &serde_json::Value, _cwd: &str) -> ToolResult {
        let path = args["path"].as_str().unwrap_or("");
        if path.is_empty() { return err("'path' is required"); }
        let full_path = resolve_path(&self.cwd, path);
        if !full_path.is_file() {
            return err(format!("{path} is not a file"));
        }
        let full = full_path.display().to_string();

        // A language server first: it knows the whole project (types, imports).
        let lsp = crate::lsp::manager::report(&full, &self.cwd, Duration::from_secs(15)).await;
        if let crate::lsp::manager::Report::Published(items) = &lsp {
            return match crate::lsp::format_diagnostics(&full, items) {
                Some(block) => ok(block),
                None => ok(format!("No errors in {path} (checked by its language server).")),
            };
        }

        // No server, or it didn't answer in time: the language's own tools.
        let root = std::path::Path::new(&self.cwd);
        if let Some(result) = crate::code::checkers::check_file(&full_path, root).await {
            return if result.problems.is_empty() {
                ok(format!("No errors in {path} (checked with {}).", result.checker))
            } else {
                let mut out = format!("{} problem(s) in {path} (checked with {}):\n", result.problems.len(), result.checker);
                for p in result.problems.iter().take(30) {
                    out.push_str(&format!("ERROR [{p}]\n"));
                }
                ok(out.trim_end().to_string())
            };
        }

        // Nothing could check it — say so rather than implying it's clean.
        match lsp {
            crate::lsp::manager::Report::NotReported => ok(format!(
                "Couldn't check {path}: its language server is still starting and hadn't reported after 15s. Try again in a moment, or run the project's build/lint command."
            )),
            _ => ok(format!(
                "Couldn't check {path}: no language server or checker is available for this file type. Run the project's own build or lint command to verify it."
            )),
        }
    }
}

// ── ls ────────────────────────────────────────────────────────────────────────

pub struct LsTool { cwd: String }
impl LsTool { pub fn new(cwd: String) -> Self { Self { cwd } } }

const MAX_TREE_ENTRIES: usize = 1500;
const MAX_TREE_DEPTH: usize = 6;

#[async_trait]
impl Tool for LsTool {
    fn name(&self) -> &str { "ls" }
    fn timeout(&self) -> Option<Duration> {
        Some(FILE_TOOL_LIMIT)
    }

    async fn execute(&self, args: &serde_json::Value, _cwd: &str) -> ToolResult {
        let path = args["path"].as_str().unwrap_or(".").to_string();
        let depth = args["depth"].as_u64().unwrap_or(1).min(MAX_TREE_DEPTH as u64) as usize;
        let show_hidden = args["show_hidden"].as_bool().unwrap_or(false);
        let root = resolve_path(&self.cwd, &path);
        let root_for_task = root.clone();

        let result = tokio::task::spawn_blocking(move || -> Result<(String, usize, usize, bool), String> {
            let ignore = IgnoreSet::from_root(&root_for_task);
            let mut out = String::new();
            let mut counted = 0usize;
            let mut total = 0usize;
            let mut truncated = false;
            walk_tree(&root_for_task, &root_for_task, &ignore, 0, depth, show_hidden, &mut out, &mut counted, &mut total, &mut truncated);
            Ok((out, counted, total, truncated))
        }).await;

        match result {
            Ok(Ok((body, counted, total, truncated))) => {
                let mut content = format!(
                    "Listing {} (depth={}, gitignore honored, hidden={}):\n{}",
                    path, depth, show_hidden, body
                );
                if truncated {
                    content.push_str(&format!(
                        "\n[... tree truncated: showing {counted} of {total} entries; \
                         use a narrower path or lower depth ...]\n"
                    ));
                }
                ToolResult {
                    content,
                    is_error: false,
                    details: Some(json!({
                        "path": path,
                        "depth": depth,
                        "entries": counted,
                        "total": total,
                        "truncated": truncated,
                    })),
                }
            }
            Ok(Err(e)) => ToolResult { content: format!("Error listing directory: {e}"), is_error: true, details: None },
            Err(e) => ToolResult { content: format!("Internal error: {e}"), is_error: true, details: None },
        }
    }
}

fn walk_tree(
    root: &Path,
    dir: &Path,
    ignore: &IgnoreSet,
    level: usize,
    max_depth: usize,
    show_hidden: bool,
    out: &mut String,
    counted: &mut usize,
    total: &mut usize,
    truncated: &mut bool,
) {
    if *truncated { return; }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut items: Vec<(std::path::PathBuf, bool, String)> = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let name = e.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') { continue; }
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if ignore.is_ignored(&rel, is_dir) { continue; }
        items.push((p, is_dir, name));
    }
    items.sort_by(|a, b| match (a.1, b.1) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.2.to_ascii_lowercase().cmp(&b.2.to_ascii_lowercase()),
    });
    for (p, is_dir, name) in items {
        *total += 1;
        if *counted >= MAX_TREE_ENTRIES {
            *truncated = true;
            return;
        }
        *counted += 1;
        let indent = "  ".repeat(level);
        if is_dir {
            out.push_str(&format!("{indent}📁 {name}/\n"));
            if level + 1 < max_depth {
                walk_tree(root, &p, ignore, level + 1, max_depth, show_hidden, out, counted, total, truncated);
            }
        } else {
            let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            out.push_str(&format!("{indent}📄 {name} ({} bytes)\n", bytes));
        }
    }
}
#[cfg(test)]
#[path = "builtin_glob_to_regex_tests.rs"]
mod glob_to_regex_tests;

#[cfg(test)]
#[path = "builtin_notebook_tests.rs"]
mod notebook_tests;

#[cfg(test)]
#[path = "builtin_walk_ignore_tests.rs"]
mod walk_ignore_tests;

#[cfg(test)]
#[path = "builtin_read_ls_tests.rs"]
mod read_ls_tests;
