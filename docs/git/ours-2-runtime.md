# Survey 2: Vivianne's own runtime code for changes, source control, review and edit history

Slice: the 53 files in the manifest, all under `crates/runtime/src/`. Read in full. Every claim cites a file:line that was read.
Feature IDs use the `V2-` prefix. Other slices are not covered here. Paths are relative to the repository root `Vivianne.rs-history`.

Purpose for the port: this is Vivianne's existing code for "what changed", "source control", "pull request review" and "edit history". The GitHalo port must reuse, replace or connect to it. Nothing in this slice draws UI. The UI lives in `crates/host` (named where it consumes this code).

## 1. What this slice does

Four subsystems, all in `runtime`:

1. **changes** (`changes/`): per-run record of which files a run changed, with line counts, and on-demand line diffs. Uses git snapshots in a private index and object folder, plus whole-file copies around file-tool edits. The summary is per conversation (`Recorder`).
2. **source_control** (`source_control/`): settings (all projects or one), detection of git, jj, gh and other host tools, installing them with winget or Homebrew, agent credit-line stripping, and squash merge or auto-merge of GitHub pull requests with a Vivianne-written message.
3. **review** (`review/`): a second model reviews a pull request, or the uncommitted changes of a folder. Read-only subagent, findings parsed and sent back to the author thread. Also a secret and debug-line scan of uncommitted changes.
4. **edits** (`edits/`): the edit history. Every change to project files, with cause (tool, run, unclear, outside), kept under `~/.viv/agent/edit-history/`. Provides a timeline of moments, undo, a plan-to-go-back, "what ran after the last edit" facts, a folder watcher, and cross-process run markers.

```mermaid
flowchart TD
  subgraph changes
    REC[Recorder per conversation] --> GIT_C[git: private snapshot, diff-tree, check-ignore]
    REC --> CAP[capture: whole-file copies in temp]
    REC --> CMP[compare: line diff with deadline]
  end
  subgraph source_control
    SET[settings: all + per project] --> MERGE[merge: GraphQL squash / auto]
    MERGE --> CRED[credits: strip agent lines, draft message]
    DET[detect: tool probes] --> INST[install: winget / brew]
    WRI[writing: model + conventions + template]
  end
  subgraph review
    RUN[run: read-only reviewer subagent] --> PROMPT[prompt: cut diff, fence, mask]
    RUN --> FIND[findings: parse, locate]
    LOC[local: uncommitted changes] --> SCAN[scan: secret and debug kinds]
    RSTORE[store: reviews, links, local.json]
  end
  subgraph edits
    REC2[record: Turn around tool calls] --> PROJ[project: what counts as change]
    PROJ --> STORE[store: log.jsonl + blobs]
    PROJ --> GUARD[guard: what may be read]
    PROJ --> ATTR[attribution: Tool / Run / Unclear / Outside]
    STORE --> TL[timeline: moments] --> UNDO[undo, plan]
    WATCH[watch: folder events] --> PROJ
    RUNS[runs: cross-process markers] --> PROJ
  end
  AGENT[agent.rs] --> REC
  AGENT --> REC2
  AGENT --> RUN
  HOST[crates/host: Changes, Reviews, Source tabs] --> SET
  HOST --> RSTORE
  HOST --> TL
```

---

## 2. Files

### changes/mod.rs (45 lines)
Purpose: module root; the list of file-writing tools and their path arguments.
- `EDITING_TOOLS` (21-27): `write`, `edit`, `str_replace_editor`, `lsp_edit`, `convert_to_pdf`.
- `PATH_ARGUMENTS` (28): `path`, `file_path`, `filePath`, `output`, `new_path`.
- `fn edited_paths(tool, arguments) -> Vec<String>` (32-42): paths a call is about to change; empty for other tools.
- Re-exports `Recorder`, `ChangesSummary`, `FileDiff`, `Hunk`, `Limits`, `SnapshotIds`, `ChangedFile`.
- Callers: `runtime/src/agent.rs:1597` (edited_paths), `runtime/src/edits/record.rs:97`, `host/src/chat/*`, `cli/src/main.rs:159`, `remote/src/run.rs:76`, `remote/src/acp/host.rs:133`.

### changes/types.rs (126 lines)
Purpose: public data types and limits.
- `ChangedFile` (8-24): path, display, added, deleted, binary, oversized. camelCase JSON.
- `SnapshotIds` (28-31): before and after tree ids.
- `ChangesSummary` (36-49): turn, cwd, files (capped), total, added, deleted, snapshot.
- `Hunk` (54-60), `FileDiff` (65-81): `Text {hunks, coarse}`, `Binary`, `Oversized`.
- `Limits` (85-96): `timeout_ms` 30000, `output_max_bytes` 8 MiB, `max_files` 500, `max_file_bytes` 2 MiB, `diff_timeout_ms` 100 (defaults 98-108). `validate` (112-125) rejects zero.
- Callers: `runtime/src/config.rs:201-262` (limits from settings), `host/src/panels/work.rs:6`, `host/src/chat/controller.rs:15`.

### changes/capture.rs (138 lines)
Purpose: whole-file copy of a path, content-addressed by SHA-256, in the recorder's temp folder.
- `Capture` enum (13-20): `Absent`, `Oversized`, `File {file, binary}`.
- `capture_file(absolute, directory, max_bytes)` (24-66): reads at most cap+1 bytes; stores copy as `<sha256>`; binary if a NUL in first 8000 bytes (BINARY_PROBE_BYTES, line 9).
- `same_capture` (71-77): absent=absent, same stored file, never for oversized.
- Callers: `recorder.rs:178, 457`.

### changes/compare.rs (199 lines)
Purpose: line comparison of two texts with a deadline.
- `Comparison` (14-19), `terminated` (22-28), `lines` (31-37).
- `compare_text(before, after, timeout_ms)` (42-114): `similar` line diff, 3 context lines, hunks with 1-based starts. If past the deadline and texts differ, returns one coarse hunk that replaces all lines (81-100).
- Callers: `recorder.rs:254, 548`.

### changes/numstat.rs (102 lines)
Purpose: parse `git diff-tree --numstat -z`.
- `Entry` (5-12): path, old_path (rename), added, deleted, binary.
- `parse(output)` (16-59): NUL-terminated records; rename records have empty path then old and new. Error on truncated or malformed output.
- Callers: `git.rs:368`.

