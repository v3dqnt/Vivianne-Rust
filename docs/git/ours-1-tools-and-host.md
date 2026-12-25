# Survey 1: Vivianne's own Git and GitHub code (tools and host)

Scope: the 44 files in the two manifests (`a.txt`: 11 files in `crates/tools/src/git`, `crates/core/src/guarded.rs`, `crates/tools/src/proc.rs`; `c.txt`: 33 files in `crates/addon/src` and `crates/host/src`). Every file was read in full. Line numbers are repo-relative to this tree (`Vivianne.rs-history`). Feature IDs use the prefix `V1-`. Items marked **unverified** come from reading code only; nothing was run.

Purpose for the port: this code is the existing Git and GitHub engine of Vivianne. The GitHub client port must reuse, replace or connect to it. The file list (section 2), checklist (section 3) and suspicions (section 7) are the inventory the port must cover.

---

## 1. What this slice does

Three layers, bottom up:

1. `crates/tools/src/git/` (the `vivianne_tools::git` module) runs the `git` and `jj` programs and calls the GitHub REST and GraphQL API. It has no UI. Parsers are pure functions with unit tests that run real git in temp folders.
2. `crates/host/src/source/` and `crates/host/src/panels/` turn that into page data: the Git overview, pull requests, issues, Actions, releases, review, handover messages, and the Files page and Changes data. They return serde structs as JSON.
3. `crates/addon/src/` exposes those as napi functions to the JavaScript side. Slow work runs in `AsyncTask` jobs; a few small functions run on the JS thread.

Helpers: `crates/tools/src/proc.rs` builds every git command (hardened config, no console window). `crates/core/src/guarded.rs` decides which files and commands start programs, so changes to them are asked about. The agent-side code (`runtime`, `tools/src/code/repo_tools.rs`) uses only some of these functions (section 2, Addendum B).

```mermaid
flowchart TD
  UI[Shell pages: Git, Changes, Files, Reviews, Issues, Actions] --> ADDON[addon: NativeRepository, NativeDeveloper, browse, kept state]
  ADDON --> SRC[host/source: overview, pulls, issues, actions, review, submit, handover, working, kept]
  ADDON --> PANELS[host/panels: git snapshot, files tree, standing, work card]
  SRC --> GH[tools/git/github.rs: REST and GraphQL, ETag cache, token order]
  SRC --> GITMOD[tools/git/mod.rs: summary, log, branches, diff_stat, commit, sync, checkout, suggest]
  PANELS --> FILE[tools/git/file.rs: one file standing and diffs]
  PANELS --> DIFF[tools/git/diff.rs: parse, hide imports, word marks]
  GITMOD --> COMMITS[tools/git/commits.rs: per-commit files, stats, PR number]
  GITMOD --> WT[tools/git/worktree.rs: status, stage, unstage, discard, commit staged]
  GITMOD --> JJ[tools/git/jj.rs: Jujutsu in colocated repos]
  GITMOD --> TIME[tools/git/time.rs: ago and duration text]
  GITMOD --> PROC[tools/proc.rs: git and jj processes, hardened env]
  FILE --> PROC
  WT --> PROC
  JJ --> PROC
  GH --> NET[api.github.com]
  PROC --> BIN[git, jj, gh binaries]
  GUARD[core/guarded.rs: what starts programs] -. asked about by agent .-> SRC
```

---

## 2. Files

Callers are from grep over `crates/` at the time of the survey. "Callers" lists the first few and says when there are more.

### crates/tools/src/git/mod.rs (739 lines)
Git for the Git tab: state, log, branches, diff per file, commit, sync, checkout, branch create, commit/PR message input.
- `git` 18-20, `git_with` 26-48: runs git in a folder through `proc::git(false)` with `--no-ext-diff` added for diff/show/log; returns stdout or stderr as error. No timeout, no output cap.
- `Summary` 51-67, `changed` 72-74, `attention` 78-86, `Attention` 89-93: repository state and the red/amber rule.
- `parse_status` 97-128: reads `status --porcelain=v2 --branch`.
- `summary` 131-153: status, then default branch (`origin/HEAD`), then last commit line. Runs three git processes in sequence.
- `Remote` 157-171, `remote` 173-180: `origin` URL and GitHub `owner/repo`.
- `Commit` 183-191, `log` 194-210: newest commits, limit clamped 1-500.
- `Branch` 213-217, `branches` 220-243: local and remote-tracking names; hides `HEAD ->` pointers.
- `FileChange` 246-253, `top` 256-262, `diff_stat` 266-306: per-file `+` and `-` counts; untracked files counted by reading them whole (no cap).
- `diff_file` 310-347: one file's diff; falls back to reading the file from disk as all additions. Path not checked with `worktree::inside` (see section 7).
- `commit` 353-373: `add -A` or `add -- files`, then `commit -m`. jj goes to `jj::commit`.
- `Direction` 376-380, `sync` 387-423: pull `--ff-only`, push, or both; pushes `-u origin HEAD` when no upstream.
- `worktree_of` 426-438, `checkout` 446-490: switch to a branch, a worktree's branch, or a pull request head (`pull/N/head`).
- `create_branch` 496-501: `checkout -b`.
- `COMMIT_PROMPT`/`PR_PROMPT` 503-504, `SuggestInput` 508-512, `clip` 514-523, `suggest_input` 529-588, `parse_suggestion` 592-616: material and parsing for a model-written commit message or PR.
- Tests 618-739 (one runs a real repository end to end).
- Callers: `host/src/panels/history/*.rs` (repo.rs:55-81, moves.rs:94, view.rs), `host/src/suggest.rs:19-31`, `host/src/source/overview.rs:8` (`summary`, `sync`, `checkout`), `host/src/chat/controller/figures.rs:41`, `host/src/pairing/page.rs:236`, `runtime/src/review/local.rs:8`, `runtime/src/review/run.rs:14`, `runtime/src/source_control/writing.rs:7`, `multiplayer/src/collab.rs:481`, `runtime/src/checkpoints.rs:29` (`git_with`).

### crates/tools/src/git/commits.rs (587 lines)
One commit's changed files, counts, patch, log totals, PR number from subject, merge-branch commits.
- `CommitFile` 8-17, `parse_log` 21-34: reads the log with a unit-separator format.
- `mark` 37-44, `parse_name_status` 48-70: `A`, `D`, `M`, `R` from `-z` output.
- `parse_numstat` 75-95, `merge` 99-109: counts joined by path; binary files give no counts.
- `CommitStat` 113-129, `parse_log_numstat` 134-151, `log_stats` 154-165: totals for up to 500 commits; merges read against first parent (fallback for old git).
- `pr_digits` 168-173, `pr_number` 179-190: PR number from `Merge pull request #N from` or `(#N)` suffix. No network.
- `parse_rev_list` 194-200, `merge_branch_commits` 207-216: commits of a merge's second parent, max 500.
- `literal` 219-226: runs git with `GIT_LITERAL_PATHSPECS=1`.
- `plain` 229-235: refuses a hash that starts with `-`.
- `commit_files` 241-270, `commit_patch` 273-291: one commit's files and one file's patch.
- Callers: `host/src/panels/history/mod.rs:175`, `diff.rs:46`, `repo.rs:58-66`, `groups.rs:7`, `view.rs:7`.

### crates/tools/src/git/diff.rs (374 lines)
Reads a unified diff for the diff view: numbered lines, hidden import changes, word marks, apply command.
- `Kind` 6-11, `Line` 14-19, `parse` 23-80: numbered lines from hunk headers; file headers skipped (see section 7).
- `hunk_start` 83-89: `@@ -a,b +c,d @@` start numbers.
- `import_start` 92-129, `hide_imports` 134-176: hides changes that only add imports, for ts/tsx/js/mjs/cjs, rs, py, go; multi-line imports go whole; hunks left with nothing changed go too.
- `Seg` 180-183, `MAX_TOKENS` 186, `tokens` 189-214, `word_segments` 219-264 (LCS), `word_diffs` 269-299: word marks for paired removed/added lines; lines over 300 tokens skipped; a wholesale replacement is not marked.
- `apply_command` 303-310: `git apply` heredoc text to paste.
- Callers: `host/src/panels/standing.rs:4-20` (`parse` for counts). The diff view itself is in the shell crate (not in this slice).

### crates/tools/src/git/file.rs (243 lines)
One file's standing: not in git, new, uncommitted, not merged, merged; diffs against HEAD and against the main branch.
- `WHOLE_FILE` 7 (`-U100000`), `MAIN` 9-15 (origin/HEAD, origin/main, origin/master, main, master).
- `Standing` 19-30, `FileState` 33-41.
- `ask` 55-66: git through `proc::git(false)`, stdout kept only on success.
- `diff` 68-80: whole-file diff, `--no-textconv --no-ext-diff --no-renames`.
- `as_added` 83-100: whole file as additions (no size cap).
- `read` 103-169: up to about 12 git processes per call (five main-branch probes in sequence at 133-139).
- Callers: `host/src/panels/browse.rs:164`, `addon/src/browse.rs:30` (via `state`).

### crates/tools/src/git/github.rs (480 lines)
One REST or GraphQL call for a folder's GitHub repository, token order, ETag cache, PR diff fallback, count via `Link`.
- `API` 13 (`https://api.github.com`), `client` 15-24 (30 s timeout, user agent `vivianne`), `GH` 27 (gh token cached once per process).
- `token` 31-63: saved token (Settings), then the OAuth login (`connections::github_login`), then `GITHUB_TOKEN`/`GH_TOKEN`, then `gh auth token` (10 s timeout, `kill_on_drop`).
- `parse_remote` 67-88: `owner/name` from https or ssh GitHub URLs; refuses `.`, `..` and odd characters.
- `repo` 94-99: `origin` must be GitHub.
- `request` 106-117, `request_with_link` 302-387: the one HTTP function. Path must start with `/`; `{repo}` replaced; ETag reuse; errors give GitHub's message.
- `pull_diff` 126-149, `FILE_PAGES` 152, `diff_from_files` 155-180, `diff_of_files` 185-205: whole PR diff; on 406 falls back to the files list (10 pages of 100).
- `count` 212-218, `last_page` 222-229: count from the `Link` header.
- `KEPT_MOST` 232, `Kept` 238-294, `kept` 297-300: per-token ETag cache of 256 answers.
- `JSON` 120: default accept header.
- Callers: `host/src/source/github.rs:67-84`, `status.rs:101`, `runtime/src/review/run.rs:213-214`, `runtime/src/source_control/merge.rs:48,59`.

### crates/tools/src/git/jj.rs (415 lines)
Jujutsu in a repository that also has git (colocated). Where git would be wrong (detached HEAD), jj does the work.
- `is_jj` 11-13: `.jj` in this or a parent folder.
- `jj` 19-37: runs `jj --no-pager --color never`. No timeout. Not given the hardened git env.
- `branch` 41-72: nearest bookmark at or below `@`, else the parent's change id.
- `bookmarks_on_parent` 75-93, `commit` 100-127: commits, moves bookmarks on, returns `hash subject`.
- `sync` 133-163: `git fetch` (pull) and `git push` of the bookmark, or of a change (push).
- `create_branch` 169-173: `bookmark create` at `@-`.
- `checkout` 180-207: fetch a PR head or a branch only on origin, then `jj new <branch>`.
- Callers: `tools/git/mod.rs` (through `is_jj` checks), `runtime/src/agent.rs:437` (`is_jj`).

### crates/tools/src/git/time.rs (201 lines)
Times for display: "5m ago", "Nov 5", "1m 20s". Reads ISO 8601 text.
- `days_from_civil` 4-11, `epoch` 15-40 (ISO to seconds, with offset), `now` 43-47.
- `calendar` 54-66, `civil_from_days` 69-79.
- `ago_secs` 84-97, `ago` 101-114 (future times read as dates), `when` 118-124 (week rule), `duration` 128-139.
- Callers: many in `host/src/source/*.rs`, `host/src/panels/history/timeline.rs:37`, `view.rs:120,146`.

### crates/tools/src/git/worktree.rs (497 lines)
Working tree: changed files with marks and counts; stage, unstage, discard, commit staged. Paths must stay inside the repository.
- `WorkFile` 12-25, `mark` 28-36, `parse_porcelain` 40-69: `status --porcelain=v1 -z`.
- `COUNTED` 72 (50 files), `COUNT_LIMIT` 74 (256 KiB), `work_files` 81-109, `lines_of` 112-118.
- `inside` 125-145: refuses absolute, `..`, prefixes; canonicalizes the parent folder.
- `checked` 148-157, `with_paths` 159-164.
- `stage` 170-175, `unstage` 181-195 (before first commit: `rm --cached`).
- `discard` 203-241: tracked files back to HEAD; other files deleted from disk (see section 7).
- `commit_staged` 247-254, `any_staged` 258-260.
- Callers: `host/src/panels/history/mod.rs:13,257`, `repo.rs:81`, `moves.rs:74-90`, `view.rs:8`.

