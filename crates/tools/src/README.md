# tools/src

What the agent's tools are made of, by domain.

**The tool box**
- `lib.rs`: `Toolbox`, the list of tools the model sees (and which are offered on a given step).
- `grep.rs`: the `grep` tool and its options.
- `builtin.rs`: the `Tool` trait, `ToolResult` (`ok`, `error`, `failure`), and the read-and-search tools. `schemas.rs`: the model-facing definitions of those. `validate.rs`: arguments are checked against a tool's schema before it runs.
- `simple.rs`: `shell`, `write` and `edit`, kept inside the project folder. `simple/patching.rs`: what `edit` and `write` do to the text (several edits at once, replace all, the account of what changed, keeping line endings).
- `results.rs`: a result too big for the model is kept aside and read back in pieces. `secrets.rs`: the shapes of private keys and well-known tokens are hidden from every result first.
- `economy/`: fewer turns and smaller results: compact command output, source around a failure, outlines, a shared byte budget; see its README. `read_many.rs`: `read` with several files, an outline or symbols. `simple/verify.rs` and `simple/near.rs`: `edit`'s `verify` check and its "where is the text really" errors.
- `terminal/`: persistent shells and the `terminal_*` tools; see its README.
- `jobs/`: background jobs and the `job_*` tools; see its README.
- `confinement.rs`: the standing sandbox mode `shell`, `write` and `edit` are held to.
- `workdir.rs`: the directory relative paths and commands start from, shared by the toolbox, `shell` and `run_code`; moved with the `working_directory` tool and kept inside the project.
- `present.rs` (hand files to the user), `run_code.rs` (programs that call the read-only tools) and `ptc/` (the program runtime under it).
- `skills.rs`: skills and plugin commands in the Claude Code format (`SKILL.md` folders, plugin `skills` and `commands`) found under given roots, and a skill's body.
- `tidy.rs`: makes a call fit its schema when only one thing can be meant (a blank optional argument is left out, `"3"` is read as 3), before it is checked, approved and run; and the optional `why`.
- `on_demand.rs`: which tools the model is shown (the `lean`, `standard` and `full` profiles), the groups the rest are in, and `more_tools`, which opens one. A new tool goes in a group unless most work needs it.
- `skill_index.rs`: every skill found in the fixed list of folders, kept in memory, saved to `~/.viv/agent/skills-index.json`, rebuilt in the background; the workspace's own skills are read each time. `skill_search.rs`: the ranked search over a prebuilt word index (names, descriptions, categories, one wrong letter forgiven) and the categories; no model is called.
- `skill_tool.rs`: the `skill` tool (find by words, load by exact name as `<skill_content>`), and the list of skills switched off in Settings (`~/.viv/agent/skills-off.json`). A skill marked `disable-model-invocation` is not offered.

**Platform glue**
- `host.rs`: what the tools need from the app (`~/.viv` paths, settings, trust, current thread). `proc.rs`: starting programs without a console window, and ending a process tree.
- `project/`: the project's dev server, and "open in" editors and browsers.

**Folders by domain** (each has a README): `browser`, `computer` (the two MCP servers for the web and the desktop), `code` (repository tools, checks, semantic search), `connections` and `mcp` (apps and servers the agent can use, and their sign-in), `dap` (debugging), `lsp` (language servers: navigation in `lsp/nav.rs`, diagnostics, edits), `files` (documents, the document designer, the write guard, Office to PDF), `git`.

**Tests**: next to what they test. `testing.rs` holds the one helper the tests share (a fresh scratch folder).
- `tuning/`: tools that tune their own wording and argument names from recorded mistakes, inside a fence; see its README.
- `reflect/`: notes on how the computer and browser tools were used, the advice a model drew from them, and the browser's merged skill file; see its README.
- `pack.rs`: compressed (zstd) files, written atomically; shared by the notes, the archived threads and the training records.
- `pictures.rs`: where a tool leaves a picture it saw (the screen) for the agent loop to show the model; a tool result is text only.