### changes/git.rs (435 lines)
Purpose: all git calls for snapshots. Uses a private index file and a private object folder with the repository's object store as read-only alternate. The repository's own index, refs and work tree are never written.
- `RunResult` (19-25), `RunOptions` (29-35), `Runner` (39-42).
- `Runner::run(cwd, args, options)` (46-113): spawns through `vivianne_tools::proc::git(true)` with `no_ext_diff`; env `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `LC_ALL=C`; `kill_on_drop`; stdout capped (8 MiB default), rest drained; stderr tail 16 KiB (STDERR_TAIL_BYTES line 15); whole call under `tokio::time::timeout`.
- `ok` (117-123): non-zero exit becomes an error with stderr.
- `Workspace` (127-138): root, git_dir, scratch, env, excludes.
- `locate(git, cwd, scratch)` (142-204): `rev-parse --show-toplevel --absolute-git-dir --git-path objects`; exit 128 with "not a git repository" means none.
- `snapshot_tree` (208-265): copies the repo's index to a scratch index, `git add --all --ignore-errors` (exit 1 tolerated), `write-tree`. Removes scratch index afterwards.
- `TreeBlob` (269-272), `literal_env` (274-278), `tree_blob` (281-315): `ls-tree -z -l tree -- path` with literal pathspecs.
- `blob_text` (318-341): `cat-file blob oid` with cap; truncated is an error.
- `diff_trees` (344-369): `diff-tree -r -M -z --numstat before after`; equal trees return empty.
- `gitlink_paths` (373-392): `ls-files -z --stage`, entries starting `160000 `.
- `ignored_paths` (396-425): `check-ignore -z --stdin`; exit 1 means none ignored.
- `available` (429-435): `git --version`, 5 s.
- Callers: `recorder.rs` only.

### changes/paths.rs (173 lines)
Purpose: path normalisation and display forms.
- `to_posix` (7-9), `is_inside` (13-15, component-wise `starts_with`), `plain` (18-24, strips `\\?\`), `canonical_path` (30-48, resolves through nearest existing ancestor), `temporary_roots` (52-63, `/tmp` and `temp_dir`), `is_temporary_path` (67-69), `home_dir` (73-78, USERPROFILE or HOME), `relative` (81-93), `display_path_of` (97-105: relative, `../`, `~/`, or absolute), `durable_path_of` (109-115).
- Callers: `recorder.rs`, `git.rs`.

### changes/recorder.rs (596 lines)
Purpose: one conversation's recorder. Baseline snapshot at run start, whole-file capture before each file-tool edit, end snapshot and comparison at run end. Summaries kept per turn until the recorder is dropped. All of it runs under one async `Mutex<Inner>`.
- `Paths` (24-28), `Repository` (32-34), `Baseline` (38-41), `Source` (45-54: `Snapshot`, `Absent`, `File`), `Sources` (59-62), `Refusal` (65-68), `Record` (70-73), `BaselineState` (75-81), `RunState` (84-89), `Inner` (97-105), `Listed` (91-94).
- `Recorder` (108-113): cwd, limits, git runner, mutex.
- `Recorder::new(cwd, limits)` (129-140).
- `start(turn)` (144-159): takes baseline; a failure becomes `Failed` (run records nothing).
- `capture(path)` (162-192): skips a path already captured this run; copies into `scratch/captures`.
- `finish()` (196-206): `record` then returns the summary.
- `summary(turn)` (209-216), `latest()` (219-225).
- `diff(turn, index)` (228-267): reads both sides, compares, returns `FileDiff`. Index past cap is unknown.
- `scratch(inner)` (277-288): creates `temp_dir()/viv-changes-<uuid>` once.
- `baseline` (290-306), `locate` (309-325; caches only a found repository).
- `read_side` (328-353): file read or blob read, size checked.
- `record` (355-504): diffs baseline tree with end tree; for each captured file not covered by git, compares copies; excludes gitlinks (432-435); uses `check-ignore` to decide coverage (437-443); sorts by display; truncates to `max_files`; supersedes an earlier empty record of the same turn (477-479).
- `compared` (508-568): oversized or binary captures listed without counts; text compared.
- `Drop` (571-577): removes scratch folder.
- `changed_file` (587-596).
- Callers: `runtime/src/agent.rs:145, 757, 764, 895`; `host/src/chat/session.rs:124`; `host/src/chat/setup.rs:261`; `cli/src/main.rs:159`; `remote/src/run.rs:76`; `remote/src/acp/host.rs:133`.

### changes/tests.rs (380 lines)
Purpose: tests against real repositories. Covers counts, untouched repository, renames, ignored files, no-git folders, scratch exclusion, binary and oversized, cap, nested folders, supersede, drop cleanup, tool path extraction, limits.
- Helpers: `git` (7-19), `temp` (21-28), `repo` (31-41), `recorder` (43-45), `names` (47-49).
- Test names map to V2-001 to V2-027 below.

### source_control/mod.rs (9 lines), README.md (4 lines)
Module list: credits, detect, install, merge, settings, writing. README describes the same.

### source_control/detect.rs (182 lines)
Purpose: which version control and host command-line tools exist, and who is signed in.
- `Probe` (9-18), `VERSION_CONTROL` (20-35): Git (used), Jujutsu (used).
- `HOSTS` (37-87): GitHub (used, `gh auth status`), GitLab, Forgejo, Gitea, Azure DevOps, GitCafe, Cursor Origin (not used).
- `Found` (90-96), `program` (98-105: `az.cmd` on Windows), `run` (107-119: 8 s limit, stdout plus stderr on success), `account` (122-128: line with "Logged in to", never a token line), `probe` (130-146), `all` (149-154: all probes at once).
- Callers: `host/src/settings/source_control/tools.rs:89`.

### source_control/install.rs (312 lines)
Purpose: install a missing tool with winget (Windows) or Homebrew (macOS). Fixed package ids only. One install at a time.
- `Manager` (13-16), `program` (19-24), `package(manager, name)` (29-45): fixed ids, for example `Git.Git`, `GitHub.cli`, `jj-vcs.jj`, `brew git`.
- `Plan` (49-53), `of` (57-63), `args` (65-81: winget with `--silent --disable-interactivity --accept-source-agreements --accept-package-agreements`), `command` (85-87), `terms` (91-100: says installing accepts the license).
- `expand` (104-123), `registry_value` (126-138), `merged` (141-149).
- `command(program)` (151-157): tokio command, stdin null, `kill_on_drop`, no console window on Windows.
- `search_path` (160-185): current PATH, plus registry Path values (HKLM and HKCU), plus `%LOCALAPPDATA%\Microsoft\WinGet\Links`; on macOS adds `/opt/homebrew/bin:/usr/local/bin`.
- `manager()` (188-202), `tail` (205-212: last 4 meaningful lines), `ran` (214-232: 600 s limit, error text).
- `BUSY` (234), `Turn` guard (236-242), `install(plan)` (248-268): runs manager; for Azure DevOps also `az extension add --name azure-devops`.
- Callers: `host/src/settings/source_control/tools.rs:89, 114-118`.

### source_control/credits.rs (254 lines)
Purpose: remove agent co-author lines and footers; keep people; draft a squash message.
- `AGENTS` (5-11): five known agent addresses, compared whole. `FOOTERS` (14-17): two Claude Code footers.
- `co_author` (22-30), `is_agent` (32-34), `Stripped` (38-43), `strip(message)` (48-73): removes agent trailers and footers, collapses blank lines, returns people.
- `Commit` (77-83), `Squash` (87-98), `Draft` (102-106), `mail_of` (108-113), `draft(squash)` (118-182): headline `title (#n)`; title from PR or single commit; body from PR body, commit messages, or blank per repository settings; co-authors deduplicated by mail; the merger is excluded.
- Callers: `merge.rs:115, 146`; `host/src/source/merge.rs:73` (type).

### source_control/merge.rs (207 lines)
Purpose: read a PR and squash-merge or auto-merge it through GitHub GraphQL with Vivianne's message.
- `PAGES` (12): 3 pages of 100 commits.
- `allow_github` (15-21), `github_switch(cwd)` (24-26): refuses when the project's GitHub switch is off.
- `Prepared` (30-37): id, head sha, draft, `left_alone` reason.
- `get` (47-49), `graphql` (51-65: GraphQL `errors/0/message` becomes an error), `commit` (67-74).
- `prepare(cwd, number)` (80-130): REST repo, pull, user, commits; GraphQL `isMergeQueueEnabled`; `left_alone` for merge queue, or when pull has a `stack` field (114-115).
- `MERGE` (132) and `AUTO` (133) mutations. `input` (135-142): `mergeMethod SQUASH`, `expectedHeadOid`, and `commitHeadline` and `commitBody` only if not left alone.
- `after(message)` (145-152): "Merged." or a count of agent lines GitHub kept.
- `merge(cwd, prepared, auto)` (158-174).
- Callers: `host/src/source/merge.rs:34, 67`; `host/src/source/overview.rs:215-216`.

### source_control/merge_tests.rs (15 lines)
Tests: with GitHub off, merges are refused; with it on, allowed.

### source_control/settings.rs (228 lines)
Purpose: source-control settings. One layer for all projects, one per project. A project keeps only what it overrides.
- `Pick` (11-15), `ReviewThread` (18-26: `author` default, or `new`), `Writing` (29-36: `conventions` default, or `plain`).
- `Layer` (40-61): optional `remove_agent_credits`, `writing`, `follow_templates`, `writer` (`Option<Option<Pick>>`), `reviewer`, `automatic_review`, `review_thread`, `github`, `review_guides`.
- `Effective` (65-75), `All` (78-83), `effective(project)` (87-106): defaults `remove_agent_credits=false`, `follow_templates=true`, `github=true`, `review_guides=false`, `automatic_review=false`.
- `change(project, f)` (109-120): forgets a project layer that becomes empty.
- `project_key(folder)` (125-135): project id from `crate::projects::list()`, else normalised path (lowercase on Windows).
- `file()` (149-153): `~/.viv/agent/source-control.json`. `load()` (156-161): returns defaults on any read or parse error (161).
- `effective(folder)` (165-167), `github_allowed(folder)` (171-177), `update(project, change)` (183-191): atomic write under a process-wide mutex.
- Callers: `merge.rs`, `review/*`, `host/src/source/github.rs:65, 76`, `host/src/source/merge.rs:33`, `host/src/source/review.rs:102`, `host/src/suggest.rs:20`, `host/src/settings/source_control/mod.rs`.

### source_control/writing.rs (104 lines)
Purpose: what the commit and PR writer model is told: the project's last 20 commit subjects, and the PR template.
- `MOST_TEMPLATE` (11) 8000 chars. `TEMPLATES` (14-21): six locations.
- `model(settings)` (27-41): the chosen writer model, else the app's selected provider and model (`vivianne_providers::env::selection`).
- `template(root)` (45-51), `said` (54-65), `guidance(root, settings, pr)` (68-78): runs `git log -n20 --no-merges --format=%s`.
- Callers: `host/src/suggest.rs:21, 25`; `review/guide.rs:30`.

### review/mod.rs (16 lines), review/README.md (3 lines)
Module list: author, findings, guide, local, prompt, run, scan, store.

### review/author.rs (159 lines)
Purpose: which conversation opened a PR, and whether two model ids are the same model.
- `PullRef` (7-10): repo, number.
- `creates(command)` (13-22): `gh pr create` or `gh api .../pulls` with `-f title`/`-F title`.
- `address(text)` (25-52): first `github.com/owner/name/pull/N` in output.
- `created_by(call, output)` (56-61): only a `shell` call whose result gives an address.
- `opened(history, pull)` (65-76): a call in the history, with a non-failed result, that created this PR. A mention is not evidence.
- `bare` (79-86), `same_model` (90-92): strips maker prefix and `:variant`, lowercases.
- Callers: `run.rs:16, 63, 252, 383`; `runtime/src/agent.rs:1661` (via `opened_by_tool`).

### review/findings.rs (271 lines)
Purpose: read a reviewer's answer and place findings.
- `Severity` (9-15: High, Medium, Low, Unsorted), `label` (19-26).
- `Finding` (30-35): severity, location, text. `NONE` (38): "NO DEFECTS".
- `header(line)` (40-55): `### [high] location`; `critical` maps to High, `minor` to Low.
- `parse(answer)` (62-104): empty answer is an error; no headers plus "NO DEFECTS" is empty; otherwise a free-form answer is kept as one Unsorted finding; sorted worst first.
- `Place` (108-111), `clean_path` (116-126: no absolute, no drive colon, no `..`, no spaces or control chars, max 300), `first_number` (128-132), `locate(location)` (138-153): shapes `p:12`, `p:12-20`, `p:12:5`, `p#L12`.
- `Finding::place` (158-160), `to_author` (165-167), `to_thread` (172-191): framed as claims to check, each text line quoted.
- `safe_path` (195-197).
- Callers: `run.rs:339, 353`; `host/src/source/review.rs`.

### review/guide.rs (35 lines)
Purpose: "review guide" (beta): one answer, no tools, explaining a PR to its reviewer.
- `SYSTEM` (11), `explain(events, folder, pull)` (15-35): refused when the project's guides switch is off; uses the writer model via `complete_background`.
- Callers: `host/src/source/review.rs:179`.

### review/local.rs (232 lines)
Purpose: review of the folder's uncommitted changes. Same reviewer, answer reader and store as PRs; asks nothing of GitHub.
- `MOST_NEW` (15) 200 new files; `MOST_NEW_BYTES` (17) 200 000.
- `pull_ref(folder)` (21-34): key `local:<lowercased path>`, number 0.
- `fingerprint(text)` (38-45): FNV-1a 64 bit, hex.
- `addition(path, content)` (48-64): a new file as a diff that adds all lines; a non-text file as binary.
- `changes(root)` (71-124): `git diff HEAD --no-renames`, or staged plus unstaged when there is no commit; plus untracked files from `ls-files --others --exclude-standard --full-name` (max 200), each read only if not withheld, is a regular file, and ≤200 000 bytes (symlinks never read).
- `marks(root)` (130-136): fingerprint per file. `scan(root)` (142-145): scan of all changes.
- `prepare(folder, only)` (148-179): cut diff; marks for shown files only.
- `start(folder, files, opened_in)` (185-200), `stop` (204-206), `running` (209-211), `review` (215-217), `out_of_date(review, now)` (221-228).
- Callers: `host/src/source/working.rs:33, 38, 64`; `run.rs:275`.

### review/local_tests.rs (85 lines)
Tests: fingerprint steady; secrets file never read or shown but change noticed; only ticked files read; out-of-date after edit; nothing uncommitted message; working-tree key kept apart.

### review/prompt.rs (222 lines)
Purpose: what the reviewer is shown.
- `MOST_DIFF` (6) 120 000 bytes. `LOCKS` (9-15). `Cut` (19-22).
- `name(section)` (24-27), `sections(diff)` (31-44): splits at `diff --git`.
- `holds_secrets(path)` (48-50): uses `secret_name` on the file name.
- `withheld(path)` (54-56): lock file or secret file.
- `cut(diff)` (60-78): drops withheld, binary and over-size files (named in `left_out`); masks secret-shaped text with `vivianne_tools::secrets::mask` (72).
- `Pull` (82-91), `fence` (94-100: a fence no line can close), `data` (104-116: title and body, first 4000 chars, fenced and labelled as data), `build` (119-144: asks for `### [high] path:line` blocks or `NO DEFECTS`).
- Callers: `run.rs`, `guide.rs`, `local.rs`, `scan.rs`.

### review/scan.rs (238 lines)
Purpose: what to look at before committing: debug statements and secret-shaped lines in added lines. Only places and kinds are kept, never text.
- `MOST` (13) 50 per kind. `Spot` (17-21), `Scan` (24-31).
- `PASSWORD` regex (33-35), `DEBUG` table (37-48: console.log, console.debug, debugger, dbg!, pdb.set_trace, breakpoint(), binding.pry, `.only(`, merge markers).
- `debug_kind` (50-62: skips comment lines), `secret_kind` (64-72: private key block, password regex, `vivianne_tools::computer::looks_like_secret`).
- `hunk_start` (75-83), `keep` (85-91), `scan(diff)` (95-154): skips lock and minified files; secret-named files are listed as a whole (line 1), except `.example` and `.sample`.
- Callers: `local.rs:142-145`.

### review/store.rs (225 lines)
Purpose: what is kept on disk for reviews.
- `Settings` (18-23): reviewer, automatic, thread. `Outcome` (27-30): `Findings` or `Failed`. `Review` (34-49): head, reviewer, thread, at, left_out, files (fingerprints), outcome.
- `WRITING` (52): process mutex. `folder()` (54-58): `~/.viv/agent/reviews/`. `read` (60-65) and `write` (67-74: temp file then rename).
- `LOCAL` (77) `"local:"`. `file_of` (80-86): `local.json` or `reviews.json`. `MOST_LOCAL` (89) 40.
- `settings(project)` (96-103), `set_settings(project, settings)` (109-120): writes to the project's layer only if it already has one.
- `put` (122-132), `get` (134-136), `link` (140-142), `set_link` (146-153), `review` (156-158), `set_review` (160-167), `trim_local` (170-182: keeps newest 40 by `at`).
- Callers: `run.rs`, `local.rs`, `host/src/source/review.rs:168`, `host/src/source/working.rs:37`.

### review/run.rs (470 lines)
Purpose: run a review as a read-only subagent on the reviewer model, registered under the thread that opened the PR.
- `LIMIT` (26) 900 s. `MOST_STEPS` (27) 30. `READ_ONLY` (29-30): "You can only read and search".
- `RUNNING` (35): static map of `(repo, number)` to handle; `Claim` (127-153) enforces one review per PR.
- `Request` (39-46). `SEARCHED` (49) 60 threads. `creator(folder, pull)` (54-67): saved link, else scan threads for a call that opened the PR; saves the link.
- `place(mode, opened_in)` (70-77): reuse author thread or start a new one.
- `new_thread` (80-103): saves an empty thread in Ask mode.
- `running` (114-116), `stop` (119-124: kills handle with "stopped on the Reviews page").
- `Reviewing` spawner (158-184): provider `local` maps to `openai` (161-165); `Toolbox::reviewing`; max steps 30; mode Plan; `READ_ONLY` section.
- `author_model` (187-191), `text` (193-199).
- `change(folder, pull)` (205-231): GitHub PR JSON and diff; `cut`; local HEAD.
- `start` (237-239), `start_with(request, local)` (246-363): reviewer must be chosen; refuses same model as author; `place`; claim; diff or local prepare; creates thread; `Confinement` ReadOnly; `orchestration::start`; spawned task waits up to LIMIT, then stores review. Timeout gives "took more than 15 minutes".
- `now()` (365-369).
- `opened_by_tool(thread, folder, author, call, output)` (373-425): called by `agent.rs:1661` after a successful tool call; saves link; starts automatic review when enabled, GitHub allowed, no review yet. A failed automatic start is stored as a Failed review.
- Tests (427-470): place rules; reviewer tools are all Plan-allowed and exclude shell, write, edit, lsp_edit, task, run_code, debug and any `mcp__` tool; claim blocks a second review.

### review/store.rs and review/run.rs: UI
None in this slice. Host consumers: `host/src/source/review.rs` (lines 102-179), `host/src/source/working.rs` (33-64), `addon/src/repository.rs:199, 205`.

### edits/mod.rs (53 lines), edits/README.md (30 lines)
Module list and re-exports (`Recording`, `attach`, `Turn`, `Store` types, `moments_since`, `undo`, `plan_since`, `after_last_edit`, `uncommitted`, `Watching`, `NOISY`). `test_git` (37-53) for tests.
README: "Kept on this computer only, one per repository, under `~/.viv/agent/edit-history/`." Failures are logged and never fail a run.

### edits/guard.rs (139 lines)
Purpose: which files may be read into history, and which folders may have one.
- `ASKED` (10) 200 names per `check-ignore`. `SKIPPED` (12-22): `.git`, `target`, `node_modules`, `.ssh`, `.aws`, `.gnupg`, `.kube`, `.azure`, `.viv`.
- `WALK_MOST` (25) 5000 entries. `walk(root)` (28-53): non-repository folder walk; links never followed.
- `secret_name(name)` (56-74, `pub(crate)`): `.env*`, `.pem`, `.key`, `.p12`, `.pfx`, `.jks`, `.keystore`, `id_rsa`, `id_ed25519`, `.netrc`, `.npmrc`, `.pypirc`, `credentials`, `credentials.json`, `secrets.json`. Used by review too.
- `too_broad(root, home)` (77-79): a drive root, home, or a folder above home.
- `leaves(root, name)` (82-96): a path through a symlink or into a nested repository.
- `ignored(root, names)` (99-109): `check-ignore`; exit 0 or 1 accepted.
- `readable(root, repository, never, names)` (113-139): drops `.git`, `never` folders, leaves; outside a repository also drops SKIPPED parts and secret names; inside a repository drops git-ignored names.
- Callers: `project.rs:15, 180`.

### edits/attribution.rs (79 lines)
Purpose: who a change is put down to.
- `Seen` (8-19): `Tool`, `BeforeTool`, `RunStart`, `DuringRun`, `Watched`.
- `Verdict` (22-28): `Record(Source)`, `Note`, `Leave`.
- `verdict(seen, turns, as_committed)` (33-47): Tool to Tool; watched while a run works to Leave; committed to Note; otherwise Outside, Unclear (more than one run) or Run.
- Table test (54-78).

### edits/git.rs (75 lines)
Purpose: git with a 30 s limit for history reads.
- `LIMIT` (10) 30 s. `run(dir, args, input)` (13-15), `run_within` (17-56): `vivianne_tools::proc::git_std(true)`; `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`; stdout read on a thread with no size cap (line 44-48); kill on timeout.
- Callers: `project.rs` (git, check-ignore, rev-parse, status, cat-file), `guard.rs:102`.

### edits/project.rs (514 lines)
Purpose: one project's history: which files count, what they held, and the rule for a change.
- `SWEEP_MOST` (21) 500 changes per sweep. `UNSETTLED` (24) 2 s. `NOTED` (26) `"noted"` marker.
- `git` (29-32), `git_path` (34-43), `key_of(folder)` (48-58): SHA-256 of the repository's common git dir (worktrees share), else the folder.
- `real(path)` (61-67).
- `Project` (69-82): root, repository flag, store, `never`, sweep cap, `stats` (size and time per file), `all_noted`.
- `open(folder)` (97-100): history at `~/.viv/agent/edit-history/<key>`.
- `open_at(folder, history, limits)` (106-158): refuses a repository git cannot describe (114-116) and too-broad folders (120-122); a new repository notes what is already uncommitted (141-144); a plain folder walks and notes every file once, writing `noted` (145-156).
- `note_unknown` (161-177), `readable` (179-181), `candidates` (184-205: `git status --porcelain -z --no-renames --untracked-files=all`, or a walk).
- `entries` (211-214, test only), `with_entries` (216-218), `newest` (220-222), `root` (225-227), `keep` (230-232), `record_undo` (235-244: `Source::Outside`, no origin).
- `read` (248-250), `knows_under` (253-261), `name_of(path)` (265-295: canonical, inside project, both spellings readable).
- `now(name)` (298-306: `std::fs::read` of the whole file, line 301). `committed(name)` (309-320: `cat-file --filters HEAD:name`). `unchanged_in_git` (323-330: `status --porcelain -- name`).
- `runs_dir` (333-341), `mark` (344-347), `turns` (353-356).
- `take_in` (360-391): verdict first, then stat cache (skipped for Tool edits), then `read_in`.
- `read_in` (393-432): compares with last known; `may_be_old` guard for plain folders; origin kept only for Tool and Run.
- `observe(path, seen, origin)` (438-448), `before(path)` (455-470: records gap, then notes the current content), `sweep(seen, origin)` (478-509: candidates plus known files, up to 500 entries).
- Callers: `record.rs` (begin, before, after, sweep, drop), `watch.rs` (take), `undo.rs` (name_of, keep, record_undo, read, root), `read.rs`.

### edits/project_tests.rs (402 lines)
Tests: committed file edits start from commit; checkout is not an edit; restored files; sweep finds new, changed and removed files and never ignored ones; between-call change is Outside; outside paths left alone; worktrees share history; ignored-later file not read; linked folder never read through; nested repository left to its own rules; plain folder keeps no secrets; too-broad rule; sweep cap; stat cache; no-git sweep; noting finishes once; known folders.

### edits/record.rs (363 lines)
Purpose: recording from the agent loop: a `Turn` per run, wrapping each tool call.
- `CHANGES_MORE` (20) `lsp_edit`. `PROMPT_MOST` (22) 120 chars.
- `Shared` (25-29): folder and one `Project` opened lazily (`OnceLock`). `OPEN` (31): weak map by folder, so one history per process.
- `Recording` (35-41): shared, folder, optional `Within`. `Within` (45-48): origin and owner for subagents.
- `Running` (59-61), `CURRENT` (63-65, task-local), `current()` (70-72).
- `Turn` (76-83): recording, within, running marker, looking task.
- `around(tool, args, work)` (96-120): looks at prior command changes first for edit tools; before-capture of edited paths; runs work within `CURRENT`; after-observe; for commands and `lsp_edit` spawns a background sweep.
- `looked` (123-127), `end` (129-134), `finish` (137-143: sweep then drop marker).
- `Drop for Turn` (146-162): unfinished runs sweep on a new OS thread.
- `lasting(error)` (165-167): IO errors may pass; others are final.
- `origin_of(thread, history)` (170-187): first non-empty line of the last typed message, masked, 120 chars; turn number from `vivianne_context::time::turn_of`.
- `for_folder(folder)` (193-210), `never` (213-215), `of` (219-228, test), `turn(thread, history)` (232-249), `folder` (253-255), `is_running` (259-263, test), `project()` (267-282: opens once), `blocking` (285-298: `spawn_blocking`), `paths` (300-302), `begin_as` (305-310), `join` (313-316), `before` (324-333), `after` (336-345), `sweep` (348-352).
- `attach(agent, folder)` (357-359): `agent.with_edits(...)`.
- Callers: `runtime/src/agent.rs:895`, `orchestration/coding.rs:259`, `orchestration/spawner.rs:187`, `orchestration/subagents.rs:403`, `cli/src/main.rs:164`, `host/src/app/mod.rs:62`, `host/src/chat/setup.rs:259`, `remote/src/acp/host.rs:137`, `remote/src/run.rs:81`, `host/src/panels/history/mod.rs:94`.

### edits/record_tests.rs (253 lines)
Tests: dirty-before-history not attributed; tool edit is the thread's, between-run edit is Outside; two runs make found changes Unclear; a turn's tool and command changes go to its message; subagent records into parent message; dropped turn still recorded; a second process's run is seen; background subagent keeps folder busy; history read in increments; error retry rule.

### edits/runs.rs (113 lines)
Purpose: cross-process markers that say which turns work in a folder. Each turn holds a locked file; a crashed one is cleared.
- `Marker` (11-14), `Drop` (16-24: unlock, then remove file).
- `owner()` (27-37): pid, counter, nanos. `mark(dir, owner)` (40-58: created under the history lock). `working(dir)` (62-87): counts distinct owners holding locks, deletes unlocked markers.
- Callers: `project.rs:344-356`.

### edits/read.rs (78 lines)
Purpose: what the Changes page and sync ask of the history.
- `Timeline` (10-16): moments newest first and an `upto` token. `NoDiff` (19-26).
- `side(project, content)` (29-39). `moments_since(upto, most)` (47-66): None when nothing is newer than `upto`; otherwise recomputes all moments and truncates. `diff(changed)` (72-77): unified patch of one file.
- Callers: `host/src/panels/history/mod.rs:115`, `host/src/chat/controller/undo.rs:77`.

### edits/uncommitted.rs (98 lines)
Purpose: which files of a moment are still uncommitted. Pure: the caller gives git's dirty paths.
- `plain` (9-15), `uncommitted(moment, dirty_paths)` (21-39): exact match, or a dirty folder ending in `/` covers its files.
- Callers: none in this slice (for the Changes page in host; not found by grep here).

### edits/after.rs (135 lines)
Purpose: facts about what ran after the last edit in a turn. Never says "verified".
- `EDITS` (12) `write`, `edit`, `lsp_edit`. `SUMMARY_MOST` (14) 120. `FILE_ARGUMENTS` (16).
- `RanAfter` (20-26), `AfterEdits` (30-35).
- `summary(tool, args)` (37-57): shell command or file path, masked, first non-empty line, cut with an ellipsis.
- `after_last_edit(turn)` (63-93): calls after the last successful edit; failed flag from the matching result.
- `messages_of` (97-110), `after_edits_in(history, origin)` (116-122: refuses if the origin's prompt does not match), `after_edits_of(moment)` (128-131: loads the thread).
- Callers: exported from `edits/mod.rs:19`; host uses it on the Changes page.

### edits/after_tests.rs (193 lines)
Tests: failing test run after write; nothing after a write; turn with no write; only calls after last edit; failed edit does not count; long command cut and secrets masked; turn found by number and by its message.

### edits/attribution.rs: see above. Tests at lines 54-78.

### edits/plan.rs (250 lines)
Purpose: going back as a plan, per file, then writing only the chosen files.
- `Planned` (14-26): path, kind, changes, lines now and back, `blocked`. `Step` (30-33).
- `current_numbering(moments, thread)` (39-50): moments in order from the last turn-number restart (after compaction).
- `of_turn_on(moments, thread, turn)` (54-59), `by_path` (61-74), `lines` (76-84), `net` (87-95: first before to last after).
- `newest_turn(thread)` (102-109), `plan_since(thread, turn)` (116-147: blocked from `check` or from a missing kept side), `diff_since(thread, turn, path)` (153-163), `undo_paths_since(thread, turn, paths)` (168-195: newest to oldest change per file, each file independent).
- Callers: `host/src/chat/controller/undo.rs:116-117, 153, 207-208, 288, 532`.

### edits/timeline.rs (137 lines)
Purpose: entries gathered into moments.
- `SAME_STRETCH_MS` (9) 10 minutes. `Changed` (13-19): path, source, before, after (private). `Kind` (23-27), `Changed::kind` (31-37).
- `Moment` (41-50): id (first entry's number), source, origin, at_ms, files.
- `together(source, origin, at_ms, entry)` (53-61): same thread and turn; or no thread, same source, within 10 min.
- `moments(entries)` (64-109): newest first; a file changed and changed back is dropped.
- `least_sure` (112-118), `patch(path, before, after)` (121-133): unified diff, 3 lines of context, no deadline.
- Callers: `read.rs`, `plan.rs`, `undo.rs`, `uncommitted.rs`.

### edits/timeline_tests.rs (102 lines)
Tests: a message's changes as one moment with start and end; outside changes grouped by closeness, undone change left out; patch names file, new file from nothing; moment keeps id while growing.

### edits/undo.rs (166 lines)
Purpose: put a file back as it was before a moment.
- `Did` (12-19): `Restored`, `Removed`, `Recreated`. `Undone` (23-26). `UndoRefused` (30-43): `NoHistory`, `OutsideProject`, `ChangedSince`, `NotKept`, `Gone`, `Failed(String)`; messages (45-60).
- `failed` (62-64).
- `undo(file)` (73-97): writes the old bytes atomically (`vivianne_tools::files::guard::write_atomic_blocking`), or deletes; records an Outside change; never touches git.
- `check(file)` (103-110): the same checks, nothing written.
- `prepare(file)` (113-150): project present; path inside project and not a symlink; name matches; old content kept; current file must match `file.after`. Reads the current file with `std::fs::read` (line 140) and keeps it (`project.keep`, which writes a blob).
- `undo_moment(moment)` (155-161): each file's own answer.
- Callers: `host/src/chat/controller/undo.rs:82, 528-532`; `plan.rs`.

### edits/undo_tests.rs (262 lines)
Tests: modified file restored and undo recorded; created file removed and deleted file recreated; changed-afterwards refused; binary or not kept refused; outside path refused; link refused; a moment goes on past a refused file; plan lists files; only ticked paths written; blocked plan item; diff since turn.

### edits/store.rs (570 lines)
Purpose: the history on disk. Append-only `log.jsonl` (a header line, then entries and "seen" notes), and contents as `blobs/<sha256>`.
- `FORMAT` (16) = 2. `MOST_ENTRIES` (18) 20 000. `LOCK_WAIT` (20) 10 s (3 s in tests). `BINARY_PROBE` (22) 8000.
- `Limits` (25-39): `file_bytes` 2 MiB, `total_bytes` 500 MiB.
- `Error` (41-51): `Newer`, `Io`, `Damaged`, `Refused`.
- `Content` (56-68): `Absent`, `Stored {hash, size}`, `Omitted {hash, size}`; `same_as` (80-82) by hash.
- `Source` (88-97): `Tool`, `Run`, `Unclear`, `Outside`. `Origin` (101-109): thread, turn, prompt. `Entry` (112-123).
- `Line` (127-134): `Entry` or `Seen {path, content}`. `Header` (137-142): format, generation.
- `Read` (146-152): cached read state (offset, entries, last content per path). `Store` (155-163).
- `Locked` (174-180), `line_of` (183-187), `private` (189-197: mode 0700 on Unix only).
- `open(dir, limits)` (204-246): creates the log if missing; refuses newer format (239-241).
- `locked` (255-258), `lock` (269-289: `try_lock` polling, 5 ms steps, gives up after LOCK_WAIT).
- `refresh(read, held)` (293-332): reads the header, then everything after the cached offset; a torn last line is cut only when held.
- `append` (334-346), `compact` (350-372): keeps newer half of entries plus last known content of each path; atomic rename.
- `with_entries` (387-391), `newest` (397-401), `last(path)` (407-411), `known` (417-421).
- `put(bytes)` (427-460): binary (NUL in first 8000 bytes) or over `file_bytes` gives `Omitted`; otherwise writes a `.part` file, `sync_all`, renames to `blobs/<hash>`.
- `read(content)` (464-472): only a 64-hex hash is read.
- `seen(path, content)` (478-494), `record(path, after, if_unknown, source, origin, at_ms)` (501-529): skips a no-op; `trim()` after each write.
- `trim()` (532-565): drops oldest blobs while over 500 MiB; keeps the newest.
- Callers: `project.rs`, `record_tests`, `store_tests`.

### edits/store_tests.rs (248 lines)
Tests: reopen keeps entries; noted content is the next change's start; torn line dropped; newer format untouched; binary and oversized not kept; oldest contents dropped past cap; two writers lose nothing (seq 1 to 50); unreadable log left alone; compaction keeps newer half and last-held notes; newer build rewrite while open; short blob rewritten; held lock gives up.

### edits/watch.rs (178 lines)
Purpose: watch the project folder so outside changes are recorded.
- `QUIET` (18) 600 ms. `LONGEST` (20) 10 s. `ONE_BY_ONE` (22) 40. `NOISY` (24): `.git`, `target`, `node_modules`.
- `wanted(root, path)` (27-33): drops paths under NOISY names. Applied after the OS delivers events (line 125).
- `Pending` (37-41), `add` (44-48), `ready(now)` (51-60).
- `Watching` (64-67): stop flag; `Drop` sets it (69-73).
- `take(recording, paths)` (81-100): more than 40 paths, or a lost folder, means a full sweep; else `observe` each path.
- `work` (102-141): initial sweep; loop on events with 300 ms receive timeout; skips access events.
- `watch_until` (143-152): `notify::recommended_watcher`, recursive on the canonical folder.
- `Recording::watch()` (160-173): own thread `viv-edit-watch`.
- Callers: `host/src/app/mod.rs` and `chat` (not grepped in detail).

### edits/watch_tests.rs (75 lines)
Tests: NOISY dropped; pending waits for quiet and comes once; file in a watched folder recorded as Outside; a folder that never goes quiet is still read.

---

## 3. Features

Each line is one user-visible or system behaviour, with its location. "User" means a person on the Changes, Source or Reviews surfaces, or a run.

Changes (per run)
- [ ] V2-001 Show, per run, each file the run changed with its added and deleted line counts, sorted by display path (recorder.rs:475; types.rs:36-49).
- [ ] V2-002 Show a total count and totals of added and deleted lines even when the list is capped at 500 (recorder.rs:480-486; types.rs:40-44; tests.rs:253-281).
- [ ] V2-003 Do not attribute changes the person made before a run started: baseline snapshot at run start (recorder.rs:144-159; git.rs:208-265; tests.rs:84-93).
- [ ] V2-004 Record nothing for a run that changed nothing (recorder.rs:477-479; tests.rs:74-81).
- [ ] V2-005 A second record of the same turn replaces the first, even when empty (recorder.rs:477-478; tests.rs:302-320).
- [ ] V2-006 Show a rename as one entry, compared against the old name's content (git.rs:356; numstat.rs:35-41; tests.rs:124-144).
- [ ] V2-007 List an ignored file that an edit tool changed, from private copies (recorder.rs:436-473; tests.rs:147-163).
- [ ] V2-008 Without git, list only what the file tools changed; shell-only edits are not listed (recorder.rs:436-438; tests.rs:179-200).
- [ ] V2-009 Show binary files in the list without counts, flagged binary (recorder.rs:529-538; numstat.rs:42; tests.rs:219-250).
- [ ] V2-010 Show files over 2 MiB in the list without counts, flagged oversized (recorder.rs:520-528; capture.rs:52-53).
- [ ] V2-011 Show files outside the working folder as "../" paths when inside the repository, otherwise absolute, or "~/" under home (paths.rs:97-105; tests.rs:284-299).
- [ ] V2-012 Show a path as relative to the working folder, or absolute outside it, as the saved value (paths.rs:109-115; recorder.rs:587-596).
- [ ] V2-013 Open a line diff for one listed file, with three lines of context (recorder.rs:228-267; compare.rs:9-114).
- [ ] V2-014 Show a diff as coarse (every line replaced) when the comparison passes 100 ms (compare.rs:81-100; types.rs:94-95).
- [ ] V2-015 Show "binary" in place of a diff for a binary file (recorder.rs:240-241; tests.rs:241-248).
- [ ] V2-016 Show "too large" in place of a diff for an oversized file (recorder.rs:243-244, 252).
- [ ] V2-017 Leave gitlinks (submodules and nested repositories) out of the list (recorder.rs:432-435; git.rs:371-392).
- [ ] V2-018 Never change the user's index, refs or work tree; the test checks index bytes and refs (git.rs:1-3; tests.rs:96-121).
- [ ] V2-019 Stop any git call after 30 seconds and keep 8 MiB of its output (types.rs:86-89, 101-102; git.rs:46-113).
- [ ] V2-020 Leave Vivianne's own scratch files under a temp root out of the list (recorder.rs:446-449; tests.rs:203-216).
- [ ] V2-021 Count, as edit-tool changes, writes by write, edit, str_replace_editor, lsp_edit and convert_to_pdf, from path, file_path, filePath, output and new_path (mod.rs:21-42; tests.rs:336-357).
- [ ] V2-022 Give a summary for each turn while the conversation lives (recorder.rs:208-225).
- [ ] V2-023 Refuse a diff for an index past the cap, or for an unknown turn (recorder.rs:228-237; tests.rs:270-281).
- [ ] V2-024 Remove the conversation's temp folder when the recorder is dropped (recorder.rs:571-577; tests.rs:323-334).
- [ ] V2-025 Reject zero or negative limits at start (types.rs:112-125; recorder.rs:129-131; tests.rs:359-380).
- [ ] V2-026 Keep a repository-less folder's summary to file-tool edits only, with snapshot absent (recorder.rs:376-415; tests.rs:179-200).
- [ ] V2-027 Show the last changes of the newest run (recorder.rs:219-225).

Source control: settings and tools
- [ ] V2-030 Show which of Git, Jujutsu, GitHub are used; the others are listed as not used yet (detect.rs:20-87; detect.rs:173-181 test).
- [ ] V2-031 Show each tool's version and, for GitHub, the signed-in account line; never a token line (detect.rs:107-146; detect.rs:122-128).
- [ ] V2-032 Give up on a tool probe after 8 seconds (detect.rs:6, 110).
- [ ] V2-033 Install a missing tool, only when asked, with a fixed package id, one at a time (install.rs:29-45, 248-251).
- [ ] V2-034 Show the exact install command before running it, and what agreeing means (install.rs:85-100).
- [ ] V2-035 Stop an install after 10 minutes (install.rs:8, 214-221).
- [ ] V2-036 Show the last four meaningful lines of a failed install (install.rs:205-212, 225-231).
- [ ] V2-037 Install the Azure DevOps extension after the Azure CLI (install.rs:254-266).
- [ ] V2-038 Choose settings for all projects or for one project; a project keeps only what it overrides (settings.rs:85-120).
- [ ] V2-039 Forget a project's settings layer when it sets nothing (settings.rs:115-117; settings.rs:211 test).
- [ ] V2-040 Turn GitHub off per project, which refuses merges and reviews (settings.rs:171-177; merge.rs:24-26; merge_tests.rs).
- [ ] V2-041 Remove agent credit lines from messages when the project asks (settings.rs:40-47 fields; credits.rs:48-73; merge.rs:115-123).
- [ ] V2-042 Keep a person's co-author lines and add them to the squash message (credits.rs:48-73, 118-182).
- [ ] V2-043 Choose the writer model for commit and PR text, else the app's model (settings.rs:47-49; writing.rs:27-41).
- [ ] V2-044 Write commit and PR text in the project's own style (last 20 subjects), or plain (settings.rs:29-36; writing.rs:54-78).
- [ ] V2-045 Fill a PR from the repository's template, in six possible places, up to 8000 characters (writing.rs:13-21, 44-51, 60-63).
- [ ] V2-046 Toggle follow-templates per project (settings.rs:45-46, 98).
- [ ] V2-047 Show the squash message draft before merging: read the PR and its commits (up to 300) (merge.rs:80-130).
- [ ] V2-048 Squash-merge a PR with the drafted message; refuse if the head moved (merge.rs:132-142, 158-174).
- [ ] V2-049 Enable GitHub auto-merge instead of merging now (merge.rs:158-168).
- [ ] V2-050 Say the message is not used for a merge-queue base branch or a stacked PR (merge.rs:104-114, 137-140).
- [ ] V2-051 Report how many agent credit lines GitHub kept after a merge (merge.rs:145-152).
- [ ] V2-052 Remove agent co-author addresses and footers only when known; a person named Claude is kept (credits.rs:4-17, 22-34; credits tests in file).
- [ ] V2-053 Match a project's settings to its path case-insensitively on Windows, or by project id (settings.rs:125-145).
- [ ] V2-054 Save settings atomically in the user's home folder, never from the repository (settings.rs:1-2, 149-153, 183-191).

Review
- [ ] V2-060 Review a pull request with a second model, read-only, for up to 15 minutes and 30 steps (run.rs:26-27, 158-184, 336-347).
- [ ] V2-061 Refuse a reviewer that is the same model as the author (run.rs:257-263; author.rs:90-92).
- [ ] V2-062 Find the thread that opened a PR, from a saved link, else by scanning up to 60 threads for the call that opened it (run.rs:54-67; author.rs:56-76).
- [ ] V2-063 Run the review in the author's thread, or in a new one, per setting (run.rs:70-77, 293-296; settings.rs:18-26).
- [ ] V2-064 Allow one review per PR at a time (run.rs:127-153, 269).
- [ ] V2-065 Stop a running review from the Reviews page (run.rs:118-124).
- [ ] V2-066 Start a review automatically when an agent thread opens a PR, if switched on (run.rs:373-425; settings.rs:52-53).
- [ ] V2-067 Store a failed automatic review as a visible failure on the PR (run.rs:412-421).
- [ ] V2-068 Explain a PR for its reviewer, beta, with no tools, using the writer model (guide.rs:11-35).
- [ ] V2-069 Leave lock files, secret files, binaries and over-size files out of the reviewer's diff and name them (prompt.rs:9-15, 48-78, 104-116).
- [ ] V2-070 Mask secret-shaped text in the diff shown to a reviewer (prompt.rs:71-72; tests 173-183).
- [ ] V2-071 Fence PR title and body as data that cannot close the fence (prompt.rs:94-116; test 203-221).
- [ ] V2-072 Read the findings, worst first, as high, medium, low or unsorted; keep a free-form answer as one finding (findings.rs:40-104; tests 204-223).
- [ ] V2-073 Point each finding at file and line, rejecting absolute, `..` or drive paths (findings.rs:116-153; tests 240-270).
- [ ] V2-074 Send chosen findings back to the author thread, framed as claims to check (findings.rs:165-191; test 226-238).
- [ ] V2-075 Review the folder's uncommitted changes, including new files up to 200 and 200 KB each, never secret-named files (local.rs:71-124).
- [ ] V2-076 Review only chosen uncommitted files (local.rs:148-179).
- [ ] V2-077 Mark a working-tree review out of date when a file's diff changed (local.rs:36-45, 221-228; local_tests.rs:33-71).
- [ ] V2-078 Keep the newest 40 working-tree reviews (store.rs:89, 170-182).
- [ ] V2-079 Scan uncommitted changes for debug statements, merge markers and secret-shaped lines, showing place and kind only (scan.rs:37-72, 95-154; local.rs:142-145).
- [ ] V2-080 Cap the scan at 50 spots of each kind and say when there are more (scan.rs:13, 85-91).
- [ ] V2-081 Show no line text in a scan result (scan.rs:1-3; scan test 190-192).
- [ ] V2-082 Map a reviewer provider named `local` to openai (run.rs:161-165).
- [ ] V2-083 Allow a reviewer only read tools in Plan mode; no shell, edit, task, run_code, debug or MCP (run.rs:155-184; tests 443-460).
- [ ] V2-084 Choose reviewer and automatic settings per project or for all (store.rs:96-120).
- [ ] V2-085 Keep reviews, links and settings in `~/.viv/agent/reviews/` (store.rs:54-58, 77-93).
- [ ] V2-086 Show a clear message when no reviewer is chosen or no thread opened the PR (run.rs:248-250, 70-77).

Edit history
- [ ] V2-090 Keep one history per repository, shared with its worktrees, under `~/.viv/agent/edit-history/` (project.rs:48-58, 97-99; project_tests.rs:161-184).
- [ ] V2-091 Record each file-tool edit with its before and after content (record.rs:96-120; project.rs:360-432).
- [ ] V2-092 Record changes that a shell command made, by a sweep after the command and at run end (record.rs:109-118, 137-143, 347-352; project.rs:478-509).
- [ ] V2-093 Put each change down to a source: tool, run, unclear (more than one run), or outside (attribution.rs:21-47; store.rs:85-97).
- [ ] V2-094 Note what files held before history began, so they are not attributed to the first run (project.rs:140-144; record_tests.rs:42-58).
- [ ] V2-095 In a folder without git, note every file once, walking at most 5000 entries (project.rs:145-156; guard.rs:25-53).
- [ ] V2-096 Refuse to keep history for a drive root, home, or a folder above home (project.rs:120-122; guard.rs:76-79).
- [ ] V2-097 Refuse a folder inside a repository that git cannot describe (project.rs:114-116).
- [ ] V2-098 Never record .git, target, node_modules, .ssh, .aws, .gnupg, .kube, .azure, .viv outside a repository (guard.rs:12-22, 124-126; project_tests.rs:258-278).
- [ ] V2-099 Never record git-ignored files inside a repository (guard.rs:128-137; project_tests.rs:197-208).
- [ ] V2-100 Never record through a symlink or junction, or into a nested repository (guard.rs:82-96; project.rs:285-288; project_tests.rs:226-238, 240-256).
- [ ] V2-101 Never record the history folder or the Vivianne folder (project.rs:124-129).
- [ ] V2-102 Do not count a change git calls unchanged, such as a checkout (project.rs:414-416; project_tests.rs:78-98, 100-111).
- [ ] V2-103 Skip a file whose size and time did not change since last read, except for a tool's own edit (project.rs:372-390; project_tests.rs:314-340).
- [ ] V2-104 Limit each sweep to 500 changes; the rest comes next time (project.rs:21, 494-499; project_tests.rs:289-301).
- [ ] V2-105 Group entries into moments: one message's changes, or outside changes within 10 minutes (timeline.rs:9, 52-109; timeline_tests.rs:38-66).
- [ ] V2-106 Show a file that was changed and changed back in one moment as nothing (timeline.rs:101-106).
- [ ] V2-107 Keep a moment's id as it grows, and say which files were only found by a run (timeline.rs:41-50, 80-95; timeline_tests.rs:81-102).
- [ ] V2-108 Give the history newest first, and only what is newer than the last look (read.rs:10-16, 47-66; record_tests.rs:221-240).
- [ ] V2-109 Show a unified diff of one file in a moment, with three lines of context (read.rs:72-77; timeline.rs:121-133).
- [ ] V2-110 Undo one file of a moment: restore old content, delete a created file, or recreate a deleted one (undo.rs:73-97; undo_tests.rs:80-125).
- [ ] V2-111 Refuse to undo a file changed since the moment, not kept, outside the project, a link, or dropped (undo.rs:30-60, 113-150; undo_tests.rs:127-187).
- [ ] V2-112 Undo a whole moment, each file with its own answer (undo.rs:155-161; undo_tests.rs:189-206).
- [ ] V2-113 Record an undo as an outside change, not as the thread's (undo.rs:89-92; project.rs:234-244).
- [ ] V2-114 Undo never runs git (undo.rs:1-2).
- [ ] V2-115 Plan a going-back per file: kind, number of changes, lines now and back, blocked reason (plan.rs:14-26, 116-147; undo_tests.rs:209-224).
- [ ] V2-116 Show a diff for what putting one file back would change (plan.rs:153-163; undo_tests.rs:254-262).
- [ ] V2-117 Put back only the files the person picked, each stopping at its first refusal (plan.rs:168-195; undo_tests.rs:226-252).
- [ ] V2-118 Find the newest turn of a thread (plan.rs:102-109).
- [ ] V2-119 Keep turn numbers right after compaction by restarting the count (plan.rs:36-59; plan.rs:222-238 test).
- [ ] V2-120 Say what ran after the last successful edit of a turn: tool, one-line summary, failed or not (after.rs:37-93; after_tests.rs:38-119).
- [ ] V2-121 Say "no edit" apart from "edited, nothing run" (after.rs:63-93; after_tests.rs:62-99).
- [ ] V2-122 Refuse to say what ran after a turn that cannot be matched in the saved thread (after.rs:112-122; after_tests.rs:164-193).
- [ ] V2-123 Show a shell command in the after-edit list cut to 120 characters, one line, with secrets masked (after.rs:37-57; after_tests.rs:141-161).
- [ ] V2-124 Mark which files of a moment are still uncommitted, from git's dirty paths (uncommitted.rs:21-39; test 69-97).
- [ ] V2-125 Watch the folder while no run works in it, and record what the person or another program changes (watch.rs:143-173; watch_tests.rs:36-61).
- [ ] V2-126 Wait 600 ms of quiet before reading changed paths, and at most 10 s (watch.rs:18-20, 51-60; watch_tests.rs:23-34, 63-75).
- [ ] V2-127 Drop watcher events for .git, target and node_modules (watch.rs:24, 27-33; watch_tests.rs:7-21).
- [ ] V2-128 Ask git once for a full sweep when more than 40 paths change, or a folder is lost (watch.rs:81-93).
- [ ] V2-129 Keep track of which turns of any process work in a folder, clearing ones that died (runs.rs:1-87; runs test 93-112).
- [ ] V2-130 Keep at most 500 MiB of contents, dropping the oldest and keeping their entries (store.rs:32-39, 531-565; store_tests.rs:117-132).
- [ ] V2-131 Keep at most 20 000 entries, compacting to the newer half and the last known content of each file (store.rs:18, 342-372; store_tests.rs:189-207).
- [ ] V2-132 Refuse a log from a newer format, and leave it untouched (store.rs:239-241, 300-302; store_tests.rs:80-95, 208-216).
- [ ] V2-133 Drop a torn last line and carry on (store.rs:293-332; store_tests.rs:61-78).
- [ ] V2-134 Store no binary or over-2 MiB content, naming it only (store.rs:35, 427-433; read.rs:29-39; store_tests.rs:97-115).
- [ ] V2-135 Store contents named by SHA-256 with mode 0700 on Unix (store.rs:189-197, 427-460).
- [ ] V2-136 Wait up to 10 s for the history lock, then give up (store.rs:20, 269-289; store_tests.rs:232-248).
- [ ] V2-137 Never fail a run because history failed; log instead (record.rs:1-3, 96-120, 137-143, 146-162).
- [ ] V2-138 Put a subagent's changes into the message that started it (record.rs:230-249, 96-108; record_tests.rs:127-156, 196-219).
- [ ] V2-139 Record changes of a run dropped part way, on a thread of its own (record.rs:146-162; record_tests.rs:158-174).
- [ ] V2-140 Read a file only when the watcher or a tool asks; avoid a folder with no history (watch.rs:110-114; record.rs:213-215).

---

## 4. UI

This slice draws nothing. Views are in `crates/host`. What the host uses, so the port knows the data it needs:

- Changes and history page: `host/src/panels/history/mod.rs:94, 115` (Recording and `moments_since`), `timeline.rs`, `view.rs`, `diff.rs` (`panels/history/*`). Reads `Timeline`, `Moment`, `Changed`, `NoDiff`.
- Undo and going-back: `host/src/chat/controller/undo.rs:77-82, 116-117, 153, 207-208, 288, 528-532` (`moments_since`, `undo_moment`, `newest_turn`, `plan_since`, `diff_since`, `undo_paths_since`).
- Work panel: `host/src/panels/work.rs:6` (`ChangesSummary`), `host/src/chat/controller.rs:15`.
- Source control tools: `host/src/settings/source_control/tools.rs:89, 114-118` (detect and install), `host/src/settings/source_control/mod.rs`.
- Source control overview, merge, GitHub: `host/src/source/merge.rs:33-67`, `host/src/source/overview.rs:215-216`, `host/src/source/github.rs:65, 76`, `host/src/suggest.rs:20-25`.
- Reviews: `host/src/source/review.rs:102-179` (start, stop, store reads, guide), `host/src/source/working.rs:33-64` (uncommitted review and scan).
- Files panel: `host/src/panels/files.rs` (mentions the history; not read in this slice).
- Addon bridge: `crates/addon/src/repository.rs:101-103, 199-205` (`prepare_merge`, `review::start/stop`) and `crates/addon/src/source_control.rs`. The addon calls a `review` module of its own; check it is not this one before the port.

Empty, loading and error states: in this slice, errors are returned as `String` with human text, for example "No edit history can be kept for this folder." (undo.rs:48), "There is no review of this pull request." (host review.rs:168), "There is nothing uncommitted to review." (local.rs:154).

---

## 5. Child processes and network

Git runner (changes): `changes/git.rs:46-113`
- Program: `vivianne_tools::proc::git(true)` with `no_ext_diff`. Working directory: repository root (or cwd).
- Arguments used: `rev-parse --show-toplevel --absolute-git-dir --git-path objects` (142-155); `add --all --ignore-errors` with `--` and `:(exclude)` paths when the scratch folder is inside the work tree (226-249); `write-tree` (250-259); `ls-tree -z -l <tree> -- <path>` with `GIT_LITERAL_PATHSPECS=1` (281-299); `cat-file blob <oid>` (324-336); `diff-tree -r -M -z --numstat <before> <after>` (353-364); `ls-files -z --stage` (375-385); `check-ignore -z --stdin` (405-415); `--version` (430-434).
- Env: `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `LC_ALL=C`, `GIT_OBJECT_DIRECTORY` and `GIT_ALTERNATE_OBJECT_DIRECTORIES` for the private store (187-196), `GIT_INDEX_FILE` for the private index (222-225).
- Timeout: 30 s per command (types.rs:87; git.rs:110-112). Output cap 8 MiB per command, rest drained (types.rs:102; git.rs:52, 81-86). stderr tail 16 KiB (git.rs:15, 93). `kill_on_drop` (git.rs:66).
- Untrusted input guard: paths go to git as argv, not through a shell (git.rs:54). Names read from the repository are passed on stdin with NUL separators (git.rs:404; check-ignore). Literal pathspecs for names with `*?[` (git.rs:274-278).

Git runner (history): `edits/git.rs:13-56`
- Program: `vivianne_tools::proc::git_std(true)`. Args from `project.rs` (`rev-parse --show-toplevel`, `rev-parse --git-common-dir`, `status --porcelain -z --no-renames --untracked-files=all`, `status --porcelain --untracked-files=all -- <name>`, `cat-file --filters HEAD:<name>`, `check-ignore -z --stdin`) and `guard.rs:102` (`check-ignore`).
- Env: `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`. stderr to null. stdin piped only for check-ignore (edits/git.rs:29-33).
- Timeout: 30 s, then kill (edits/git.rs:10, 49-54). No cap on stdout (edits/git.rs:44-48): see Suspicions.
- Untrusted input: the names come from git's own output for the repository's files. In `committed()` the name follows `HEAD:` (project.rs:315), so it cannot read as an option. In `unchanged_in_git()` it follows `--` (project.rs:327-328). Both are protected (see S18).

Review and local git: `review/local.rs:72-97`, `review/run.rs:224-227`
- Via `vivianne_tools::git::git` (not read here). Commands: `diff HEAD --no-renames`, `diff --cached`, `diff`, `rev-parse --show-toplevel`, `rev-parse HEAD`, `ls-files -z --others --exclude-standard --full-name`. Timeout and cap: Unclear (see section 8).

Probes and installs: `source_control/detect.rs:107-119`, `source_control/install.rs:151-232`
- Programs by name, found on a PATH built by `search_path` (install.rs:160-185): `git`, `jj`, `gh`, `glab`, `fj`, `tea`, `az` (`az.cmd` on Windows), `cafe`, `origin`. Arguments: `--version`; `auth status` for gh and glab only (detect.rs:41-48, 134-140).
- Probe timeout: 8 s per call (detect.rs:6, 110). `kill_on_drop` set in `install::command` (install.rs:153).
- Install: `winget install --exact --id <fixed> --source winget --silent --disable-interactivity --accept-source-agreements --accept-package-agreements` or `brew install <fixed>` (install.rs:65-81). Azure DevOps: `az extension add --name azure-devops` (install.rs:257-261).
- Install timeout: 600 s (install.rs:8, 215-221). Output read in full, only the last 4 lines kept (install.rs:205-212, 225-231). stdin null (install.rs:153). No console window on Windows (install.rs:154-156).
- Registry: `reg query HKLM\SYSTEM\...\Environment /v Path` and `reg query HKCU\Environment /v Path` (install.rs:167-171). Timeout: none set here (`output()` without timeout, line 171-173).
- Untrusted input: none; packages are fixed (install.rs:29-45). The name is a `&'static str` (install.rs:49-53).

GitHub (network): `source_control/merge.rs:47-174`, `review/run.rs:205-214`
- Through `vivianne_tools::git::github::request` (REST) and `github::pull_diff`, and `POST /graphql`. Token: `vivianne_ai::host::stored_api_key("github")` (merge.rs:82, 161; run.rs:211). Timeouts and caps: inside `vivianne_tools` (not read).
- Calls: `GET /repos/{repo}`, `GET /repos/{repo}/pulls/{n}`, `GET /user`, `GET /repos/{repo}/pulls/{n}/commits?per_page=100&page=N` (up to 3 pages, merge.rs:87-95); GraphQL `isMergeQueueEnabled` (merge.rs:97-103), `mergePullRequest` (MERGE, 132, 169), `enablePullRequestAutoMerge` (AUTO, 133, 163).
- Untrusted input: PR title, body and commit messages come from others. They are cleaned by `credits::strip` (credits.rs:48-73) and used in a commit message only. The diff goes to a model fenced as data (prompt.rs:104-116).

Model calls: `review/run.rs:187-191, 297-322` (subagent with `Toolbox::reviewing`, 15 minutes, 30 steps); `review/guide.rs:28-34` (`complete_background`, no tools); `source_control/writing.rs:27-41` (model choice; the call itself is in `host/src/suggest.rs`).

Reviewer toolset: `review/run.rs:175` `Toolbox::reviewing(&spec.folder)`, `confinement` ReadOnly (run.rs:297-298), no shell, no edits (run.rs:29-30, 155-184).

---

## 6. State, threads, caches and files on disk

| What | Where | Cap | Owner |
|---|---|---|---|
| Per-run summaries | memory, `Recorder.inner.records` (recorder.rs:97-105) | 500 files per summary (types.rs:103); number of summaries not capped | one `Recorder` per conversation |
| Baseline and end snapshots | `temp_dir()/viv-changes-<uuid>/objects` and `index-<uuid>` (recorder.rs:277-288; git.rs:208-265) | none on size; whole non-ignored worktree per snapshot | `Recorder`; deleted on Drop only |
| Captured file copies | `temp_dir()/viv-changes-<uuid>/captures/<sha256>` (recorder.rs:178-181) | 2 MiB per file (types.rs:104) | `Recorder`; deleted on Drop only |
| Repository snapshot cache | `Recorder.inner.repository` (recorder.rs:97-105, 322-324) | one, positive only (no negative cache) | `Recorder` |
| Source-control settings | `~/.viv/agent/source-control.json` (settings.rs:149-153) | none | process mutex `WRITING` (settings.rs:147) |
| Probe results | none cached (detect.rs) | n/a | n/a |
| Stored review results | `~/.viv/agent/reviews/reviews.json` (store.rs:80-86) | none | `WRITING` (store.rs:52) |
| Working-tree reviews | `~/.viv/agent/reviews/local.json` (store.rs:80-86, 170-182) | 40 newest (store.rs:89) | `WRITING` |
| PR to thread links | `~/.viv/agent/reviews/links.json` (store.rs:140-153) | none | `WRITING` |
| Running reviews | static `RUNNING` map (run.rs:35) | one per PR | process |
| Edit-history log | `~/.viv/agent/edit-history/<key>/log.jsonl` (store.rs:265-267) | 20 000 entries, compacts to newer half (store.rs:18, 342-372) | per-folder, locked by `edits.lock` (store.rs:269-289) |
| Edit-history blobs | `~/.viv/agent/edit-history/<key>/blobs/<sha256>` (store.rs:427-460) | 500 MiB total (store.rs:36), 2 MiB per file (store.rs:35) | same |
| Noted marker | `~/.viv/agent/edit-history/<key>/noted` (project.rs:26, 147-155) | n/a | project |
| Run markers | `~/.viv/agent/edit-history/<key>/runs/<hash>/<owner>_<pid>-<n>` (project.rs:333-341; runs.rs:40-58) | one per turn | per turn; cleared when unlocked |
| Shared open projects | static `OPEN` weak map (record.rs:31, 193-204) | not pruned | process |
| Per-file stat cache | `Project.stats` (project.rs:78) | one entry per path | process |
| Watcher thread | `viv-edit-watch` per watched recording (watch.rs:160-172) | one per watch | `Watching` drop |
| Per-turn looking task | `Turn.looking` (record.rs:82) | one | turn |

Owners and rules:
- History folders are created `0700` on Unix only (store.rs:189-197). On Windows nothing is set.
- Both `~/.viv` locations are never recorded (project.rs:124-129).
- The Vivianne folder is never walked (guard.rs:21; project.rs:124).

---

## 7. Suspicions (unverified unless stated)

Each is something seen while reading. Verify before acting. Items marked (read) are clear from the lines cited; the impact is still unverified.

Security and data safety
- S01. (read) Copies of edited files and whole-worktree snapshot blobs go to the system temp folder, in plain text, not under `~/.viv`, not `0700`. Snapshots include every non-ignored untracked file, so an untracked `.env` or key file that is not git-ignored is copied there for the whole session. Cleanup is on Drop only, so a crash leaves them. Cite: recorder.rs:277-288, 178-181; git.rs:226-249 (`add --all`); recorder.rs:571-577.
- S02. (read) `Recorder::capture` copies any path an edit tool names, up to 2 MiB, without the secret-name guard the history uses. It does not check the path is inside the project. Cite: recorder.rs:162-192; contrast guard.rs:56-74, 111-139.
- S03. (read) History: inside a repository, secret-named files that git does not ignore are recorded and their content kept in plain blobs under `~/.viv`. The secret-name rule applies only outside repositories. Cite: guard.rs:124-126; store.rs:427-460. Whether this is intended: the doc comment says "nor secrets outside a repository" (guard.rs:1-2, README line 7).
- S04. (read) History folder permissions are set only on Unix. Cite: store.rs:189-197.
- S05. (read) Settings and reviews read silently return defaults on any read or parse error. The next write then replaces the whole file with defaults, losing every setting, review and link. Cite: settings.rs:155-161 with 183-191; store.rs:60-65 with 122-132.
- S06. (read) Settings and review files are written through a fixed temp name `<file>.tmp`. The history's own tests (record_tests.rs:175) describe the app and the `viv` CLI as two processes sharing one history, so two processes can collide here. Only an in-process mutex protects these writes. Cite: store.rs:67-74; settings.rs:147, 183-191.
- S07. (read) `edits/git.rs:44-48` reads all git stdout with no cap. `committed()` (project.rs:313-320) runs `cat-file --filters` with no cap. Large files therefore go fully into memory. Cite as above.
- S08. (read) `project.rs:298-306` and `undo.rs:138-141` read the whole file with `std::fs::read` before any size check; `store.put` only omits it after the read. A multi-GB file edited by a command can exhaust memory during a sweep. Cite: project.rs:301, undo.rs:140.
- S09. (read) Windows PATH for probes and installs: `search_path` appends `%LOCALAPPDATA%\Microsoft\WinGet\Links` (a user-writable folder) and registry Path values, then `command()` runs `git`, `gh`, `az` by bare name. Unverified whether a planted binary could win. Cite: install.rs:160-185, 151-157.
- S10. (read) Installs pass `--accept-source-agreements --accept-package-agreements` (install.rs:76-77) after one UI confirmation. This matches the terms text (install.rs:94), but it is a policy point to confirm.
- S11. (read) Stored review text and PR text are untrusted; prompt fencing is in place (prompt.rs:94-116). A reviewer with read access still reads the whole project. Unverified: whether a hostile PR body can cause the reviewer to read a secret and echo it in a finding, which is then sent to the author thread (findings.rs:165-191).
- S12. (read) `review/scan.rs:122`: any added line that starts with `+++` or `---` after the `+` is skipped as a header, so a secret or debug line whose content starts with `++` or `--` is missed. Cite: scan.rs:121-125 (the `text.starts_with("+++")` test runs before the added-line branch).

Correctness
- S13. (read) `review/run.rs:405-421`: an automatic review that cannot start (for example "already being reviewed", from `Claim::take`) is stored as a Failed outcome, which can overwrite the result of the running review. Unverified race.
- S14. (read) `source_control/merge.rs:110-114`: the "part of a stack" check reads `pull.get("stack")`, a field a REST pull object may not carry. The check may never fire. Unverified against the API.
- S15. (read) `edits/store.rs:404-411`: `read.last` after compaction keeps only the last entry per path. A moment whose start was compacted away may show a wrong "before". Unverified.
- S16. (read) `changes/recorder.rs:309-325`: a negative repository lookup is not cached, so every run in a non-repository folder runs `git --version` and `git rev-parse` again. (Perf, see P-list.)
- S17. (read) `changes/recorder.rs:144-159`: `start` replaces `inner.run` without finishing a previous unfinished run, dropping its captures silently. Unverified whether callers ever do this.
- S18. (read) `project.rs:315` (`HEAD:{name}`) and `project.rs:327-328` (`-- {name}`): a file name beginning with `-` is only protected by `--` in one place. In `committed()` the `HEAD:` prefix protects it. Probably safe; unverified.

Performance (each is a read-only observation, no measurement)
- P01. (read) Two full-tree `git add --all` snapshots per run, plus an index copy each time (recorder.rs:304, 378; git.rs:208-265). Cost is proportional to the whole non-ignored work tree, not to what changed. No untracked cache or stat reuse.
- P02. (read) The recorder's single async mutex is held across every git call, file read and compare in `start`, `capture`, `finish` and `diff` (recorder.rs:144-159, 162-192, 196-206, 228-267). A tool's `capture` waits for the run's finish and any git call (up to 30 s each).
- P03. (read) `Recorder::diff` and `read_side` call blocking `std::fs::read` inside async fn (recorder.rs:228-267, 328-353, 332). `compare_text` is CPU work up to 100 ms per file inside the lock (recorder.rs:254, 548).
- P04. (read) Each sweep runs `git status --porcelain --untracked-files=all` (project.rs:184-205), then `check-ignore` over every known file in chunks of 200 (guard.rs:132-137; project.rs:486-491). Sweeps run after every shell command, at run end and at app start (record.rs:117, 140, 350). Cost grows with history size.
- P05. (read) `take_in` calls `store.last(name)` per file, which calls `refresh`, which opens the log and reads from the cached offset each time (project.rs:404; store.rs:407-411, 293-332). `known()` clones every key each sweep (store.rs:417-421).
- P06. (read) `Store::open` reads the whole log into memory only to read the header line (store.rs:219-223).
- P07. (read) `Store::put` calls `sync_all` on every new blob (store.rs:448-450). This is slow on Windows, one fsync per new content per edit.
- P08. (read) `plan_since`, `diff_since` and `undo_paths_since` each rebuild all moments from the whole log (plan.rs:116-117, 153-155, 168-169). `plan_since` calls `check`, which calls `prepare`, which calls `project.keep` and writes a blob (undo.rs:138-141; plan.rs:128). A plan therefore writes content to disk, which is a side effect in what is meant to be a read.
- P09. (read) Recursive OS watch over the whole project, including `node_modules` and `target`; the NOISY filter runs only after events arrive (watch.rs:144-151, 125). Handles and event volume are the concern; unverified.
- P10. (read) Review `local.rs:71-124` re-runs `git diff HEAD` and reads up to 200 new files (up to 40 MB) for each of `marks`, `scan` and `prepare` (local.rs:130-145, 148-152). No cache. Whether the UI calls these in a loop is in the host, not read.
- P11. (read) `review/run.rs:58-64`: `creator()` loads up to 60 saved threads from disk on the calling path, synchronously (run.rs:54-67; 246-256).
- P12. (read) `source_control/settings.rs:165-167`: `effective()` reads and parses the settings file (and `project_key` reads the projects list) on every call, including once per merge and per review call (settings.rs:125-135; merge.rs:24-26).
- P13. (read) `timeline::patch` has no deadline, unlike `compare_text` (timeline.rs:121-133; compare.rs:42-49).
- P14. (read) `review/prompt.rs` and `scan.rs` run `prompt::sections` and regexes over the whole diff; fine for 120 KB, but `local::scan` reads all changes first (local.rs:142-145).

Design and ports
- D01. (read) The changes README says the comparison deadline is "checked after the diff" (changes README line 1), so the deadline does not bound the work; `similar` enforces the timeout (compare.rs:47-49).
- D02. (read) `changes` and `edits` are two parallel records of the same changes, with different scratch, caps and rules: `changes` uses temp, `edits` uses `~/.viv`. The port should decide which one the Git tab reads.
- D03. (read) The `OPEN` weak map (record.rs:31, 193-204) never prunes dead entries.
- D04. (read) `Drop for Turn` spawns a new OS thread per unfinished turn (record.rs:153).

---

## 8. Unclear

- U01. `vivianne_tools::git::git` and `vivianne_tools::git::github::request` / `pull_diff`: their timeouts and output caps are not in this slice. Affects `review/local.rs:72-97`, `review/run.rs:213-214`, `source_control/merge.rs:47-65`. Read in the tools slice.
- U02. `vivianne_tools::proc::git(true)` and `git_std(true)`: what the `true` flag does (likely "no window" or "no ext diff"). Not read here.
- U03. `vivianne_tools::secrets::mask` and `vivianne_tools::computer::looks_like_secret`: exact rules. Used by review and edits. Not read here.
- U04. `vivianne_ai::paths::viv_home()` and `write_json_atomic`: where `~/.viv` comes from when `VIV_HOME` is set, and whether the atomic write uses a temp file. Not read here.
- U05. `crate::orchestration::start`, `Toolbox::reviewing`, `Confinement` ReadOnly: what the sandbox actually blocks. Not read here.
- U06. `crate::projects::list()` and `crate::store::load` / `save`: the thread store and the projects list. Not read here.
- U07. `review/author.rs:110-114` and `review/run.rs:58-67`: whether `crate::store::list` returns the threads of the folder only. Not read here.
- U08. `edits/guard.rs` and `edits/project.rs`: whether the secret-name list also covers `.env.local`-style names beyond `starts_with(".env")` (guard.rs:71). The list appears complete for the prefix.
- U09. `changes/paths.rs:81-93` (`relative`): case handling on Windows when a canonical git root and cwd differ in drive-letter case. Not tested here.
- U10. Whether `review::start` from `addon/src/repository.rs:199` is the same `review` module or the addon's own. The addon imports a different `review`; not verified.
- U11. `source_control/install.rs` on macOS: `search_path` adds Homebrew folders (install.rs:163-164). Not tested here.
- U12. `uncommitted()` (`edits/uncommitted.rs`) has no caller in this slice. Grep of `uncommitted(` found only its definition and tests. Its caller is in the host Changes page or nowhere.

---

## 9. Coverage

Line counts are from `wc -l`. "EOF" means the last line read was the last line of the file.

| File | Lines | Last line read |
|---|---|---|
| changes/capture.rs | 138 | EOF (138) |
| changes/compare.rs | 199 | EOF (199) |
| changes/git.rs | 435 | EOF (435) |
| changes/mod.rs | 45 | EOF (45) |
| changes/numstat.rs | 102 | EOF (102) |
| changes/paths.rs | 173 | EOF (173) |
| changes/README.md | 1 | EOF (1) |
| changes/recorder.rs | 596 | EOF (596) |
| changes/tests.rs | 380 | EOF (380) |
| changes/types.rs | 126 | EOF (126) |
| source_control/credits.rs | 254 | EOF (254) |
| source_control/detect.rs | 182 | EOF (182) |
| source_control/install.rs | 312 | EOF (312) |
| source_control/merge.rs | 207 | EOF (207) |
| source_control/merge_tests.rs | 15 | EOF (15) |
| source_control/mod.rs | 9 | EOF (9) |
| source_control/README.md | 4 | EOF (4) |
| source_control/settings.rs | 228 | EOF (228) |
| source_control/writing.rs | 104 | EOF (104) |
| review/author.rs | 159 | EOF (159) |
| review/findings.rs | 271 | EOF (271) |
| review/guide.rs | 35 | EOF (35) |
| review/local.rs | 232 | EOF (232) |
| review/local_tests.rs | 85 | EOF (85) |
| review/mod.rs | 16 | EOF (16) |
| review/prompt.rs | 222 | EOF (222) |
| review/README.md | 3 | EOF (3) |
| review/run.rs | 470 | EOF (470) |
| review/scan.rs | 238 | EOF (238) |
| review/store.rs | 225 | EOF (225) |
| edits/after.rs | 135 | EOF (135) |
| edits/after_tests.rs | 193 | EOF (193) |
| edits/attribution.rs | 79 | EOF (79) |
| edits/git.rs | 75 | EOF (75) |
| edits/guard.rs | 139 | EOF (139) |
| edits/mod.rs | 53 | EOF (53) |
| edits/plan.rs | 250 | EOF (250) |
| edits/project.rs | 514 | EOF (514) |
| edits/project_tests.rs | 402 | EOF (402) |
| edits/read.rs | 78 | EOF (78) |
| edits/README.md | 30 | EOF (30) |
| edits/record.rs | 363 | EOF (363) |
| edits/record_tests.rs | 253 | EOF (253) |
| edits/runs.rs | 113 | EOF (113) |
| edits/store.rs | 570 | EOF (570) |
| edits/store_tests.rs | 248 | EOF (248) |
| edits/timeline.rs | 137 | EOF (137) |
| edits/timeline_tests.rs | 102 | EOF (102) |
| edits/uncommitted.rs | 98 | EOF (98) |
| edits/undo.rs | 166 | EOF (166) |
| edits/undo_tests.rs | 262 | EOF (262) |
| edits/watch.rs | 178 | EOF (178) |
| edits/watch_tests.rs | 75 | EOF (75) |

Files: 53 of 53 ticked. Total lines about 10 000.

Feature count: 130 features are listed above (V2-001 to V2-027, V2-030 to V2-054, V2-060 to V2-086, V2-090 to V2-140). Numbers 028-029, 055-059 and 087-089 are unused.