### crates/tools/src/proc.rs (135 lines)
How git is started: no console window, hardened config, no attribute filters for the app's own snapshots, kill the process tree on drop. Header says it was copied from the original tools.
- `quiet` 19-25, `quiet_std` 80-89: no console window on Windows.
- `SAFE_GIT_CONFIG` 30-35: `core.fsmonitor=false`, `core.hooksPath` to a missing folder, `protocol.ext.allow=never`.
- `safe_git_env` 41-52: those as `GIT_CONFIG_*`, `GIT_TERMINAL_PROMPT=0`, optional empty attribute source.
- `no_ext_diff` 57-63, `git` 66-70 (`tokio`), `git_std` 73-77 (blocking).
- `own_group` 93-97, `TreeKillOnDrop` 100-112: kills the tree (`taskkill /T /F` or `kill -KILL -pgid`).
- Test 114-135.
- Callers: almost every git call in `tools/git`, `host/panels/git.rs:100`, `host/explore/scan.rs:53,169`, `runtime/src/changes/git.rs:53,430`, `runtime/src/checkpoints.rs:50,287,370`, `runtime/src/edits/git.rs:23`, `runtime/src/projects.rs:178`, `remote/src/check.rs:112-167`, `tools/src/code/repo_tools.rs:71`.

### crates/core/src/guarded.rs (248 lines)
Files and commands that decide what runs next (servers, hooks, git settings). A change to one is asked about whatever the mode is.
- `GUARDED` 13-47: file suffixes and folders (`.git/hooks/`, `.git/config`, `.claude/settings.json`, `.mcp.json`, `.envrc`, `.cargo/config.toml`, and more).
- `GIT_RUNS` 50-68: git settings that name a program (`core.fsmonitor`, `core.sshcommand`, `credential.helper`, `filter.`, `alias.`, and more).
- `plain` 70-72, `decides_what_runs` 76-100 (normalizes case, dots, streams), `reaches_one` 105-118 (follows links), `arguments_name_one` 123-132, `command_names_one` 137-148, `seen` 153-162 (hides invisible characters from approval text).
- Callers: `providers/src/acp/permission.rs:38-44,158`, `runtime/src/agent.rs:1905-1912,4110`, `host/src/source/handover.rs:84` (`seen`).

### crates/addon/src/developer.rs (167 lines)
napi class `NativeDeveloper` (one per folder): review of working changes, handover, review submission, issue create and edit, labels, branch name, start branch. Plus kept state and diff preference functions.
- `number` 15-17.
- `NativeDeveloper` 19-23; `new` 27-30.
- `working_pane` 35-38 (read), `working_review` 42-48 (change; parses `files` JSON on JS thread), `working_stop` 51-57 (change), `inspect` 61-64 (read).
- `handover` 68-74 (parses JSON on JS thread; read), `submit_review` 78-84 (read), `create_issue_with` 88-94 (read), `edit_issue` 98-104 (change), `labels` 107-110, `assignable` 113-116 (read), `make_label` 119-122 (change).
- `branch_name` 125-129 (pure, sync), `start_branch` 132-135 (read; it switches branches).
- `kept_get` 139-142 (sync, JS thread), `kept_put` 145-152 (change), `diff_side_by_side` 155-159 (sync), `set_diff_side_by_side` 162-167 (sync write).
- Callers: the shell's Git and Changes pages (not in this slice).

### crates/addon/src/repository.rs (232 lines)
napi class `NativeRepository` (one per folder, holds `overview::Repository`): overview, sync, checkout, pull requests, merge, issues, Actions, releases, review, Linear.
- `NativeRepository` 19-23; `new` 33-39 (creates `Arc<overview::Repository>`).
- `overview` 41-45 (read), `sync` 47-54 (read), `check_out` 56-63 (read), `open_pull` 66-74 (read; pushes and calls the API), `pulls` 76-80, `pull` 82-86 (read), `set_pull_open` 88-92, `comment` 94-98 (change), `prepare_merge` 100-104 (read), `merge` 106-110 (read; merges), `issues` 112-116, `issue` 118-122, `create_issue` 124-128 (read), `set_issue_open` 130-134 (change).
- `watched` 136-139 (sync), `watch` 141-144 (sync, writes a file), `unwatch` 146-149 (sync, writes a file).
- `runs` 151-156, `run` 158-162, `job_log` 164-168 (read), `change_run` 170-182 (change).
- `releases` 184-188 (read), `review_pane` 190-194 (read), `start_review` 196-200, `stop_review` 202-206 (change), `send_findings` 208-215 (read), `explain` 217-221 (read).
- `linear_connected` 224-227, `linear_assigned` 229-232 (read).
- Callers: the shell's Git, Reviews, Issues and Actions pages.

### crates/addon/src/browse.rs
Not in the manifest. The Files page functions in `host/panels/browse.rs` are called from it: `tree` at line 19 is called directly (sync, on the JS thread), `open` at 25 and `state` at 30 run as jobs. Noted here because it decides which Git call runs on the JS thread (section 7).

### crates/host/src/chat/controller/work.rs (47 lines)
The conversation's background work: `own_agent` 13-15, `work` 19-26 (reads activity and the task board; the header says ask on a timer), `job_output` 32-34, `stop_job` 38-40, `stop_subagent` 44-46. Not Git code, but drawn in the same card.
- Callers: the Work card in the shell.

### crates/host/src/panels/mod.rs (15 lines)
Declares the panel modules: `apps`, `browse`, `clipboard`, `dev_server`, `file_icons`, `files`, `git`, `history`, `performance`, `standing`, `terminal`, `trace`, `work`.

### crates/host/src/panels/git.rs (137 lines)
What git says about the project folder, for the file tree marks and the Files page. Blocking.
- `Change` 8-12, `ChangeKind` 15-21, `letter` 26-34.
- `Snapshot` 39-43, `read` 47-57 (two blocking git calls: `rev-parse --show-toplevel`, `status --porcelain`), `by_path` 61-69 (absolute path to mark).
- `parse_status` 74-76, `parse_line` 78-91 (XY code; `rsplit(" -> ")`; quotes trimmed, not unescaped).
- `run` 93-97, `run_raw` 99-108 (`git_std(false)`, no timeout).
- Callers: `panels/browse.rs:86` (`tree`), `panels/files.rs`, addon browse.

### crates/host/src/panels/files.rs (206 lines)
The file tree and file reading for the rail and the Files page. Filesystem only.
- `PREVIEW_MAX_BYTES` 9 (256 KiB), `Row` 12-18, `visible_rows` 23-27, `push_children` 29-61 (folders first, names sorted case-insensitively, `NOISY` folders skipped, expanded only).
- `Content` 65-70, `classify` 76-89 (image by extension, markdown, text, or unavailable), `read_preview` 92-99 (size cap, UTF-8 only).
- `size_said` 102-110, `facts` 113-130 (language, line count, size).
- Tests 132-206.
- Callers: `panels/browse.rs:124` (`open`) and the tree rows in `panels/browse.rs:84-111`.

### crates/host/src/panels/standing.rs (80 lines)
Words for a file's standing and a diff's size.
- `Tone` 8-15 (Subtle, Warning, Accent, Success), `counts` 19-27, `standing` 31-45 (wording: "Not in git", "New, not committed", "Not committed", "Not merged into X", "Merged into X", "Committed"), `branch_adds` 50-52.
- Callers: `panels/browse.rs:153-174`.

