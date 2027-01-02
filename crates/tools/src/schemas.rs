#![allow(clippy::pedantic, missing_debug_implementations)] // stand-in: mirrors the original signatures
// Tool definitions, copied from Vivianne's original `schemas.rs`
// (read, ls, grep, code_search, glob, repo_clone, repo_overview, diagnostics)
// and, for `lsp`, from the 0901 backend.

pub fn definitions() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({
            "name": "read",
            "description": "Read a file. Text files come back line-numbered (like `cat -n`) with the total line count, so you know whether you saw all of it; use offset and limit to read on, and a file over 8 MB comes back as a window with a note saying where to continue. A binary file returns its size and the start of it in hex. Images are shown to you directly (downscaled if large) with a short text summary (format, dimensions). Word, Excel and PowerPoint files are read as their text, part by part. A PDF is read by a best-effort text extraction: compressed or scanned pages can come back empty, and `pages` only approximates a page range. A Jupyter notebook (.ipynb) is summarised, one line per cell (its type and first line), not given in full.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Relative path of the file" },
                    "paths": { "type": "array", "items": { "type": "string" }, "description": "Several files in one call instead of path (at most 30; each may end in :first-last for a line range); they share one size limit" },
                    "outline": { "type": "boolean", "description": "The file's symbols with their line ranges instead of its text, for a source file you only need the shape of" },
                    "symbol": { "type": "string", "description": "Only the text of these symbols (comma-separated, Class.method works) instead of the whole file" },
                    "offset": { "type": "number", "description": "Start reading at this line (1-indexed) — text files only" },
                    "limit": { "type": "number", "description": "Maximum lines to read — text files only" },
                    "pages": { "type": "string", "description": "PDF page range, e.g. \"1-5\" or \"3\" — PDF files only" },
                    "ocr": { "type": "boolean", "description": "Not available yet: asking for OCR only adds a note saying so. The image is still shown to you." }
                },
                "required": []
            }
        }),
        serde_json::json!({
            "name": "ls",
            "description": "List a directory's entries; set depth to see it as a gitignore-aware tree. Output is capped at 1500 entries — narrow the path or use glob/grep when a folder is huge.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Relative path to list" },
                    "depth": { "type": "number", "description": "Tree depth, gitignore-aware (default 1 = just this folder, max 6)" },
                    "show_hidden": { "type": "boolean", "description": "Include dotfiles in output (default false)" }
                },
                "required": []
            }
        }),
        serde_json::json!({
            "name": "grep",
            "description": "Search files for a regex pattern (Rust syntax, e.g. '\\bfn\\s+\\w+'), recursively and gitignore-aware. Returns at most 100 matching lines (`file:line:text`; lines around a match, when asked for, use `-` in place of `:`) and stops scanning after 4000 files — results say when they were cut off, and a capped scan is PARTIAL, not proof something is absent: narrow with `path`, `glob` or a more specific pattern and search the rest separately.",
            "parameters": {
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "Regex pattern to search for" },
                    "path": { "type": "string", "description": "Directory or file to search in" },
                    "glob": { "type": "string", "description": "Only search files whose name matches, e.g. '*.rs', or whose path matches, e.g. 'src/**/*.ts'" },
                    "ignore_case": { "type": "boolean", "description": "Match upper and lower case alike" },
                    "context": { "type": "integer", "description": "Lines to show before and after each match (0 to 5)" },
                    "count_only": { "type": "boolean", "description": "Give only how many lines match in each file" }
                },
                "required": ["pattern"]
            }
        }),
        serde_json::json!({
            "name": "code_search",
            "description": "Search the codebase by meaning/relevance rather than exact text — good for loose or conceptual queries (\"where do we handle authentication\", \"rate limiting logic\") where you don't know the exact string to grep for. Returns the best-matching chunks of code (file, line range and a preview), ranked by relevance. It matches by meaning only when an embedding key (OpenAI or NVIDIA) is set; otherwise it matches keywords, so a loose conceptual question may find nothing. For an exact known string or regex, use grep instead.",
            "parameters": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Natural-language or keyword description of what you're looking for" },
                    "path": { "type": "string", "description": "Directory to search in (default: whole workspace)" }
                },
                "required": ["query"]
            }
        }),
        serde_json::json!({
            "name": "glob",
            "description": "Find files by name pattern or wildcard (e.g. '**/*.ts', 'src/*.rs'), gitignore-aware, searched from `path` (default: the workspace). Returns at most 100 matches; anything beyond that reported as 'Results truncated' — narrow the pattern and search again.",
            "parameters": {
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "Glob pattern, matched against the path under `path`: * and ? stay in one folder (so '*.rs' is only the top level), ** crosses folders, {a,b} is a choice" },
                    "path": { "type": "string", "description": "Directory to search in" }
                },
                "required": ["pattern"]
            }
        }),
        serde_json::json!({
            "name": "repo_clone",
            "description": "Clone (or reuse a cached clone of) a remote git repository so its files can be read/searched. Accepts a git URL, 'owner/repo' GitHub shorthand, or 'host/owner/repo'.",
            "parameters": {
                "type": "object",
                "properties": {
                    "repository": { "type": "string", "description": "Git URL, 'owner/repo', or 'host/owner/repo'" },
                    "refresh": { "type": "boolean", "description": "Fetch the latest remote state into the cache" },
                    "branch": { "type": "string", "description": "Branch or ref to check out" }
                },
                "required": ["repository"]
            }
        }),
        serde_json::json!({
            "name": "repo_overview",
            "description": "Get a structured overview of a directory or cached repository: file tree, detected language/ecosystem, package manager, dependency files, and likely entrypoints.",
            "parameters": {
                "type": "object",
                "properties": {
                    "repository": { "type": "string", "description": "A repository already fetched with repo_clone" },
                    "path": { "type": "string", "description": "Directory path to inspect instead of a cached repository" },
                    "depth": { "type": "number", "description": "Max structure depth to include (1-6, default 3)" }
                }
            }
        }),
        serde_json::json!({
            "name": "diagnostics",
            "description": "Get the errors and warnings in a file: from its language server when one is running, otherwise from the language's own checker (a compiler or linter) when one is installed. It says so when neither is available. write and edit report new errors from a running language server; call this when they said nothing about the file, or for a file you did not just change.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to the file to check" }
                },
                "required": ["path"]
            }
        }),
        serde_json::json!({
            "name": "lsp",
            "description": "Code navigation and checks through the file's language server: goToDefinition, goToTypeDefinition, findReferences, goToImplementation, hover (type and docs), symbols (a file's outline, or with query a search across the workspace), diagnostics (errors for one file, waiting for the server), status (which servers run) and capabilities (what this file's server can do). Choose it when text search is ambiguous (an overloaded or common name, a method on a specific type). line and column are 1-based, as shown by read; put the column on the symbol. Needs a language server for the file type on PATH; read-only.",
            "parameters": {
                "type": "object",
                "properties": {
                    "operation": { "type": "string", "enum": ["goToDefinition", "goToTypeDefinition", "findReferences", "goToImplementation", "hover", "symbols", "diagnostics", "status", "capabilities"] },
                    "path": { "type": "string", "description": "File containing the symbol, absolute or relative to the workspace (any file of the language for a workspace symbol search; not needed for status)" },
                    "line": { "type": "number", "description": "1-based line (goTo*, findReferences, hover)" },
                    "column": { "type": "number", "description": "1-based column (characters); or give symbol instead" },
                    "symbol": { "type": "string", "description": "The name on that line, instead of a column; name#2 for its second occurrence" },
                    "query": { "type": "string", "description": "symbols: search the whole workspace for this name instead of listing the file" }
                },
                "required": ["operation"]
            }
        }),
        serde_json::json!({
            "name": "lsp_edit",
            "description": "Edits made through the file's language server, which knows the language: rename (a symbol everywhere, with apply=false to preview), rename_file (a file, updating what imports it), code_actions (list the quick fixes and refactors at a position, then apply one with apply_action=<number>), format (the file as its formatter would), check (run the project's checks) and reload (restart this workspace's servers). Every file it changes must be inside the project, and nothing is changed unless all of them can be. Choose it over edit when the change is a rename or a refactor that touches several files. line and column are 1-based, as shown by read; put the column on the symbol, or give symbol instead. Needs a language server for the file type on PATH.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["rename", "rename_file", "code_actions", "format", "check", "reload"] },
                    "path": { "type": "string", "description": "The file, absolute or relative to the workspace (not needed for check or reload)" },
                    "line": { "type": "number", "description": "1-based line (rename, code_actions)" },
                    "column": { "type": "number", "description": "1-based column (characters); or give symbol instead" },
                    "symbol": { "type": "string", "description": "The name on that line, instead of a column; name#2 for its second occurrence" },
                    "new_name": { "type": "string", "description": "rename: the new name" },
                    "apply": { "type": "boolean", "description": "rename: false lists what would change and changes nothing (default true)" },
                    "new_path": { "type": "string", "description": "rename_file: where the file goes" },
                    "end_line": { "type": "number", "description": "code_actions: end of a selection" },
                    "end_column": { "type": "number", "description": "code_actions: end of a selection" },
                    "apply_action": { "type": "number", "description": "code_actions: the number of the action to apply, from the list" }
                },
                "required": ["action"]
            }
        }),
        serde_json::json!({
            "name": "job_output",
            "description": "Read a background job: output since the previous read for stream jobs, or the result of a finished final-output job.",
            "parameters": {
                "type": "object",
                "properties": {
                    "job_id": { "type": "string", "description": "Job id returned by the tool that started the background work." },
                    "wait": { "type": "boolean", "description": "Block until the job finishes or the timeout expires; a timed-out wait leaves the job running. Defaults to false." },
                    "timeout_ms": { "type": "number", "description": "Max wait in milliseconds with wait: true. Default 30000, at most 600000." }
                },
                "required": ["job_id"]
            }
        }),
        serde_json::json!({
            "name": "job_list",
            "description": "List your background jobs (running and finished) with their ids, kinds, and statuses.",
            "parameters": { "type": "object", "properties": {} }
        }),
        serde_json::json!({
            "name": "job_kill",
            "description": "Request cancellation of a running background job.",
            "parameters": {
                "type": "object",
                "properties": {
                    "job_id": { "type": "string", "description": "Job id returned by the tool that started the background work." },
                    "reason": { "type": "string", "description": "Optional short reason, recorded in the log and forwarded to the job." }
                },
                "required": ["job_id"]
            }
        }),
        serde_json::json!({
            "name": "terminal_open",
            "description": "Create a persistent terminal session. Use this for shell or REPL state that must survive across tool calls.",
            "parameters": {
                "type": "object",
                "properties": {
                    "type": { "type": "string", "description": "Terminal backend type, \"shell\"." },
                    "name": { "type": "string", "description": "Optional display name such as \"main\" or \"gdb\"." },
                    "cwd": { "type": "string", "description": "Folder inside the project to start in." }
                },
                "required": ["type"]
            }
        }),
        serde_json::json!({
            "name": "terminal_send",
            "description": "Send text to a persistent terminal. By default Enter is submitted and the call waits for output silence, timeout, or session exit.",
            "parameters": {
                "type": "object",
                "properties": {
                    "sessionId": { "type": "string", "description": "Terminal session id returned by terminal_open or terminal_list. Not needed when only one is open." },
                    "text": { "type": "string", "description": "UTF-8 text to write to the terminal." },
                    "submit": { "type": "boolean", "description": "Submit Enter after text (default true). Set false for control characters or incomplete REPL input." },
                    "run_in_background": { "type": "boolean", "description": "Return a job id immediately; collect with job_output or stop with job_kill." }
                },
                "required": ["text"]
            }
        }),
        serde_json::json!({
            "name": "terminal_read",
            "description": "Read a bounded page of retained output from a persistent terminal without sending input.",
            "parameters": {
                "type": "object",
                "properties": {
                    "sessionId": { "type": "string", "description": "Terminal session id returned by terminal_open or terminal_list." },
                    "offset": { "type": "number", "description": "Newest-relative line offset (default 0)." },
                    "count": { "type": "number", "description": "Requested line count (default 500)." }
                },
                "required": ["sessionId"]
            }
        }),
        serde_json::json!({
            "name": "terminal_signal",
            "description": "Send an allowed signal to what is running in a persistent terminal.",
            "parameters": {
                "type": "object",
                "properties": {
                    "sessionId": { "type": "string", "description": "Terminal session id returned by terminal_open or terminal_list." },
                    "signal": { "type": "string", "enum": ["SIGINT", "SIGTERM", "SIGKILL", "SIGTSTP", "SIGHUP"], "description": "SIGINT works everywhere; to end the shell use terminal_close." }
                },
                "required": ["sessionId", "signal"]
            }
        }),
        serde_json::json!({
            "name": "terminal_close",
            "description": "Close one persistent terminal and end what runs in it.",
            "parameters": {
                "type": "object",
                "properties": {
                    "sessionId": { "type": "string", "description": "Terminal session id returned by terminal_open or terminal_list." }
                },
                "required": ["sessionId"]
            }
        }),
        serde_json::json!({
            "name": "terminal_list",
            "description": "List your persistent terminal sessions.",
            "parameters": {
                "type": "object",
                "properties": {},
                "required": []
            }
        }),
    ]
}