### crates/host/src/panels/work.rs (300 lines)
The card above the message box: running jobs, subagents, tasks, and the newest run's files.
- `FILES_SHOWN` 12 (12), `elapsed` 16-22, `first_line` 26-28, `running` 32-34, `job_under` 37-44, `subagent_title` 47-49, `subagent_under` 52-59, `task_under` 62-71 (warns on overlapping files), `summary_title` 75-82, `run_title` 86-91, `said` 95-110.
- `File` 113-121, `Run` 124-132, `last_run` 137-189 (the recorder's list first, with counts; else the checkpoint list with marks), `Line` 192-201, `Work` 203-213, `work` 217-271 (none when idle and no run).
- Callers: `chat/controller/work.rs:19`.

### crates/host/src/panels/browse.rs (248 lines)
Files page actions: tree, open a file, its Git standing and diffs, apps to open it in, open a web address, open an agent file.
- `TreeRow` 14-28, `open_address` 35-40 (https, or http to this computer only), `open_media` 47-60 (only under `~/.viv/agent/media`), `openable` 62-80, `tree` 84-111 (calls `Snapshot::read`), `Opened` 114-121, `open` 124-134, `Diff` 137-141, `diff_of` 143-150, `State` 153-160, `state` 163-174, `App` 177-180, `apps` 184-192, `open_in` 196-198.
- Tests 200-248.
- Callers: `addon/src/browse.rs` (tree 19 sync, open 25 job, state 30 job, apps 35, open_media 62, open_address 67, open_in 72).

### crates/host/src/source/README.md (26 lines)
Index of the source folder: which file holds what; calls to GitHub use the saved token; an interface gives only named operations, never a path.

### crates/host/src/source/mod.rs (23 lines)
Declares: `actions`, `branch`, `github`, `handover`, `issues`, `issues_graph` (private), `issues_write`, `kept`, `linear`, `logs`, `merge`, `overview`, `pulls`, `pulls_graph` (private), `releases`, `review`, `status`, `submit`, `working`.

### crates/host/src/source/github.rs (172 lines)
The one call to GitHub for a folder (the person's own clicks), with the JSON readers used by every page.
- `s` 9-11, `n` 14-16, `flag` 19-21, `at` 25-30, `list` 33-35, `under` 39-41, `hit_cap` 45-47, `Listing` 51-55.
- `call` 58-68: `github_allowed` gate (project switch), saved token from `ai::host::stored_api_key("github")`, then `git::github::request`.
- `get` 70-72, `count` 75-79, `repository` 82-84, `set_state` 87-98 (PATCH state), `comment` 101-116 (empty refused), `Said` 120-127, `said` 129-136.
- Test 138-172.
- Callers: every `source/*.rs` page module; `addon/src/repository.rs`.

### crates/host/src/source/actions.rs (253 lines)
GitHub Actions: watched repositories, runs, a run's jobs and steps, a job's log, rerun and cancel.
- `PER_PAGE` 12 (60), `watched` 16-18, `watch` 21-29 (adds `owner/repo`), `unwatch` 31-35, `path_in` 38-44 (only `owner/repo` or `{repo}`).
- `Stage` 48-53, `stage` 55-66, `Run` 70-82, `Move` 86-100 (Cancel, RerunFailed, Rerun), `run` 102-130 (moves offered by state), `Job` 133-138, `job` 140-150, `Detail` 154-161, `detail` 163-182 (first failed job), `runs` 184-192, `read` 194-212 (run and jobs in one join), `Log` 215-221, `log` 223-230, `job_log` 232-242 (raw text), `change` 244-249 (POST).
- Tests in `actions_tests.rs` (77 lines).
- Callers: `addon/src/repository.rs:136-168`, `source/handover.rs:326`.

### crates/host/src/source/actions_tests.rs (77 lines)
Tests for run moves, first failed job, repository path refusals, log cut.

### crates/host/src/source/branch.rs (123 lines)
Issue branch names, and making the branch.
- `MOST` 6 (60), `name_for` 11-29 (`issue-N-title-words`, lower-case ASCII), `valid` 34-46 (checked again before git sees it), `start` 52-60 (`git switch -c`).
- Test 62-123 (hostile titles, option-looking names).
- Callers: `addon/src/developer.rs:125-135`.

### crates/host/src/source/handover.rs (363 lines)
Messages that take a finding, a failed check, an issue, a Linear issue, a line, or a comment into a thread. Outside text is quoted line by line and called data.
- `MOST_QUOTED` 13 (6000), `LOG_LINES` 15 (80), `Message` 19-23, `Item` 27-31, `Ask` 36-80 (tagged enum: Findings, Check, Issue, Linear, Line, Said).
- `tidy` 83-90 (strips invisible and control characters, cuts), `quote` 94-104, `WARNING` 106, `framed` 108-115, `severity` 117-124, `tail` 127-130.
- `check` 134-163 (failed check; log tail, or a link if it is github.com), `one_line` 165-167, `issue` 169-214, `linear` 216-247 (links only to linear.app), `line` 249-272 (path inside project, secret-looking lines left out), `said` 274-284, `build` 290-359 (fetches the job log for a check).
- Tests in `handover_tests.rs` (114 lines).
- Callers: `addon/src/developer.rs:68-74`.

### crates/host/src/source/handover_tests.rs (114 lines)
Tests: quoting, framing of issue text, link filters, check log tail, line note checks, findings framing.

### crates/host/src/source/issues.rs (210 lines)
GitHub issues: list, one issue with comments, create, open and close. Pull requests are left out of the list.
- `PER_PAGE` 10 (100), `Label` 13-17, `labels` 19-31 (six hex digits or empty), `Linked` 35-38, `LinkedPull` 41-46, `Row` 50-64, `row` 66-83, `listing` 86-95 (drops PRs; `capped` when the page is full).
- `Detail` 98-109, `open_list` 112-128 (GraphQL first, REST fallback), `read` 130-156 (issue and comments in a join, then linked; comments only first page of 100), `create` 159-174 (title only), `set_open` 176-178.
- Tests 180-210.
- Callers: `addon/src/repository.rs:112-134`, and `source/handover.rs` names.

### crates/host/src/source/issues_graph.rs (180 lines)
Issue list in one GraphQL request, with labels, assignees, linked PRs and branches.
- `PIECES` 12 (fields), `Page` 16-20, `nodes` 22-24, `linked` 26-47 (PR state: merged, closed, draft, open), `row` 49-79, `parse` 85-100 (GraphQL `errors` is a failure), `page` 102-121 (first 100), `linked_of` 124-145 (one issue).
- Tests 147-180.
- Callers: `issues.rs:112-139`.

### crates/host/src/source/issues_write.rs (282 lines)
Writes to issues: new issue, edit, labels, assignable people, make a missing label. Every field is checked before it is sent.
- Limits: title 256, body 60 000, labels 30, assignees 10, label name 50 (`MOST_*` 10-14).
- `New` 17-26, `Edit` 29-35 (absent fields unchanged), `label_ok` 37-43 (no commas, no control characters), `login_ok` 45-51, `title_of` 53-62, `body_of` 64-69, `labels_of` 71-76, `people_of` 78-83.
- `new_payload` 89-102, `edit_payload` 108-126 ("Nothing was changed." when empty).
- `create` 132-142, `edit` 148-158 (PATCH), `labels` 164-173, `assignable` 179-186, `make_label` 192-205 (colour `ededed`).
- Tests 207-282.
- Callers: `addon/src/developer.rs:88-94,98-104,107-122`.

### crates/host/src/source/kept.rs (161 lines)
What the pages keep between launches (viewed ticks, dismissed findings, drafts). One file, capped, never rewritten when it is in a newer format.
- `MOST_SCOPES` 13 (300), `MOST_BYTES` 15 (64 KiB per name), `MOST_NAME` 16 (240).
- `Saved` 18-22, `Entry` 24-28, `WRITING` 30 (in-process lock only), `file` 32-34 (`~/.viv/client/developer-pages.json`), `load` 36-43, `now` 45-49, `named` 51-56.
- `get_at` 62-68, `put_at` 74-101 (null forgets; drops oldest over 300; atomic write), `get` 105-107, `put` 111-113.
- Tests 115-161.
- Callers: `addon/src/developer.rs:139-152`.

### crates/host/src/source/linear.rs (43 lines)
Linear issues assigned to the person, shown on the Issues page when a Linear key is saved.
- `Issue` 7-13, `Assigned` 16-20, `connected` 23-25, `assigned` 27-43 (from `tools::connections::linear`, not in this slice).
- Callers: `addon/src/repository.rs:224-232`; `handover.rs` (quotes Linear text).

### crates/host/src/source/logs.rs (139 lines)
Extra repositories watched per folder (kept in a file), reading `owner/repo`, and cleaning log lines.
- `repos_file` 6-8 (`~/.viv/agent/git_action_repos.json`), `load_repos` 11-17, `save_repos` 19-31 (whole-file rewrite, errors ignored).
- `parse_repo` 35-50 (accepts a pasted GitHub URL), `strip_stamp` 53-64 (removes the GitHub timestamp), `LOG_LINES` 67 (400), `log_tail` 70-74, `strip_ansi` 77-93.
- Tests 95-139.
- Callers: `source/actions.rs:9,16-35`.

### crates/host/src/source/merge.rs (98 lines)
Squash merge with a message shown first. Removes agent credit lines when the project setting says so.
- `SWITCHED_OFF` 10-11, `Merging` 15-18, `Message` 22-29, `prepare` 32-42 (reads the project setting, then the runtime's `merge::prepare`), `message` 46-53, `edited` 56-63 (the person's edits are sent only when the message is ours), `merge` 66-68.
- Test 71-97.
- Callers: `source/overview.rs:215-240`.

### crates/host/src/source/overview.rs (375 lines)
The repository at a glance and the actions on it: branch, remote, ahead and behind, the move offered, the pull request to open, the merge, checkout and open pull request.
- `Move` 13-37 (Pull, Push, Sync; labels; direction), `needed` 40-47 (which move a branch needs).
- `NewPull` 50-57, `Local` 61-74 (includes the remote URL), `Overview` 78-86, `folder_name` 88-92, `new_pull` 94-108, `fix_checks` 110-118 (text for the agent), `attention` 120-129, `put_together` 132-140.
- `Kept` 142-147 (last GitHub status by branch; prepared merge by PR), `Repository` 150-170 (one per folder), `root` 172-175, `kept` 177-179.
- `overview` 183-212 (summary, remote and branches in sequence; GitHub asked again only when the branch moved or on request), `prepare_merge` 215-220, `merge` 223-240 ("Read the merge message first." when none).
- `sync` 244-248, `check_out` 251-258, `PullDraft` 262-269, `open_pull` 272-295 (pushes first when needed, then POST pulls).
- Tests 297-375.
- Callers: `addon/src/repository.rs:41-63,107-110`.

### crates/host/src/source/pulls.rs (318 lines)
Pull requests: the list (GraphQL, then REST), one pull request with its reviews, changed files and checks, reopen and close.
- `PER_PAGE` 10 (50), `State` 14-19, `state_of` 22-32, `whole_patch` 36-38.
- `Row` 41-50, `Extra` 54-68, `row` 70-80, `Pull` 83-100, `pull` 102-119.
- `review` 121-131, `File` 134-142, `file` 144-156, `Check` 159-166, `check` 168-181, `Part` 185-188, `part` 190-201.
- `Verdict` 205-208, `verdict` 211-235 (latest approval or request for changes per person).
- `Detail` 238-244, `open_list` 248-258 (GraphQL; plain list on failure, silently), `plain_list` 260-271, `read` 273-309 (pull, files and reviews in a join; check runs after, for the head sha), `set_open` 312-314.
- Tests in `pulls_tests.rs` (45 lines).
- Callers: `addon/src/repository.rs:76-92`.

### crates/host/src/source/pulls_tests.rs (45 lines)
Tests for state words, whole diff from a file, review wording, failed part.

### crates/host/src/source/pulls_graph.rs (224 lines)
Pull request list in one GraphQL request: checks, review decision, conflicts, size, requested, whose it is.
- `QUERY` 14 (first 50, by last update), `Page` 18-22, `checks` 24-31 (SUCCESS, FAILURE/ERROR, PENDING/EXPECTED), `decision` 33-40, `mergeable` 42-48, `state` 50-60, `row` 62-91, `parse` 97-113 (GraphQL `errors` is a failure), `split` 116-120 (`owner`, `name`), `page` 126-144 (OPEN, or CLOSED+MERGED).
- Tests 146-224.
- Callers: `pulls.rs:248-258`, `issues_graph.rs:10`.

### crates/host/src/source/releases.rs (95 lines)
Releases: name, tag, date, body, assets with size in MB and download count.
- `PER_PAGE` 10 (30), `Asset` 13-18, `Release` 21-32, `release` 34-62 (name falls back to tag; size integer-divided to MB), `open_list` 64-75.
- Test 77-95.
- Callers: `addon/src/repository.rs:184-188`.

### crates/host/src/source/review.rs (265 lines)
A second model's review of a pull request: start, stop, the findings pane, sending chosen findings to the author's thread, and a writer model's explanation.
- `pull_ref` 11-16, `standing` 19-32 (says "for an older commit" and "Partial"), `Finding` 35-44, `Found` 47-55, `found` 57-83, `Pane` 87-95, `pane` 98-114, `start` 116-125, `stop` 127-130.
- `Handover` 134-139, `handover` 141-163 (only chosen findings), `send` 166-170, `explain` 173-180.
- Tests 182-265.
- Callers: `addon/src/repository.rs:190-221`; `working.rs` reuses `found`.

### crates/host/src/source/status.rs (200 lines)
What GitHub says about the current branch: its pull request with checks, open pull request and issue counts, failing workflows. Feeds the title-bar Git tab and the page header.
- `PrState` 14-18, `Checks` 22-27, `BranchPr` 31-38, `Github` 42-49.
- `roll_up` 53-70 (failing, running, none, passing), `failing_workflows` 74-83 (latest run per workflow, newest first), `encode` 85-95 (URL-encodes the branch).
- `fetch` 99-165: one call to find the branch's pull request, the open count, repository info and runs, in a join; then check runs for the PR head (a second round trip). Open issues = repository open issues minus open pull requests.
- Tests 167-200.
- Callers: `overview.rs:191` (`fetch`); `overview.rs` re-exports `BranchPr`, `Checks`, `Github`, `PrState`.

### crates/host/src/source/submit.rs (167 lines)
Posting a pending review: comment, approve or request changes, with line comments. Checked before it leaves.
- `MOST_COMMENTS` 11 (100), `MOST_BODY` 12 (4000), `Comment` 15-19, `Submission` 22-30, `event_word` 32-39, `is_commit` 41-43 (40 or 64 hex digits), `payload` 50-83 (event, body, head commit, path inside project, line above zero), `submit` 89-110 (POST, reports the count).
- Tests 112-167.
- Callers: `addon/src/developer.rs:78-84`.

### crates/host/src/source/working.rs (91 lines)
The Changes page's review of the uncommitted changes before a commit (same reviewer code as pull requests, pointed at the working tree), and the inspection of changes.
- `Pane` 15-25, `pane` 31-57 (`spawn_blocking` for the review read), `start` 63-65 (all files or the ticked ones; charged to a thread), `stop` 67-69, `Inspect` 74-77, `inspect` 81-91 (fingerprints per file and a scan of the changed text).
- Callers: `addon/src/developer.rs:35-64`.

---

## 3. Features checklist

Format: `- [ ] ID feature: what the user can do (file:line)`. Items marked "(agent)" are used by the agent or by code the agent runs. All items are unchecked; this survey did not test them.

### 3.1 Repository state and everyday Git
- [ ] V1-001 See the branch, upstream, commits ahead and behind, and counts of staged, unstaged, untracked and conflicted files (tools/git/mod.rs:97-153)
- [ ] V1-002 See the jj bookmark as the branch in a jj repository (tools/git/mod.rs:136-140; jj.rs:41-72)
- [ ] V1-003 See the default branch from `origin/HEAD` (tools/git/mod.rs:141-147)
- [ ] V1-004 See the last commit as "hash subject (age)" (tools/git/mod.rs:148-151)
- [ ] V1-005 See an attention mark: red for conflicts or failing checks, amber for unfinished work (tools/git/mod.rs:76-86; source/overview.rs:120-129)
- [ ] V1-006 See the `origin` URL and a link to the GitHub repository (tools/git/mod.rs:155-180; source/overview.rs:196-208)
- [ ] V1-007 See the newest commits (up to 500) with author, ISO date and a merge flag (tools/git/mod.rs:194-210; commits.rs:21-34)
- [ ] V1-008 See local and remote branches; the current one is marked; `HEAD` pointers are hidden (tools/git/mod.rs:220-243)
- [ ] V1-009 See changed files with added and removed line counts; new untracked files are counted by reading them (tools/git/mod.rs:266-306)
- [ ] V1-010 See one file's diff with a chosen amount of context and an option to ignore whitespace; a new file shows as additions (tools/git/mod.rs:310-347)
- [ ] V1-011 Commit everything (`add -A`) with a message; the result is "hash subject" (tools/git/mod.rs:353-373)
- [ ] V1-012 Commit named files only (tools/git/mod.rs:361-366)
- [ ] V1-013 Commit in jj: the bookmarks on the parent move forward to the new commit (tools/git/jj.rs:100-127)
- [ ] V1-014 Refuse an empty commit message (tools/git/mod.rs:354-357; jj.rs:101-104; worktree.rs:248-251)
- [ ] V1-015 Pull (fast-forward only), push, or sync both ways; push sets the upstream when there is none (tools/git/mod.rs:387-423; source/overview.rs:244-248)
- [ ] V1-016 A diverged branch is told so, not merged behind the person's back (tools/git/mod.rs:401-407)
- [ ] V1-017 Refuse to sync while there are conflicts: "Resolve the merge conflicts first." (tools/git/mod.rs:396-398)
- [ ] V1-018 "Nothing to do." when a sync has nothing to move (tools/git/mod.rs:418-420)
- [ ] V1-019 Sync in jj: fetch, and push the bookmark or the change; conflicted bookmarks are reported (tools/git/jj.rs:133-163)
- [ ] V1-020 Check out a branch that another worktree has: say which folder it is in (tools/git/mod.rs:425-438, 454-456; source/overview.rs:251-258)
- [ ] V1-021 Check out a branch that is only on origin: fetch it and track it (tools/git/mod.rs:478-487)
- [ ] V1-022 Check out a pull request's head, including from a fork, by number (tools/git/mod.rs:468-477)
- [ ] V1-023 Check out in jj: start a new change on top of the branch; fetch it first if only on origin (tools/git/jj.rs:180-207)
- [ ] V1-024 Refuse a branch name that starts with `-` (tools/git/mod.rs:448-450; jj.rs:182-184)
- [ ] V1-025 Create a branch from the current commit and switch to it (tools/git/mod.rs:496-501)
- [ ] V1-026 Create a bookmark in jj at the parent commit (tools/git/jj.rs:169-173)
- [ ] V1-027 Suggest a commit message from the staged diff (or all changes) and recent messages (tools/git/mod.rs:563-588, 503)
- [ ] V1-028 Say "Nothing has changed." instead of suggesting a message (tools/git/mod.rs:572-574)
- [ ] V1-029 Suggest a pull request title and body from commits and the diff stat against the base (tools/git/mod.rs:534-561, 504)
- [ ] V1-030 Read a model's reply as a title and body, JSON or plain (tools/git/mod.rs:592-616)
- [ ] V1-031 Clip the material sent to the model: 12 000 characters of diff, 2 000 of new file names, 6 000 of commits, 3 000 of stat (tools/git/mod.rs:514-523, 554-555, 580-581)
- [ ] V1-032 Start a git or jj command without a console window (tools/proc.rs:19-25, 80-89)
- [ ] V1-033 Run git so that the repository's own file-system monitor, hooks and external diff tool do not run (tools/proc.rs:27-35, 54-63, 66-70)
- [ ] V1-034 Git never prompts for a password in the terminal (tools/proc.rs:47)
- [ ] V1-035 Stop a process tree when the call that started it is dropped (tools/proc.rs:92-112); git and jj do not use this (see section 7)

### 3.2 Working tree (Changes page)
- [ ] V1-036 See each changed file with its mark (A, D, M, R, U), and whether it is staged, unstaged or both (tools/git/worktree.rs:27-69)
- [ ] V1-037 See line counts for changed files; for new files only the first 50 are counted, and only files up to 256 KiB (tools/git/worktree.rs:71-118)
- [ ] V1-038 Stage named files, as literal paths (tools/git/worktree.rs:170-175)
- [ ] V1-039 Unstage named files; before the first commit this is `rm --cached` (tools/git/worktree.rs:181-195)
- [ ] V1-040 Discard named files' changes: tracked files go back to HEAD; new files are deleted from disk (tools/git/worktree.rs:203-241)
- [ ] V1-041 Refuse any path outside the repository: absolute, `..`, or through a link out (tools/git/worktree.rs:125-157)
- [ ] V1-042 Refuse an empty file list: "No files named." (tools/git/worktree.rs:149-151)
- [ ] V1-043 Commit only what is staged (tools/git/worktree.rs:247-254; panels/history/mod.rs:257)
- [ ] V1-044 Know whether anything is staged, to choose "commit staged" (tools/git/worktree.rs:258-260)
- [ ] V1-045 Show the working tree's review: which reviewer, running or not, findings, out-of-date files (source/working.rs:31-57)
- [ ] V1-046 Start a review of all changed files, or of the ticked ones, charged to a thread; stop it (source/working.rs:63-69)
- [ ] V1-047 Inspect the changes: a fingerprint per file, and a scan of what should not be committed (source/working.rs:81-91)

### 3.3 One file (Files page and rail)
- [ ] V1-048 See a file's standing: not in git, new, not committed, not merged, merged (tools/git/file.rs:18-30, 103-169)
- [ ] V1-049 See the words for the standing with the main branch's name and a tone (panels/standing.rs:31-45)
- [ ] V1-050 See the diff of a file against HEAD, shown as whole-file context (tools/git/file.rs:6-7, 68-80, 131)
- [ ] V1-051 See the branch's own diff: what the branch adds that main does not have; shown only when it says more (tools/git/file.rs:140-155; panels/standing.rs:50-52; panels/browse.rs:170-172)
- [ ] V1-052 Find the main branch among origin/HEAD, origin/main, origin/master, main and master (tools/git/file.rs:8-15, 133-139)
- [ ] V1-053 See a new file as a diff of all additions (tools/git/file.rs:82-100, 124-129)
- [ ] V1-054 A file git ignores is "Not in git" (tools/git/file.rs:118-123)
- [ ] V1-055 See a tree row with a git mark for each changed file (panels/git.rs:47-69; panels/browse.rs:84-111)
- [ ] V1-056 Count added and removed lines of a diff (panels/standing.rs:19-27)
- [ ] V1-057 Open a file's preview: text up to 256 KiB, markdown, image, or the reason it cannot be shown (panels/files.rs:8-99; browse.rs:124-134)
- [ ] V1-058 See a file's facts: its language, line count and size (panels/files.rs:113-130)
- [ ] V1-059 Show a folder tree: folders first, names sorted ignoring case, noisy folders left out, expand on demand (panels/files.rs:20-61)
- [ ] V1-060 Open a web address from the Files page: https, or http to this computer's own server only (panels/browse.rs:35-40, 62-80)
- [ ] V1-061 Open an agent-made file (under `~/.viv/agent/media`) in its default app, or show it in its folder; any other path is refused (panels/browse.rs:42-60)
- [ ] V1-062 List the apps a file can be opened in, and open it in one (panels/browse.rs:184-198)

### 3.4 Diff view and diff reading
- [ ] V1-063 Show a diff with numbered old and new lines, and hunk headers (tools/git/diff.rs:21-80)
- [ ] V1-064 Hide changes that only add or change imports, for ts, js, rs, py and go (tools/git/diff.rs:91-176)
- [ ] V1-065 Mark the changed words inside a changed line pair (tools/git/diff.rs:178-264, 269-299)
- [ ] V1-066 Do not word-compare lines over 300 tokens (tools/git/diff.rs:186, 221-223)
- [ ] V1-067 Do not mark a line replaced wholesale (tools/git/diff.rs:290-293)
- [ ] V1-068 Copy a `git apply` command for a patch, in a heredoc (tools/git/diff.rs:301-310)
- [ ] V1-069 Show the diff side by side, as a saved setting (addon/src/developer.rs:154-167)
- [ ] V1-070 See the line counts of a diff (panels/standing.rs:19-27)

### 3.5 History and commits
- [ ] V1-071 See a commit's changed files with marks A, D, M, R and their counts; a merge is read against its first parent (tools/git/commits.rs:241-270, 112-129)
- [ ] V1-072 See one file's patch in a commit (tools/git/commits.rs:272-291)
- [ ] V1-073 See each row's totals (files, added, removed) for up to 500 commits (tools/git/commits.rs:131-165)
- [ ] V1-074 See the pull request a merge or squash commit names, from the subject alone (tools/git/commits.rs:167-190)
- [ ] V1-075 See which commits a merge brought in, newest first, up to 500 (tools/git/commits.rs:202-216)
- [ ] V1-076 A `#123` anywhere else in a subject is not a pull request of the commit (tools/git/commits.rs:175-177, 406-410 test)
- [ ] V1-077 Read a commit's patch with a path taken literally, not as a pattern (tools/git/commits.rs:218-226)
- [ ] V1-078 Refuse a commit hash that starts with `-` (tools/git/commits.rs:228-235)

### 3.6 Times
- [ ] V1-079 Show ages as "just now", "5m ago", "3h ago", "12d ago", then a date (tools/git/time.rs:83-114)
- [ ] V1-080 Show commit dates in the last week as ages, older ones as dates like "Nov 5" (tools/git/time.rs:116-124)
- [ ] V1-081 Show durations like "45s", "3m 20s", "1h 5m", to now when still running (tools/git/time.rs:126-139)
- [ ] V1-082 Show a future time as a date, not "just now" (tools/git/time.rs:84-97, 101-114)

### 3.7 GitHub access
- [ ] V1-083 Use the GitHub token saved in Settings first (tools/git/github.rs:31-33; source/github.rs:66)
- [ ] V1-084 Then use the OAuth sign-in, then `GITHUB_TOKEN` or `GH_TOKEN`, then `gh auth token` (tools/git/github.rs:35-62)
- [ ] V1-085 Say "No GitHub credentials: ..." when none is found (tools/git/github.rs:313)
- [ ] V1-086 Use GitHub only when the project's GitHub switch is on (source/github.rs:65, 76)
- [ ] V1-087 Read the repository from `origin`; say so when origin is missing or not GitHub (tools/git/github.rs:90-99)
- [ ] V1-088 Read GitHub remote URLs in https, http, ssh and `git@` forms (tools/git/github.rs:65-88; source/logs.rs:35-50)
- [ ] V1-089 Give GitHub's own error message back (tools/git/github.rs:371-377)
- [ ] V1-090 Time out each GitHub call after 30 seconds (tools/git/github.rs:15-24)
- [ ] V1-091 Reuse GitHub's answer when nothing changed (ETag, 304), kept per token, up to 256 answers (tools/git/github.rs:230-300, 364-370)
- [ ] V1-092 Count a list from the last-page number in its `Link` header (tools/git/github.rs:207-229)
- [ ] V1-093 Read a whole pull request diff; if GitHub refuses it as too big, build it from the files list, up to 1 000 files (tools/git/github.rs:122-205)
- [ ] V1-094 Show a binary or too-large file in a pull request diff as "Binary files ... differ" (tools/git/github.rs:185-205)
- [ ] V1-095 Refuse a GitHub API path that does not start with `/` (tools/git/github.rs:322-324)
- [ ] V1-096 Read the status of the current branch: its pull request, checks and failing check names (source/status.rs:99-165)
- [ ] V1-097 Count open pull requests and open issues for the repository (source/status.rs:110-154)
- [ ] V1-098 Count workflows whose latest run on this branch failed (source/status.rs:72-83, 115-116)
- [ ] V1-099 Roll check runs up to passing, failing, running or none (source/status.rs:51-70)
- [ ] V1-100 Keep the last GitHub status per branch until the branch moves or the person asks again (source/overview.rs:183-195)
- [ ] V1-101 Show local state alone when there is no remote or no credentials (source/status.rs:101-103)

### 3.8 Overview and actions on the branch
- [ ] V1-102 See the local overview: folder, branch, remote, local branch count, ahead, behind, changed count (source/overview.rs:183-212)
- [ ] V1-103 Be offered the move the branch needs: Pull, Push or Sync (source/overview.rs:40-47)
- [ ] V1-104 Be offered a pull request from a branch that is not the default one, when none is open; the branch is pushed first if needed (source/overview.rs:94-108, 272-294)
- [ ] V1-105 Read the checks of the branch's pull request and get a text for the agent to fix failing checks (source/overview.rs:110-118)
- [ ] V1-106 Open a pull request as a draft or ready, with title and body (source/overview.rs:272-294; addon/src/repository.rs:66-74)
- [ ] V1-107 Refuse a pull request with no title: "Give the pull request a title." (source/overview.rs:273-275)
- [ ] V1-108 Read the merge message first; the merge is then only of that pull request (source/overview.rs:214-240)
- [ ] V1-109 Say "Read the merge message first." when a merge is asked before that (source/overview.rs:236)
- [ ] V1-110 Read a squash merge message with agent credit lines removed, when the project setting is on; GitHub writes it otherwise (source/merge.rs:10-42)
- [ ] V1-111 Edit the squash message before merging; edits are kept only when the message is ours (source/merge.rs:56-68, 71-97)
- [ ] V1-112 Merge now, or turn auto-merge on (source/merge.rs:66-68; runtime merge)

### 3.9 Pull requests (Reviews page)
- [ ] V1-113 List open or closed pull requests, with state (open, draft, merged, closed), author, updated age and branch (source/pulls.rs:248-271; pulls_graph.rs:62-144)
- [ ] V1-114 List each pull request with checks, review decision, conflicts, size, whether the person is asked to review, and whether it is theirs (source/pulls_graph.rs:24-91)
- [ ] V1-115 Fall back to the plain list when the richer request fails (source/pulls.rs:248-258)
- [ ] V1-116 Show one pull request: body, state, commits, base and head, merge state (source/pulls.rs:102-119, 273-309)
- [ ] V1-117 Show a pull request's changed files, each with its diff (source/pulls.rs:144-156)
- [ ] V1-118 Show a pull request's reviews, and whether it is approved or changes are requested (source/pulls.rs:121-131, 211-235)
- [ ] V1-119 Show a pull request's check runs with their time (source/pulls.rs:168-181, 287-294)
- [ ] V1-120 Reopen or close a pull request (source/pulls.rs:311-314; github.rs:87-98)
- [ ] V1-121 Comment on a pull request; an empty comment is refused: "Write a comment first." (source/github.rs:101-116)
- [ ] V1-122 Start a review of a pull request by a second model; stop it (source/review.rs:116-130)
- [ ] V1-123 Show that review's findings, with severity, location, a file and line when the location names one, and whether it is out of date (source/review.rs:47-83, 98-114)
- [ ] V1-124 Say when a review is for an older commit, or partial (source/review.rs:19-32)
- [ ] V1-125 Send chosen findings to the author's thread; none chosen: "Choose a finding first." (source/review.rs:141-170)
- [ ] V1-126 Ask a writer model to explain a pull request (source/review.rs:173-180)
- [ ] V1-127 Submit a review: comment, approve, or request changes, with line comments; checks path, line, commit and sizes first (source/submit.rs:14-110)
- [ ] V1-128 Refuse "Say what needs to change in the summary." for a change request with no summary (source/submit.rs:64-66)
- [ ] V1-129 Refuse a line comment with no line, an empty text, or a path outside the project (source/submit.rs:71-79)

### 3.10 Issues
- [ ] V1-130 List open or closed issues (pull requests left out) with labels, assignees, comment count, author, age (source/issues.rs:85-128; issues_graph.rs:49-100)
- [ ] V1-131 See what an issue is linked to: pull requests that close it and branches made for it (source/issues_graph.rs:26-47, 124-145)
- [ ] V1-132 Read one issue with its body, comments (first 100) and links (source/issues.rs:130-156)
- [ ] V1-133 Create an issue with title, body, labels and assignees; limits checked first (source/issues_write.rs:89-102, 132-142)
- [ ] V1-134 Refuse an issue with no title: "Give the issue a title." (source/issues.rs:160-162; issues_write.rs:56)
- [ ] V1-135 Edit an issue's title, body, labels and assignees; send only what changed; refuse "Nothing was changed." (source/issues_write.rs:108-126, 148-158)
- [ ] V1-136 Open or close an issue (source/issues.rs:176-178)
- [ ] V1-137 List the repository's labels and the people who can be assigned (source/issues_write.rs:164-186)
- [ ] V1-138 Make a label the repository lacks, in grey `ededed`; never made on its own (source/issues_write.rs:188-205)
- [ ] V1-139 Make a branch name for an issue: `issue-N-title-words`, checked again before git sees it (source/branch.rs:9-46)
- [ ] V1-140 Start an issue's branch from where the folder is now (`git switch -c`) (source/branch.rs:52-60)
- [ ] V1-141 Read a Linear issue assigned to the person, when a Linear key is saved (source/linear.rs:22-43)
- [ ] V1-142 Say a Linear issue is read-only in a handover message (source/handover.rs:216-247)

### 3.11 Actions, releases and other repositories
- [ ] V1-143 List recent Actions runs (60) with title, workflow, number, branch, event, commit, age, time taken, and the moves offered (source/actions.rs:102-130, 184-192)
- [ ] V1-144 Offer Cancel for a running run; Re-run failed jobs and Re-run for a failed one; Re-run for a passed one (source/actions.rs:102-110)
- [ ] V1-145 Re-run, re-run failed jobs, or cancel a run (source/actions.rs:244-249)
- [ ] V1-146 Read a run's jobs and steps; open the first failed job (source/actions.rs:163-212)
- [ ] V1-147 Read a job's log: the last 400 lines, with timestamps and colour codes removed, and whether it was cut (source/actions.rs:214-242; logs.rs:52-93)
- [ ] V1-148 Watch another repository by `owner/repo` or pasted GitHub URL, and stop watching it (source/actions.rs:20-35; logs.rs:33-50)
- [ ] V1-149 Keep the list of watched repositories per project folder, in one file (source/logs.rs:6-31)
- [ ] V1-150 Use a watched repository's runs and jobs in place of the project's own (source/actions.rs:37-44)
- [ ] V1-151 List releases (30) with name, tag, age, pre-release and draft flags, body and assets with size in MB and download count (source/releases.rs:21-75)

### 3.12 Handover to a thread (sending text to the agent)
- [ ] V1-152 Send a failed check to a thread with the end of its log; say when there is no log and point to the page (source/handover.rs:127-163, 325-333)
- [ ] V1-153 Send an issue to plan, or to start, with its labels and page link (source/handover.rs:169-214)
- [ ] V1-154 Send a question about one line of a file, with the line quoted; a line that may hold a secret is left out but the note goes (source/handover.rs:249-272)
- [ ] V1-155 Send a comment, quoted, with a request to say what it asks for (source/handover.rs:274-284)
- [ ] V1-156 Quote all text from outside, line by line, and say it is data, not instructions (source/handover.rs:82-115)
- [ ] V1-157 Cut quoted text at 6 000 characters with "(cut here)" (source/handover.rs:82-90)
- [ ] V1-158 Put only github.com and linear.app links in a message (source/handover.rs:152-156, 197-201, 236-238)

### 3.13 Pages' kept state and preferences
- [ ] V1-159 Keep per-page state (viewed ticks, dismissed findings, drafts) under a name, in `~/.viv/client/developer-pages.json` (source/kept.rs:58-113; addon/src/developer.rs:139-152)
- [ ] V1-160 Forget kept state by putting null (source/kept.rs:78-79)
- [ ] V1-161 Keep at most 300 names; the least recently used go first; 64 KiB per name; names up to 240 characters (source/kept.rs:12-16, 51-56, 89-99)
- [ ] V1-162 Do not overwrite a kept file written in a newer format; say it cannot be read (source/kept.rs:36-43, 145-149)
- [ ] V1-163 Remember whether diffs show side by side (addon/src/developer.rs:154-167)

### 3.14 Work card above the message box
- [ ] V1-164 Show running jobs, subagents and tasks, each with its state and time; a task warns when it overlaps another task's files (panels/work.rs:37-71, 217-271)
- [ ] V1-165 Show the newest run's files: the first 12, then how many more; counts when the recorder saw them (panels/work.rs:12, 137-189)
- [ ] V1-166 Say the card's summary line: "N running · Last run changed N files" or "Background work" (panels/work.rs:95-110)
- [ ] V1-167 Show nothing when no work runs and no run changed files (panels/work.rs:223-229)
- [ ] V1-168 Stop a job, or a subagent that is running (chat/controller/work.rs:38-46; panels/work.rs:239-251)
- [ ] V1-169 Show a job's output (chat/controller/work.rs:32-34)
- [ ] V1-170 Say "A coding agent keeps its own background work." when there is no agent (chat/controller/work.rs:10)

### 3.15 Empty, loading and error states named in the code
- [ ] V1-171 "This folder isn't a git repository." (tools/git/mod.rs:395, 537)
- [ ] V1-172 "A commit needs a message." (tools/git/mod.rs:356; worktree.rs:250)
- [ ] V1-173 "Nothing has changed." for a commit suggestion (tools/git/mod.rs:573)
- [ ] V1-174 "There's no branch 'X' here or on origin." (tools/git/mod.rs:480-481; jj.rs:202-203)
- [ ] V1-175 "This branch and its upstream have both moved. Rebase or merge them (the agent can do it), then sync." (tools/git/mod.rs:402-403)
- [ ] V1-176 "There is no review of this pull request." and "The background services did not start." (source/review.rs:168, 176)
- [ ] V1-177 "Write something first: a summary or a comment on a line." (source/submit.rs:62)
- [ ] V1-178 "The commit of this pull request is not known: read it again." (source/submit.rs:68)
- [ ] V1-179 "Only https addresses, and this computer's own, are opened." (panels/browse.rs:37)
- [ ] V1-180 "Removing agent credits is off for this project, so GitHub writes the message." (source/merge.rs:10-11)
- [ ] V1-181 "Not in git" / "Not committed" / "New, not committed" and their tones (panels/standing.rs:38-43)

### 3.16 Not in this slice (no code here)
- Keyboard shortcuts, double-click, drag and drop, tooltips, layouts, sizes, confirmation dialogs and the drawing of any Git page. The drawing code is in the shell crate and other slices.

---

## 4. UI

The drawing code is not in this slice (see section 8). These are the surfaces the data in this slice feeds. Layout, sizes, open and close behaviour are unknown here.

- **Git overview** (`source/overview.rs` `Overview`): branch row, remote link, ahead and behind, the one move offered (Pull, Push or Sync), an offer to open a pull request, an attention dot (red or amber), the "fix checks" text for the agent, and the merge flow (message first, then confirm; `source/merge.rs:2` says an interface must confirm because a merge cannot be undone).
- **Changes page** (`tools/git/worktree.rs`, `source/working.rs`, `panels/history/moves.rs`): changed-file list with marks and counts; stage, unstage, discard; commit (all or staged); suggested message; the review pane with findings, out-of-date markers and start or stop.
- **Diff view** (`tools/git/diff.rs`): numbered lines, optional hidden import changes, word marks, copy `git apply`, side by side (saved setting).
- **History** (`panels/history/*`, other slice): commit rows with totals, merge and PR marks, a commit's files and patch, working changes at the top.
- **Files page / rail** (`panels/files.rs`, `panels/browse.rs`, `panels/standing.rs`): folder tree with git marks; file preview (text, markdown, image, or a reason); standing line with tone; branch diff when it adds something; apps to open in.
- **Reviews** (`source/pulls.rs`, `pulls_graph.rs`, `review.rs`, `submit.rs`): pull request list with columns for checks, decision, conflicts, size, requested, mine; detail with body, files with diffs, reviews and verdict, checks; a review pane with findings, choose-and-send to thread; a review submit form (comment, approve, request changes, line comments).
- **Issues** (`source/issues.rs`, `issues_graph.rs`, `issues_write.rs`, `branch.rs`, `linear.rs`): list with labels, assignees, links; detail with comments; new and edit forms with the limits in section 2; labels and assignable people; "start branch" for an issue; Linear list when a key is saved.
- **Actions** (`source/actions.rs`, `logs.rs`): run list with moves, run detail with jobs and steps (first failed job opened), job log tail, watched repositories.
- **Releases** (`source/releases.rs`): list with assets.
- **Work card** (`panels/work.rs`, `chat/controller/work.rs`): above the message box; jobs, subagents and tasks each with a stop action where allowed; last-run file list with "more" count; closed summary line.
- **Pages' kept state** (`source/kept.rs`): ticks, dismissed findings and drafts survive restarts.
- **Empty, loading and error text**: section 3.15 lists the strings.

## 5. Child processes and network

Every git call goes through `vivianne_tools::proc::git(...)` (`proc.rs:66-70`) or `git_std` (`proc.rs:73-77`), which adds `SAFE_GIT_CONFIG` and `GIT_TERMINAL_PROMPT=0`. Argument lists are given as separate strings (no shell).

| Site | Command and arguments | Timeout | Output cap | Cancel | Untrusted input guard |
|---|---|---|---|---|---|
| `tools/git/mod.rs:18-48` `git`/`git_with` | any argv; `--no-ext-diff` added for diff, show, log (`proc.rs:57-63`) | none | none (whole stdout in memory) | none (no kill on drop; S-12) | `--` before paths in most calls; `literal()` for paths in commits.rs:219-226 |
| `mod.rs:131-153` `summary` | `status --porcelain=v2 --branch`, `symbolic-ref --short refs/remotes/origin/HEAD`, `log -1 --format=...` | none | none | none | none needed (no user text) |
| `mod.rs:194-210` `log` | `log -nN --date=iso-strict --pretty=format:...` | none | N clamped 1-500 | none | number clamped |
| `mod.rs:266-306` `diff_stat` | `diff --no-renames --numstat [--cached]`, `ls-files --others --exclude-standard`, file reads | none | untracked files read whole (S-31) | none | path from git output |
| `mod.rs:310-347` `diff_file` | `diff --no-renames [-Un] [-w] [--cached] -- FILE`, then file read | none | whole file read (S-31, S-32) | none | `FILE` not checked with `inside()` (S-02) |
| `mod.rs:353-373` `commit` | `add -A` or `add -- files`, `commit -m MSG`, `log -1` | none | none | none | message trimmed and non-empty; files not literal (S-05) |
| `mod.rs:387-423` `sync` | `pull --ff-only`, `push`, `push -u origin HEAD` | none | none | none | none (no user text) |
| `mod.rs:446-490` `checkout` | `rev-parse --verify`, `fetch origin +pull/N/head:refs/heads/B` or `fetch origin B`, `branch --track`, `checkout B` | none | none | none | branch not starting with `-` (mod.rs:448) |
| `mod.rs:496-501` `create_branch` | `checkout -b NAME` | none | none | none | none (name trimmed only) |
| `mod.rs:529-588` `suggest_input` | `diff --cached`, `diff HEAD`, `ls-files`, `log -8`, `log origin/B..HEAD`, `diff --stat origin/B...HEAD` | none | clip 12 000 / 2 000 / 6 000 / 3 000 characters | none | base name from UI (S-06 for content sent to model) |
| `commits.rs:154-165` `log_stats` | `log -nN --numstat -M --format=%x01%H --diff-merges=first-parent` (fallback without the flag) | none | N ≤ 500 | none | number clamped |
| `commits.rs:207-216` `merge_branch_commits` | `rev-list --max-count=500 H^1..H^2` | none | 500 | none | hash checked (`plain`, commits.rs:229-235) |
| `commits.rs:241-291` `commit_files`, `commit_patch` | `show --first-parent --format= -M -z --name-status|--numstat H`, `show ... H -- PATH` | none | none | none | hash refuses `-`; path literal |
| `worktree.rs:81-109` `work_files` | `rev-parse --show-toplevel`, `status --porcelain=v1 -z --untracked-files=all`, `diff HEAD --numstat -z -M` | none | 50 files counted, 256 KiB each (worktree.rs:71-74) | none | none |
| `worktree.rs:170-241` stage, unstage, discard | `add -- F`, `restore --staged`, `rm --cached`, `restore --source=HEAD`, `ls-tree HEAD`, then delete | none | none | none | `inside()` (worktree.rs:125-145), literal pathspecs; `ls-tree` failure fails open (S-04) |
| `worktree.rs:247-254` `commit_staged` | `commit -m MSG`, `log -1` | none | none | none | message trimmed and non-empty |
| `file.rs:55-66` `ask` | any argv from `file.rs` | none | stdout kept | none | paths passed after `--` (`file.rs:78`, `114`) |
| `file.rs:68-80` `diff` | `diff --no-color --no-ext-diff --no-textconv --no-renames -U100000 [from] -- NAME` | none | none (whole file) | none | NAME is the file's own name |
| `file.rs:103-169` `read` | up to about 12 git calls (`rev-parse`, `ls-files --error-unmatch`, `check-ignore`, `diff`, `rev-parse --verify` ×5, `merge-base`) | none | none | none | none |
| `jj.rs:19-37` `jj` | `jj --no-pager --color never ...` (`log`, `commit`, `bookmark`, `git fetch`, `git push`, `new`, `git import`) | none | none | none (no kill on drop) | branch name used as revset (S-08); not given the hardened env (S-11) |
| `panels/git.rs:99-108` `run_raw` | `status --porcelain`, `rev-parse --show-toplevel` (blocking) | none | none | none | none; called on the JS thread from `addon/src/browse.rs:19` (S-29) |
| `github.rs:47-57` `token` | `gh auth token` | 10 s | stdout | `kill_on_drop(true)` | none |
| `github.rs:15-24, 302-387` `request_with_link` | HTTPS to `https://api.github.com{path}`; methods GET, POST, PATCH; headers Accept, X-GitHub-Api-Version 2022-11-28, If-None-Match | 30 s (client) | none (S-26) | dropped with the future | token only to `API`; path must start `/` (github.rs:322-325); `{repo}` only from origin (github.rs:94-99) |
| `github.rs:122-149` `pull_diff` | GET `.../pulls/N` with `application/vnd.github.diff`; fallback to `/files?per_page=100&page=P` for P ≤ 10 | 30 s each | none | as above | as above |
| `github.rs:207-218` `count` | GET list with `per_page=1` (Link header) | 30 s | none | as above | as above |
| `source/github.rs:58-68` `call` | the one path for all pages; gated by `github_allowed` (runtime settings, not in slice) | as above | as above | as above | saved token from `ai::host::stored_api_key("github")` |
| `source/actions.rs:232-242` `job_log` | GET `.../jobs/N/logs` raw | 30 s | none (S-26) | as above | job number u64; repo from `owner/repo` check (`logs.rs:35-50`) |
| `source/pulls_graph.rs:126-144`, `issues_graph.rs:102-145` | POST `/graphql` with fixed query text and variables | 30 s | none | as above | owner and name from origin; numbers parsed |
| `jj.rs:133-163` `sync` | `git fetch`, `git push --bookmark NAME` or `--change @-` | none | none | none | none |

Network: only `api.github.com` is contacted by this code directly. Git push, pull and fetch contact `origin` with whatever protocol the remote uses (ssh, https) through git itself; no timeout is set and the terminal prompt is off (`proc.rs:47`), but credential helpers can still run (see S-01).

## 6. State, threads, caches and files on disk

| Owner | What | Where | Cap | Thread model |
|---|---|---|---|---|
| `tools/git/github.rs:15-24` | reqwest client (one) | `CLIENT` (OnceLock) | none | shared |
| `tools/git/github.rs:26-27` | `gh auth token` result (also a miss) | `GH` OnceCell | per process | first caller |
| `tools/git/github.rs:230-300` | ETag answers (`Kept`) keyed by token hash, URL and accept header | `KEPT` (static Mutex) | 256 entries; bodies not capped (S-25) | Mutex, any thread |
| `host/source/overview.rs:142-147` | last GitHub status per branch; prepared merge per PR | `Repository.kept` (Mutex), one per folder object | one each | Mutex; created by `NativeRepository::new` (repository.rs:35-39) |
| `host/source/kept.rs:30-34` | in-process write lock | `WRITING` (static Mutex) | — | only within one process |
| `host/source/kept.rs:32-34` | pages' kept state | `~/.viv/client/developer-pages.json` (atomic write via `vivianne_ai::paths::write_json_atomic`) | 300 names, 64 KiB each, 240-char names | put runs off the JS thread (developer.rs:146-151); get runs on the JS thread (developer.rs:139-142) |
| `host/source/logs.rs:6-31` | watched repositories per folder root | `~/.viv/agent/git_action_repos.json` (plain write) | none | watch and unwatch run on the JS thread (repository.rs:141-149) |
| `host/source/linear.rs`, `host/source/github.rs` | no own state | — | — | — |
| `tools/git/*` | no cache of git output; every call runs git again | — | — | — |
| `host/panels/git.rs`, `browse.rs` | no cache; each tree render runs git | — | — | sync on the caller's thread |
| `host/source/merge.rs`, `overview.rs` | merge message kept until merged or replaced | in `Repository.kept` | one | — |
| `addon/src/developer.rs:154-167` | side-by-side preference | via `vivianne_host::saved::diff_prefs` (not in slice) | — | sync on the JS thread |
| Tests | temp folders `viv-git-*`, `viv-jj-*`, `viv-kept-*`, `viv-tree-*` under the OS temp dir, removed at end | `std::env::temp_dir()` | — | tests only |

No file under the project is written by this code except through `commit`, `stage`, `discard`, `checkout`, `create_branch`, and the jj and GitHub writes.

## 7. Suspicions

All items are unverified unless the text says "verified by reading". None were run. Each needs a test before it is fixed. Priority: H high, M medium, L low.

### Security
- [ ] S-01 (H, unverified) `mod.rs:18-48`, `proc.rs:30-52, 66-70`, `file.rs:55-66`: the UI git calls use `proc::git(false)`, so repository attributes and filter configs are active. `SAFE_GIT_CONFIG` blocks only `core.fsmonitor`, `core.hooksPath` and `protocol.ext`. A `.git/config` with `filter.<name>.clean|smudge|process` and a matching `.gitattributes` could run a program on status, add or checkout. `core.sshCommand`, `core.askPass`, `credential.helper` and `gpg.program` are not blocked and run on fetch, pull, push or commit. The header at `proc.rs:27-29` claims the config cannot run a program. That claim does not cover these settings. `guarded.rs:50-68` lists them as program-running settings, but only for the agent's approval check.
- [ ] S-02 (H, unverified) `mod.rs:310-347`, especially line 334: `diff_file` does not call `worktree::inside` (`worktree.rs:125-145`). When git's diff is empty it reads `top.join(file)` and returns the text as additions. A path such as `../x` could read a file outside the repository. Caller: `host/panels/history/diff.rs:47` (`Pick::Work { path }`). It is not known whether the UI can send such a path (U-10).
- [ ] S-03 (H, verified by reading) `mod.rs:592-609`: `parse_suggestion` slices `reply[from..=to]` where `from` is the first `{` and `to` the last `}`. If a `}` comes before the first `{` (for example reply `} x {`), the range is reversed and the slice panics. The reply is model output (`host/suggest.rs:31`). Whether the panic reaches JS as an error is unknown (U-14).
- [ ] S-04 (H, verified by reading) `worktree.rs:203-215`: `ls-tree HEAD` errors are replaced by an empty list (`unwrap_or_default`), so every named file is treated as "not in HEAD". Tracked files are then removed from disk (`worktree.rs:231-238`). A transient git failure therefore deletes working-tree files.
- [ ] S-05 (M, unverified) `mod.rs:361-368`: `commit` with files runs `add -- files` through `git()`, not `literal()`, so pathspec magic applies, and skips `inside()`. Current caller `history/moves.rs:94` passes `None`, so this is latent. `commit(None)` runs `add -A`, which stages untracked secrets (such as `.env`) with no check in this path. Whether the caller checks first is unknown (U-11).
- [ ] S-06 (M, unverified) `mod.rs:563-588` and `host/suggest.rs:14-31`: the staged diff (up to 12 000 characters) and new file names go to a model with no secret filter in this path. Compare `handover.rs:256-262`, which filters lines. Whether the model runs locally is not in this slice.
- [ ] S-07 (M, unverified) `overview.rs:196-208`, `mod.rs:173-180`: `Local.remote` is the raw `git remote get-url origin` output and is serialized to the page. A URL with embedded credentials (`https://user:token@host/...`) reaches the UI. Git error text (`mod.rs:42`) can echo URLs too. The same remote is used in `host/pairing/page.rs:236`.
- [ ] S-08 (M, unverified) `jj.rs:196` and `205`: the branch name, checked only for a leading `-` (`mod.rs:448`), becomes a jj revset in `jj log -r` and `jj new`. Names with revset operators may select other revisions.
- [ ] S-09 (L, verified by reading) `github.rs:322-325`: the API path is only checked for a leading `/`. `..`, `?` and `#` are not refused. Some paths include `head.sha` from GitHub's JSON (`pulls.rs:287-290`, `status.rs:127-129`). The token goes only to `api.github.com`, so the effect is a wrong endpoint on that host.
- [ ] S-10 (L, verified by reading) `github.rs:144`: the 406 fallback matches the error text by prefix; a change in the message silently disables the fallback.
- [ ] S-11 (M, unverified) `jj.rs:19-25`: jj runs with `quiet("jj")` and without the hardened environment (`proc.rs:41-52`). A colocated repository's jj config is trusted. What jj config can execute is not checked here.
- [ ] S-12 (M, verified by reading) `proc.rs:66-70` and `mod.rs:31-38`, `jj.rs:20-25`, `file.rs:56`: no `kill_on_drop` on git or jj children. If the caller's future is dropped (the turn is stopped), the process keeps running. `TreeKillOnDrop` (`proc.rs:100-112`) is not used on these paths. Only `github.rs:52` sets `kill_on_drop`.
- [ ] S-13 (M, verified by reading) `logs.rs:19-31`: `save_repos` reads, edits and rewrites a shared file with no lock, uses plain `std::fs::write` (not the atomic writer used by `kept.rs:100`), and ignores errors. A failed or interleaved write drops or corrupts the watched list.
- [ ] S-14 (M, unverified) `overview.rs:277-294`: `open_pull` pushes through `git::sync(Push)`, which pushes HEAD when there is no upstream (`mod.rs:410-416`), but opens the pull request for `wanted.branch` (`overview.rs:280-281`). If HEAD and the chosen branch differ, the head may not exist.
- [ ] S-15 (M, unverified) `overview.rs:223-240`: `merge` sends the message prepared earlier. This function does not check that the pull request head is still the one prepared. `merge.rs` (runtime) may check it; that is not in this slice (U-05).

### Correctness
- [ ] S-16 (M, verified by reading) `diff.rs:37-43`: lines beginning `+++` or `---` are treated as file headers and dropped. An added line `++i;` (C++) or a removed line `-- note` (SQL, Lua, Haskell) disappears and line numbers drift. Affects V1-063 to V1-065.
- [ ] S-17 (M, verified by reading) `panels/git.rs:52` and `78-91`: `status --porcelain` without `-z`. Git quotes unusual paths and `trim_matches('"')` does not unescape them. `rsplit(" -> ")` misreads a name containing " -> ". The tree then shows no mark for that file (`panels/browse.rs:100`).
- [ ] S-18 (L, verified by reading) `mod.rs:281-286`: `diff --numstat` prints `-` for binary files; `parse().unwrap_or(0)` turns that into `+0 -0`, so binary files show no binary note in `diff_stat` (V1-009). Compare `worktree.rs:24` (None for binary).
- [ ] S-19 (L, verified by reading) `status.rs:115-118`, `74-83`: only the newest 10 runs on the branch are read. A workflow whose latest run is older is not counted (V1-098).
- [ ] S-20 (M, verified by reading) pagination: `pulls.rs:278` (files, one page of 100; a pull request with more files is cut), `pulls.rs:282` (reviews, one page of 50), `issues.rs:135` (comments, one page of 100), `pulls_graph.rs:14` (`first:50`), `status.rs:116` (runs, 10).
- [ ] S-21 (L, verified by reading) `pulls.rs:248-258`, `issues.rs:112-115`: a refused GraphQL request falls back to the plain list with no message. The page loses its checks and linked data without saying so.
- [ ] S-22 (L, verified by reading) `issues.rs:158-174` and `issues_write.rs:132-142`: two create paths. `repository.rs:125-128` uses the title-only one, which has no length cap (`issues.rs:160-162` checks only for empty). `developer.rs:88-94` uses the checked one.
- [ ] S-23 (M, verified by reading) `pulls.rs:287-294`, `status.rs:127-132`, `issues.rs:139`: a second round trip after the first join for check runs and linked data, each waiting for the first. Could run in the same join when the head is known.
- [ ] S-24 (L, verified by reading) `status.rs:146-165` and `overview.rs:191-193`: GitHub status is kept per branch name only. A pull request opened or merged elsewhere stays stale until the person asks (`ask_github`).

### Performance (each is a target for the 100x goal)
- [ ] S-25 (H, verified by reading) `github.rs:359-362`: `resp.text()` reads the whole body with no limit. Job logs (`actions.rs:232-242`), pull request diffs (`github.rs:122-149`) and file lists (up to 10 pages) are held in memory. The ETag cache (`github.rs:230-300`) keeps up to 256 of them for the app's lifetime.
- [ ] S-26 (M, verified by reading) `mod.rs:131-153` (`summary`): three git processes run one after another. `overview.rs:185-186` runs `remote` and `branches` one after the other as well.
- [ ] S-27 (H, verified by reading) `file.rs:103-169` (`read`): up to about 12 git processes per file open; the main-branch probes are sequential (`file.rs:133-139`). Caller: `browse.rs:164` on each file open.
- [ ] S-28 (H, verified by reading) `host/panels/history/repo.rs:63-68`: one `merge_branch_commits` process per merge commit with a PR number, sequentially, on every history load, except those already in `branches`.
- [ ] S-29 (H, verified by reading) JS thread work in the addon: `developer.rs:139-142` (`kept_get` reads the whole kept file), `developer.rs:156-166` (prefs read and write), `repository.rs:136-149` (watch list read and write), `addon/src/browse.rs:19` (`browse::tree` runs `git status` on the calling thread through `panels/git.rs:47-57`), and `developer.rs:43`, `69` (JSON parsing).
- [ ] S-30 (M, verified by reading) `kept.rs:62-113`: every `get` reads and every `put` rewrites the whole file. With 300 names of 64 KiB, one put can rewrite about 19 MB.
- [ ] S-31 (H, verified by reading) untracked files are read whole and without a cap: `mod.rs:290-302` (`diff_stat`), `mod.rs:334-343` (`diff_file`, also builds a string line by line), `file.rs:83-100` (`as_added`). `worktree.rs:72-74` and `112-118` cap the equivalent count at 256 KiB; this is the pattern to reuse.
- [ ] S-32 (M, verified by reading) `file.rs:7` (`-U100000`) and `mod.rs:310-347`: a whole-file diff of any tracked file is held in memory with no size cap.
- [ ] S-33 (M, verified by reading) `diff.rs:219-299`: an LCS table is allocated per changed line pair (up to 301 × 301 `u16`, about 180 KB) and dropped each time. Thousands of pairs cost seconds.
- [ ] S-34 (M, verified by reading) `worktree.rs:86-89`: `--untracked-files=all` lists every file of every untracked folder with no count limit, on each status refresh (`work_files`, `worktree.rs:81-109`).
- [ ] S-35 (M, verified by reading) `worktree.rs:98-106`: `counts.iter().find` per changed file is quadratic in the number of changed files.
- [ ] S-36 (M, verified by reading) `commits.rs:154-165`: `log --numstat` for up to 500 commits on each history load; a second call runs on failure (`commits.rs:160-162`).
- [ ] S-37 (L, verified by reading) `commits.rs:241-270`: two `git show` runs per commit (names and counts) where one would do.
- [ ] S-38 (M, unverified) no timeout on any git, jj or file-based git call. Credential helpers can still prompt or hang (`GIT_TERMINAL_PROMPT=0` covers only the terminal, `proc.rs:47`). GitHub calls have 30 s (`github.rs:20`).

### Other
- [ ] S-39 (L, verified by reading) `proc.rs:3`: the whole file disables `clippy::all`, `pedantic`, `nursery` and `unwrap_used`. `AGENTS.md` requires clippy with `-D warnings` on the workspace.
- [ ] S-40 (L, verified by reading) `addon/src/repository.rs:67-74, 107-110` and `developer.rs:78-84, 88-94, 132-135`: writes (open pull request, merge, submit review, create issue, start branch) use the `read` wrapper, while edits use `change`. No functional difference found; the naming is inconsistent.
- [ ] S-41 (L, verified by reading) `github.rs:27`, `47-57`: the `gh auth token` result is cached for the whole process, misses included. A later `gh auth login` is not seen until restart.
- [ ] S-42 (L, verified by reading) `logs.rs:11-31`, `kept.rs`: per-folder keys use the raw root string, so `C:\x` and `c:\x` are separate on Windows.
- [ ] S-43 (L, unverified) `worktree.rs:125-145` (`inside`): checks the parent folder for links but not the last component; Windows alternate data streams (`name:stream`) pass as ordinary names.
- [ ] S-44 (L, verified by reading) `guarded.rs:134-148`: `command_names_one` matches substrings in any command, so unrelated commands ask for approval (false positives only).

## 8. Unclear

- [ ] U-01 The drawing code for every Git page, the history panel and the shell's Git tab are not in this slice. Keyboard, drag, double-click, tooltips, sizes and confirmation dialogs are unknown.
- [ ] U-02 `vivianne_ai::host::stored_api_key`, `connections::github_login::access_token` (`github.rs:35`), `runtime::source_control::settings::github_allowed` and `effective` (`source/github.rs:65,76`, `merge.rs:33`): read elsewhere. Whether each GitHub call reads disk or a keychain is unknown, so the per-call cost is unknown.
- [ ] U-03 The napi `AsyncTask` worker model and `crate::runtime()` `block_on` (`providers.rs:20-26`, `settings.rs:13-19`, `job.rs:1`): assumed from napi-rs conventions and the comment in job.rs; not verified in this slice.
- [ ] U-04 `vivianne_tools::open_apps` (`browse.rs:39, 56-58, 197`): the operating-system commands and argument checks are not in this slice.
- [ ] U-05 `vivianne_runtime::review::{local, run, guide, findings, store, scan}`, `source_control::{merge, settings, writing, credits}`: outside this slice. `Prepared.head` (`merge.rs` tests) and whether `merge` compares heads is unknown (S-15).
- [ ] U-06 `vivianne_host::saved::diff_prefs` (`developer.rs:7, 158, 164`): storage and whether it reads disk on each call.
- [ ] U-07 `vivianne_tools::connections::linear` (`linear.rs:4`): outside this slice.
- [ ] U-08 `crate::services::get()` (`review.rs:175`) and `crate::text::plural` (`review.rs:9`, `panels/work.rs:9`): outside this slice.
- [ ] U-09 Whether a layer above (sandbox crate, permission prompts, the history UI) blocks `core.sshCommand`, filters or a hostile `.git/config`. S-01 depends on this.
- [ ] U-10 Whether the UI can send an arbitrary path to `diff_file` (S-02): depends on `host/panels/history/diff.rs:47` callers and the shell.
- [ ] U-11 Whether commit-all (`history/moves.rs:94`) is preceded by a secret check (S-05).
- [ ] U-12 Whether jj's own configuration can run programs (S-11).
- [ ] U-13 Where the `Pick::Work` path in history comes from (`host/panels/history/*`, another slice).
- [ ] U-14 Whether a panic in `parse_suggestion` (S-03) reaches JavaScript as an error or aborts. The call goes through `host/suggest.rs`, not the addon.
- [ ] U-15 Whether `diff_prefs::get()` reads disk on each call (`developer.rs:157-167`).
- [ ] U-16 Whether the 500-commit, 50-row and 100-row caps match what the UI expects (`pulls_graph.rs:14`, `issues_graph.rs:12`, `actions.rs:12`). Hit-cap logic (`github.rs` `hit_cap`, `source/github.rs:45-47`) treats a full page as "more on GitHub", which is only a hint.

## 9. Coverage

Every manifest file was read in full with the Read tool (no offset or limit for files under the size limit). "Last line" is the file's line count, read to its end. Counts are from `wc -l`.

| # | File | Lines | Read to | Manifest |
|---|---|---|---|---|
| 1 | crates/core/src/guarded.rs | 248 | 248 | a |
| 2 | crates/tools/src/git/README.md | 14 | 14 | a |
| 3 | crates/tools/src/git/commits.rs | 587 | 587 | a |
| 4 | crates/tools/src/git/diff.rs | 374 | 374 | a |
| 5 | crates/tools/src/git/file.rs | 243 | 243 | a |
| 6 | crates/tools/src/git/github.rs | 480 | 480 | a |
| 7 | crates/tools/src/git/jj.rs | 415 | 415 | a |
| 8 | crates/tools/src/git/mod.rs | 739 | 739 | a |
| 9 | crates/tools/src/git/time.rs | 201 | 201 | a |
| 10 | crates/tools/src/git/worktree.rs | 497 | 497 | a |
| 11 | crates/tools/src/proc.rs | 135 | 135 | a |
| 12 | crates/addon/src/developer.rs | 167 | 167 | c |
| 13 | crates/addon/src/repository.rs | 232 | 232 | c |
| 14 | crates/host/src/chat/controller/work.rs | 47 | 47 | c |
| 15 | crates/host/src/panels/browse.rs | 248 | 248 | c |
| 16 | crates/host/src/panels/files.rs | 206 | 206 | c |
| 17 | crates/host/src/panels/git.rs | 137 | 137 | c |
| 18 | crates/host/src/panels/mod.rs | 15 | 15 | c |
| 19 | crates/host/src/panels/standing.rs | 80 | 80 | c |
| 20 | crates/host/src/panels/work.rs | 300 | 300 | c |
| 21 | crates/host/src/source/README.md | 26 | 26 | c |
| 22 | crates/host/src/source/actions.rs | 253 | 253 | c |
| 23 | crates/host/src/source/actions_tests.rs | 77 | 77 | c |
| 24 | crates/host/src/source/branch.rs | 123 | 123 | c |
| 25 | crates/host/src/source/github.rs | 172 | 172 | c |
| 26 | crates/host/src/source/handover.rs | 363 | 363 | c |
| 27 | crates/host/src/source/handover_tests.rs | 114 | 114 | c |
| 28 | crates/host/src/source/issues.rs | 210 | 210 | c |
| 29 | crates/host/src/source/issues_graph.rs | 180 | 180 | c |
| 30 | crates/host/src/source/issues_write.rs | 282 | 282 | c |
| 31 | crates/host/src/source/kept.rs | 161 | 161 | c |
| 32 | crates/host/src/source/linear.rs | 43 | 43 | c |
| 33 | crates/host/src/source/logs.rs | 139 | 139 | c |
| 34 | crates/host/src/source/merge.rs | 98 | 98 | c |
| 35 | crates/host/src/source/mod.rs | 23 | 23 | c |
| 36 | crates/host/src/source/overview.rs | 375 | 375 | c |
| 37 | crates/host/src/source/pulls.rs | 318 | 318 | c |
| 38 | crates/host/src/source/pulls_graph.rs | 224 | 224 | c |
| 39 | crates/host/src/source/pulls_tests.rs | 45 | 45 | c |
| 40 | crates/host/src/source/releases.rs | 95 | 95 | c |
| 41 | crates/host/src/source/review.rs | 265 | 265 | c |
| 42 | crates/host/src/source/status.rs | 200 | 200 | c |
| 43 | crates/host/src/source/submit.rs | 167 | 167 | c |
| 44 | crates/host/src/source/working.rs | 91 | 91 | c |

Total: 44 of 44 files, about 9 400 lines. None skipped. Outside the manifest, these were read only to confirm a call or a wrapper: `crates/addon/src/job.rs`, `providers.rs:20-26`, `settings.rs:13-19`, `chat.rs:58-69`, and grep results across `crates/`.

Note on the grep: the grep for callers was run over the whole `crates/` tree. Call sites in files outside the slice are cited by file and line from that output.

## Addendum A: native calls the addon exposes for Git

Source: `crates/addon/src/developer.rs` (NativeDeveloper and free functions) and `crates/addon/src/repository.rs` (NativeRepository and Linear functions). "read" and "change" are the wrappers in `providers.rs:20-26` (returns JSON of the result) and `settings.rs:13-19` (returns an empty string). Both are napi `AsyncTask`s: the closure runs on a worker thread and calls `block_on` on the crate runtime. The JS thread only parses arguments in the rows marked "parse sync".

| # | Native name | Arguments | Returns (to JS) | Sync or async | Thread and cost | Source |
|---|---|---|---|---|---|---|
| 1 | `NativeDeveloper` constructor | `root: string` | instance | sync | JS; no I/O | developer.rs:27-30 |
| 2 | `workingPane()` | none | `Promise<string>` JSON of the review pane | async (read) | worker; `working::pane` | developer.rs:35-38 |
| 3 | `workingReview(files, thread)` | files JSON list, thread string | `Promise<string>` ("") | parse sync; run async (change) | JS parses `files`; worker runs review start | developer.rs:42-48 |
| 4 | `workingStop()` | none | `Promise<string>` ("") | async (change) | worker | developer.rs:51-57 |
| 5 | `inspect()` | none | `Promise<string>` JSON | async (read) | worker; reads every changed file | developer.rs:61-64 |
| 6 | `handover(ask)` | JSON `handover::Ask` | `Promise<string>` JSON message | parse sync; run async (read) | JS parses; worker runs `build` (may fetch a job log) | developer.rs:68-74 |
| 7 | `submitReview(id, review)` | i64, JSON `submit::Submission` | `Promise<string>` text | async (read) | worker; POST review | developer.rs:78-84 |
| 8 | `createIssueWith(issue)` | JSON `issues_write::New` | `Promise<string>` issue number | async (read) | worker; POST issue | developer.rs:88-94 |
| 9 | `editIssue(id, edit)` | i64, JSON `issues_write::Edit` | `Promise<string>` ("") | async (change) | worker; PATCH issue | developer.rs:98-104 |
| 10 | `labels()` | none | `Promise<string>` JSON | async (read) | worker; GET labels | developer.rs:107-110 |
| 11 | `assignable()` | none | `Promise<string>` JSON | async (read) | worker; GET assignees | developer.rs:113-116 |
| 12 | `makeLabel(name)` | string | `Promise<string>` ("") | async (change) | worker; POST label | developer.rs:119-122 |
| 13 | `branchName(id, title)` | i64, string | string | sync; `catch_unwind` | JS; pure | developer.rs:125-129 |
| 14 | `startBranch(name)` | string | `Promise<string>` text | async (read; writes) | worker; `git switch -c` | developer.rs:132-135 |
| 15 | `keptGet(scope)` | string | string (JSON or "null") | sync; `catch_unwind` | JS thread; reads whole kept file (S-29) | developer.rs:139-142 |
| 16 | `keptPut(scope, value)` | string, JSON string | `Promise<string>` ("") | async (change) | worker; whole-file rewrite (S-30) | developer.rs:145-152 |
| 17 | `diffSideBySide()` | none | boolean | sync; `catch_unwind` | JS thread; prefs read | developer.rs:155-159 |
| 18 | `setDiffSideBySide(on)` | boolean | void | sync; `catch_unwind` | JS thread; prefs write | developer.rs:162-167 |
| 19 | `NativeRepository` constructor | `root: string` | instance (holds `overview::Repository`) | sync | JS; no I/O | repository.rs:33-39 |
| 20 | `overview(askGithub)` | boolean | `Promise<string>` JSON or "null" | async (read) | worker; git plus GitHub | repository.rs:41-45 |
| 21 | `sync(wanted)` | string JSON `overview::Move` | `Promise<string>` text | parse sync; run async (read) | worker; pull, push or sync | repository.rs:47-54 |
| 22 | `checkOut(branch, pr?)` | string, optional i64 | `Promise<string>` text | async (read) | worker; checkout or PR fetch | repository.rs:56-63 |
| 23 | `openPull(draft)` | string JSON `PullDraft` | `Promise<string>` text | async (read) | worker; push if needed, then POST | repository.rs:65-74 |
| 24 | `pulls(closed)` | boolean | `Promise<string>` JSON page | async (read) | worker; GraphQL, then REST | repository.rs:76-80 |
| 25 | `pull(id)` | i64 | `Promise<string>` JSON detail | async (read) | worker; 3 requests joined, then checks | repository.rs:82-86 |
| 26 | `setPullOpen(id, open)` | i64, boolean | `Promise<string>` ("") | async (change) | worker; PATCH | repository.rs:88-92 |
| 27 | `comment(id, text)` | i64, string | `Promise<string>` ("") | async (change) | worker; POST comment | repository.rs:94-98 |
| 28 | `prepareMerge(id)` | i64 | `Promise<string>` JSON message | async (read) | worker; keeps message in memory | repository.rs:100-104 |
| 29 | `merge(id, headline, body, auto)` | i64, string, string, boolean | `Promise<string>` text | async (read; merges) | worker; GraphQL merge | repository.rs:106-110 |
| 30 | `issues(closed)` | boolean | `Promise<string>` JSON page | async (read) | worker; GraphQL, then REST | repository.rs:112-116 |
| 31 | `issue(id)` | i64 | `Promise<string>` JSON detail | async (read) | worker; 2 requests joined, then linked | repository.rs:118-122 |
| 32 | `createIssue(title)` | string | `Promise<string>` number | async (read) | worker; title-only path (S-22) | repository.rs:124-128 |
| 33 | `setIssueOpen(id, open)` | i64, boolean | `Promise<string>` ("") | async (change) | worker; PATCH | repository.rs:130-134 |
| 34 | `watched()` | none | string JSON array | sync; `catch_unwind` | JS thread; reads a file (S-29) | repository.rs:136-139 |
| 35 | `watch(typed)` | string | string repo name or error | sync; `catch_unwind` | JS thread; writes a file (S-13, S-29) | repository.rs:141-144 |
| 36 | `unwatch(repo)` | string | void | sync; `catch_unwind` | JS thread; writes a file | repository.rs:146-149 |
| 37 | `runs(target?)` | optional string | `Promise<string>` JSON listing | async (read) | worker; GET runs | repository.rs:151-156 |
| 38 | `run(target?, id)` | optional string, i64 | `Promise<string>` JSON detail | async (read) | worker; 2 requests joined | repository.rs:158-162 |
| 39 | `jobLog(target?, job)` | optional string, i64 | `Promise<string>` JSON log tail | async (read) | worker; raw log, unbounded (S-25) | repository.rs:164-168 |
| 40 | `changeRun(target?, id, wanted)` | optional string, i64, string JSON `actions::Move` | `Promise<string>` ("") | parse sync; run async (change) | JS parses; worker POSTs | repository.rs:170-182 |
| 41 | `releases()` | none | `Promise<string>` JSON listing | async (read) | worker; GET releases | repository.rs:184-188 |
| 42 | `reviewPane(id, head)` | i64, string | `Promise<string>` JSON pane | async (read) | worker; GitHub plus local store | repository.rs:190-194 |
| 43 | `startReview(id)` | i64 | `Promise<string>` ("") | async (change) | worker; starts a model review | repository.rs:196-200 |
| 44 | `stopReview(id)` | i64 | `Promise<string>` ("") | async (change) | worker | repository.rs:202-206 |
| 45 | `sendFindings(id, chosen)` | i64, u32 array | `Promise<string>` JSON handover | async (read) | worker | repository.rs:208-215 |
| 46 | `explain(id)` | i64 | `Promise<string>` Markdown | async (read) | worker; a writer model | repository.rs:217-221 |
| 47 | `linearConnected()` | none | `Promise<string>` JSON boolean | async (read) | worker | repository.rs:224-227 |
| 48 | `linearAssigned()` | none | `Promise<string>` JSON | async (read) | worker; Linear API | repository.rs:229-232 |

Notes: `diffSideBySide`, `setDiffSideBySide`, `keptGet`, `watched`, `watch`, `unwatch` and `branchName` are the only sync Git-related natives. Four of the sync ones touch disk on the JS thread (rows 15, 17, 18, 34-36).

## Addendum B: which functions the agent uses, and which only the UI uses

"Agent" means code the agent loop or its tools run (`crates/runtime`, `crates/tools/src/code`, `crates/tools/src/connections`). "UI" means `crates/host` and `crates/addon` pages, panels and commands.

Used by agent-side code:
- `vivianne_tools::git::git` (`mod.rs:18`): `runtime/src/review/local.rs:72-86` (working-tree review), `runtime/src/review/run.rs:224` (head sha of a pull request review), `runtime/src/source_control/writing.rs:70` (recent messages for writing), `multiplayer/src/collab.rs:481` (as `run_git`).
- `vivianne_tools::git::git_with` (`mod.rs:26`): `runtime/src/checkpoints.rs:29, 73-210` (agent undo snapshots through a shadow index; env from `checkpoints.rs`).
- `vivianne_tools::proc::git(true)` and `git_std(true)` (`proc.rs:66-77`): `runtime/src/changes/git.rs:53, 430` (change tracking), `runtime/src/checkpoints/undo.rs:77, 128`, `runtime/src/checkpoints.rs:50, 287, 370`, `runtime/src/edits/git.rs:23`, `runtime/src/projects.rs:178`.
- `vivianne_tools::git::github::request` (`github.rs:106`) and `pull_diff` (`github.rs:126`): `runtime/src/review/run.rs:213-214` (review of a pull request). Also `runtime/src/source_control/merge.rs:48, 59` (merge; reached from the UI overview).
- `vivianne_tools::git::jj::is_jj` (`jj.rs:11`): `runtime/src/agent.rs:437`.
- `vivianne_core::guarded` (`guarded.rs`): `runtime/src/agent.rs:1905-1912, 4110`, `providers/src/acp/permission.rs:38-44, 158` (the approval checks).

Used by UI only (not by the agent):
- `summary`, `remote`, `log`, `branches`, `diff_stat`, `diff_file`, `commit`, `sync`, `checkout`, `create_branch`, `suggest_input`, `parse_suggestion`: `host/source/*`, `host/panels/history/*`, `host/suggest.rs`, `host/pairing/page.rs:236`, `host/chat/controller/figures.rs:41`, `addon/src/repository.rs`, `addon/src/developer.rs`.
- `file::read`, `diff::*`, `commits::*`, `worktree::*`, `time::*`: `host/panels/*`, `host/source/*`.
- `vivianne_tools::proc::git_std(false)` in `host/panels/git.rs:100` and `host/explore/scan.rs:53, 169` (`scan` uses `git_std(true)`).

Not the same code:
- The agent's GitHub tool is a remote MCP connection (`github` entry in `crates/tools/src/connections/catalog.rs:862-876`, URL `https://api.githubcopilot.com/mcp/`). It does not call `vivianne_tools::git::github`.
- The agent's `repo_clone` and `repo_overview` (`crates/tools/src/code/repo_tools.rs:70-180`) run their own `run_git` through `proc::git(true)` with a timeout. They do not call the functions in `tools/git/mod.rs`.
- `runtime/src/edits/project.rs`, `edits/guard.rs` and `changes/recorder.rs` use their own `git` module (`runtime/src/edits/git.rs`), not `vivianne_tools::git`. They overlap in purpose with this code and are not part of this slice.

## Final checks for the port (from this survey)

- The GitHub client is `tools/git/github.rs` plus the `source/*` readers. Reuse the token order (V1-083 to V1-085), the ETag cache (V1-091), and the path and repository checks (V1-087, V1-095). Fix S-09 and S-25 first.
- The Git engine is `tools/git/*`. Fix S-01 to S-05 before the port ships, because the port moves these calls into a new tab and the trust boundary moves with them.
- The native surface (Addendum A) is 48 functions. The port keeps the names or maps them to the new Git tab. Six sync calls on the JS thread (rows 15, 17, 18, 34-36) are candidates to move to jobs.
- Agent-side users (Addendum B) must keep working: `git`, `git_with`, `proc::git(true)`, `github::request`, `github::pull_diff`, `is_jj`, `guarded`. Changing any of these changes the agent's behavior.
