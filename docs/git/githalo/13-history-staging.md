# Slice 13: history, staging, commits, diff apply, conflicts, stash, shelf

Source base: `C:/Users/v3dqn/Work/0901/githalo` (paths below are relative to it).

## 1. What this slice does

<!-- S1 -->

## 2. Files

### client/src/staging.rs (1595 lines)
Purpose: working tree and index state (status, per-file diffs, stage/unstage of files and hunks, batch stage, `.gitignore` append) and the index lock/publish machinery. Every write works on a private copy of the index and publishes it only after checks.
- `ChangesHead` 41: branch ref plus commit oid; `None` branch = detached, `None` oid = unborn.
- `DiffSide` 49, `ChangeKind` 55 (Added, Modified, Deleted, Renamed, Copied, TypeChanged, Untracked, Conflicted(code)).
- `FileChange` 67 (path, previous_path, kind); `paths()` 74, `operation_paths()` 81 (source path only for renames).
- `ChangesSnapshot` 91: worktree, head, staged, unstaged, private identity and staged records. `files()` 101.
- `ChangeDiff` 110: text, hunks, full_context, ignore_whitespace, private identity and patch preview.
- `ChangeHunk` 124: id, header, text, old/new start and count.
- `changes()` 134: full status snapshot. Callers: workspace/daily.rs:391, workspace/repo_ops.rs, shelf.rs:107, many tests.
- `diff()` 138, `diff_with_context()` 146, `diff_with_options()` 163: preview one file; wrappers over `preview_if_current`.
- `preview_if_current()` 174-235: the guarded preview. Checks snapshot membership, identity, HEAD before and after. Overlaps the patch read with a status read on a scoped thread for plain modified files. Caller: workspace/daily.rs:465 (with a cancel closure).
- `update_index()` 238-285: stage or unstage a whole file (empty hunk list) or selected hunks. Uses `copy_index`, then `confirm_diff`, then `lock.install`.
- `apply_diff_block_to_index()` 290-400: stage (Unstaged side) or unstage (Staged side) one diff block; reads the blob with `cat-file`, rewrites it in memory via `diff_apply`, writes it with `hash-object -w --stdin` and `update-index --index-info`. Removes the index entry when an added file becomes empty.
- `batch_stage_paths()` 403-445: stage many unstaged paths in one index publish. Deletions sorted first (426). Skips conflicted files (419). Callers: workspace/daily.rs:753.
- `batch_unstage_paths()` 448-489: reset many staged paths to HEAD in one publish. Skips conflicted files. Caller: workspace/daily.rs:772.
- `add_to_gitignore()` 492-559: append escaped root-relative patterns to `.gitignore` (deduplicated). Rejects outside-worktree paths (495) and `.git` (498-504). Refuses a symlinked `.gitignore` whose target is outside the repo (521-531). Caller: workspace/daily.rs:783.
- `escape_gitignore_pattern()` 561-570: escapes leading `#`/`!` and `*`, `?`, `[`.
- `Repo` 572-1017: private helper. `open` 581; `verify_identity` 591; `command(index)` 598 (adds `-c core.hooksPath=/dev/null` and `GIT_INDEX_FILE` when given a temp index); `symbolic_head` 609; `head` 621; `check_head` 640; `verify_current` 644; `changes` 649; `changes_for_file` 653 (narrow status for modified/untracked, full status for add/delete/rename/copy, 658-676); `read_changes` 679 (`git status --porcelain=v2 -z --branch --no-ahead-behind --renames --ignore-submodules=none`); `diff_with_options` 708-788 (patch selection, see below); `confirm_diff` 790 (re-derives the diff and compares it to the shown one); `scratch` 818 (temp dir in the git dir); `copy_index` 825; `lock_index` 834 (exclusive `index.lock`); `entries` 850 (`ls-files --stage -z`, intent-to-add detection 856-888); `tree_entries` 892 (`ls-tree -r -z`); `set_paths` 905-951 (rewrite a set of paths from a source entry map, verify result); `stage_file` 953-970 (`git add -A --`); `apply_hunks` 972-1016 (`git apply --cached` with optional `--reverse`, verifies the result).
- `check_head()` 1019: compares two `ChangesHead` values, else stale error.
- `StagedRecord` 1027: staged state for each record, used for staged-state checks.
- `parse_status()` 1033-1160: parses porcelain v2 records: `#` headers, `?` untracked, `u` unmerged, `1`/`2` ordinary and rename/copy entries (with the rename source from the next record). Checks the branch name against the status header (1141-1148).
- `Entry` 1163 (mode, oid, stage, intent_to_add); `empty_tree()` 1171 maps the empty-blob ID to the empty tree ID for SHA-1 and SHA-256.
- `Entries` 1188 (`BTreeMap<PathBuf, Vec<Entry>>`); `single_entry()` 1190; `parse_entries()` 1197 (ls-files or ls-tree records).
- `write_entry()` 1225 (writes one `index-info` record); `check_changed_paths()` 1231 (refuses if any path outside the selection changed).
- `copy_index_file()` 1248, `write_index_copy()` 1253 (copies bytes, then restores the source mtime and permissions).
- `IndexLock` 1263: `prepare()` 1270 (copy candidate into lock), `refresh()` 1278 (re-sync if the candidate changed), `publish()` 1298 (verify ownership, rename lock over index), `owns()` 1308 (inode/file-id check, Unix and Windows), `install()` 1336, `Drop` 1342 (removes lock file if still owned).
- `nul_records()` 1352 (NUL-split, requires trailing NUL), `path_bytes()` 1365 (rejects paths outside worktree), `is_worktree_path()` 1373 (only Normal components).
- `checked_input()` 1380-1399: run git with stdin piped on a writer thread. `command_error()` 1401, `io_error()` 1411.
- Tests 1415-1595: publish keeps mtime (1435); end-to-end batch stage, unstage, gitignore, quick commit with sign-off (1459); ignore-whitespace guards (1548).

Callers of this file's public API (outside itself): workspace/daily.rs 391, 465, 727, 753, 772, 783, 814, 879, 926, 1074, 1095; workspace/repo_ops.rs 1232; ui/daily.rs 4730; image_diff.rs and ui/image_diff.rs (types only); cherry_pick.rs, merge_ops.rs, rebase_ops.rs, repo_admin.rs, history_ops.rs, stash/removal.rs, conflict_ops.rs (the `ChangesHead` type).

### client/src/staging/patch.rs (353 lines)
Purpose: builds `git diff` arguments, captures and fingerprints preview text, splits it into hunks, and builds a patch for a chosen subset of hunks.
- `PREVIEW_LIMIT` 14 = 512 KiB; `FULL_PREVIEW_LIMIT` 15 = 4 MiB.
- `diff_args()` 17-19 and `diff_args_with_options()` 21-49: `git -c diff.suppressBlankEmpty=false diff --patch --no-color --no-ext-diff --no-textconv --full-index --src-prefix=a/ --dst-prefix=b/ --diff-algorithm=myers --no-indent-heuristic --inter-hunk-context=0 --unified=3|999999 --submodule=short --ignore-submodules=none [--ignore-all-space]`.
- `Preview` 51-57 (bytes, total length, fingerprint, limit). `read_preview()` 59; `read_preview_with_limit()` 63-88 (spawns git, reads stdout on a thread, accepts exit 1 for `--no-index`).
- `plain()` 90: capture a string as if it were git output.
- `capture()` 94-124: reads all output in 8 KiB chunks, hashes all bytes, keeps only `limit` bytes.
- `Preview::text()` 127-135 (adds truncation notice from `diff_apply::truncation_notice`), `truncated()` 137, `describe()` 141-163 (returns text and hunks; hunks only when allowed and not truncated), `text_hunks()` 165-197 (only one `diff --git` header and a regular-file `index` line with mode 100644/100755).
- `select()` 199-285: builds a patch for chosen hunks against the source blob. Validates ids (207-212), hunk count (214-216), each preimage (249-251), and recomputes destination line numbers (259-279). Returns the patch and the expected result.
- `Span` 289-298, `RawHunk` 300-305, `parse_span()` 307-320, `hunk_lines()` 324-349 (handles `\ No newline` markers), `without_lf()` 351.
- Callers: staging.rs (`Repo::diff_with_options` 726, 750, 773; `apply_hunks` 987); staging/commit.rs:739-741.

### client/src/staging/commit.rs (1076 lines)
Purpose: commit planning and execution. Builds a temporary index for the chosen scope (all staged, selected files and hunks, or checked paths), writes the tree, runs `git commit` with forwarded hooks and a transaction guard, and then publishes the remaining index.
- `CommitOptions` 20-24: `sign_off`, `no_verify`.
- `CommitScope` 27-36: `AllStaged`, `Selected(Vec<CommitSelection>)`, `CheckedPaths { include_full, include_staged_only }`.
- `CommitSelection` 39-53: `File(ChangeDiff)` or `Hunks { diff, hunk_ids }`.
- `CommitPreview` 56-66: files, text, and private snapshot, scope, expected tree, index and remaining index.
- `prepare_commit()` 68-97: validates identity, ordinary state, builds the plan, describes it, rechecks HEAD and index. Callers: workspace/daily.rs:879, 926; tests.
- `commit()` 99-105; `commit_with_options()` 150-168 (checks HEAD still matches the preview). Caller: workspace/daily.rs:1074, 1095.
- `quick_commit_staged()` 107-114; `quick_commit_scope()` 117-126 (prepare plus commit). Caller: workspace/daily.rs:814.
- `amend_with_scope()` 129-148: amend HEAD with a scope; requires the given HEAD oid (137). Caller: workspace/repo_ops.rs:1232.
- `CommitMode` 170-173 (`New(&preview)`, `Amend`).
- `execute_commit()` 177-267: the single write path. Message check (185-187); lock index (193); plan; compare with the preview (199-205); `lock.prepare`; `verify_current`; guarded command; `commit --file=-` with `--amend`, `--signoff`, `--no-verify` as chosen (209-218); recovery from uncertain outcome (225-240); `refresh` and `publish` the remaining index (246-258).
- `CommitGuard` 269-292 (receipt, prepared, hook-failure file names) and `describe_failure()` 276-291.
- `CommitPlan` 294-300.
- `ensure_ordinary_commit()` 303-323: refuses when MERGE_HEAD, CHERRY_PICK_HEAD, REVERT_HEAD, rebase-merge, rebase-apply or sequencer exist in the git dir.
- `commit_plan()` 325-332 and `commit_plan_with_mode()` 334-382: copies the index to a baseline, checks HEAD and staged records, refuses unresolved conflicts (351-353), then dispatches by scope.
- `checked_paths_plan()` 385-498: checked-path scope. Builds `commit-index` from HEAD, copies the staged entries of the checked paths, then stages the worktree version of full paths. Removes committed paths from the remaining index.
- `selected_plan()` 500-585: selected files and hunks. Staged selections are written with `set_paths` and `apply_hunks`; unstaged ones are staged into the remaining index and then merged into the commit index by `apply_unstaged_selection`.
- `apply_unstaged_selection()` 587-646: when the commit index and the remaining index both changed a path, does a 3-way merge with `merge-file` in both directions to separate the selected edit. Refuses with "cannot safely separate" otherwise.
- `read_tree()` 648, `write_tree()` 657, `hash_blob()` 665, `merge_blobs()` 674-700 (`merge-file --stdout --object-id`; exit 1..127 = conflict, returns None).
- `describe_commit()` 702-743: `diff --no-ext-diff --find-renames --ignore-submodules=none --name-status -z base tree --` for the file list and a patch text. Empty base for an unborn branch uses an empty tree written with `hash-object -w -t tree`.
- `guarded_commit_command()` 745-870: resolves `rev-parse --git-path hooks`; writes forwarding hook scripts for pre-commit, prepare-commit-msg, commit-msg, post-commit, post-rewrite, post-index-change, pre-auto-gc, and a reference-transaction hook into the scratch dir; sets `core.hooksPath` to that dir and passes the commit's expectations as environment variables.
- `committed_oid()` 872-902: reads the receipt, or the prepared OID, and checks the branch.
- `commit_files()` 905-945 (name-status parser), `hook_suffix()` 947-957, `executable_hook()` 959-980, `write_hook()` 982-990 (mode 0700 on Unix).
- `FORWARD_HOOK` 994-1008 (shell shim for hooks); `REFERENCE_HOOK` 1012-1059 (shell check of each reference update against the expected tree, parent, branch and old OID).
- Test 1061-1075: `.exe` hook lookup on native Windows only.

### client/src/staging/commit/output.rs (102 lines)
Purpose: runs `git commit` with the message on stdin and combines stdout and stderr into one pipe; keeps a short head and tail of diagnostics.
- `HEAD_BYTES` 12 = 4 KiB; `TAIL_BYTES` 13 = 12 KiB.
- `diagnostics()` 17-48: reads the first 4 KiB, then keeps only the last 12 KiB while still draining the stream, and adds the truncation notice.
- `run_commit()` 50-79: single pipe for both streams (54-60); message written on a thread (64); `diagnostics` always drains (65); on failure, text is URL-redacted (75) and returned as the error.
- Test 81-102.
- Caller: staging/commit.rs:224.

<!-- S2 -->

## 3. Features

#### Features from client/src/staging.rs
- [ ] 13-001 See the working tree and index: staged list, unstaged list, untracked files, conflicted files, renames and copies, with old path (changes() staging.rs:134; parse_status 1033).
- [ ] 13-002 Open the diff of one file, staged or unstaged (diff 138; diff_with_options 163).
- [ ] 13-003 Show full file context instead of the usual context lines (diff_with_context 146; FULL_PREVIEW_LIMIT staging.rs:727-729).
- [ ] 13-004 Ignore whitespace in the diff view (diff_with_options 163; effective flag ignored for untracked files 719-720).
- [ ] 13-005 Stale preview is refused with a "refresh and select again" message when file, checkout or HEAD changed (preview_if_current 174-235; messages 36-38).
- [ ] 13-006 Stage one whole file, including deletions (update_index 238; stage_file 953-970).
- [ ] 13-007 Unstage one whole file back to HEAD (update_index Staged branch 259-266).
- [ ] 13-008 Stage selected hunks of a file (update_index with hunk ids 267-274; apply_hunks 972-1016 via `git apply --cached`).
- [ ] 13-009 Unstage selected hunks of a staged file (apply_hunks with reverse, staging.rs:272).
- [ ] 13-010 Stage or unstage one diff block by block index, with an append flag (apply_diff_block_to_index 290-400).
- [ ] 13-011 Removing an added file from the index when its staged content becomes empty (staging.rs:363-389).
- [ ] 13-012 Refusal: hunk operations are blocked while Ignore Whitespace is on (staging.rs:246-248 and 299-301).
- [ ] 13-013 Refusal: no hunk or block staging for conflicted, type-changed or untracked files (staging.rs:302-307).
- [ ] 13-014 Refusal: "selected changes did not change the index" when nothing would change (staging.rs:277-279, 358-360, 393-395).
- [ ] 13-015 Batch stage many files in one atomic index update, deletions first (batch_stage_paths 403-445).
- [ ] 13-016 Batch unstage many files in one atomic index update (batch_unstage_paths 448-489).
- [ ] 13-017 Conflicted files are skipped by batch stage and batch unstage, and refused by stage_file (staging.rs:419, 464, 955-957).
- [ ] 13-018 Add one or more paths to the repository `.gitignore`, deduplicated and with escaping (add_to_gitignore 492-559; escape_gitignore_pattern 561).
- [ ] 13-019 Refusal: `.git` cannot be ignored and paths must stay inside the worktree (staging.rs:495-504).
- [ ] 13-020 Refusal: a symlinked `.gitignore` whose target lies outside the repository is not written (staging.rs:521-531).
- [ ] 13-021 Refusal: index update that would also change an unselected path is rejected (check_changed_paths 1231-1246).
- [ ] 13-022 Untracked file preview is shown as a new-file diff (staging.rs:746-750).
- [ ] 13-023 Nested repository shown as a "Subproject commit" change, not as a folder of files (staging.rs:732-745).
- [ ] 13-024 Intent-to-add entries are recognised so they are not shown as staged (entries 856-888).
- [ ] 13-025 Detached HEAD and unborn branch are represented in the snapshot (head 621-638; ChangesHead 41-46).
- [ ] 13-026 Refusal: a checkout switched to another repository or HEAD after the snapshot is rejected (verify_identity 591; check_head 1019).
- [ ] 13-027 Index file lock: a second index write fails while `index.lock` exists (lock_index 834-848).
- [ ] 13-028 Lock is removed on drop when still owned (IndexLock Drop 1342-1350).
- [ ] 13-029 Index publish keeps the candidate file's modified time so Git does not miss edits (write_index_copy 1253-1261; test 1435).
- [ ] 13-030 Git index commands run with hooks disabled (`core.hooksPath=/dev/null`, staging.rs:601) and against a private temp index (scratch 818; copy_index 825).

#### Features from client/src/staging/patch.rs and staging/commit.rs and staging/commit/output.rs
- [ ] 13-031 Preview is truncated at 512 KiB, and full-context previews at 4 MiB, with a visible truncation notice (patch.rs:14-15, 63-88, 127-135).
- [ ] 13-032 Full-context view (unified diff with all lines) and normal 3-line context (patch.rs:38-42).
- [ ] 13-033 Hunk selection and hunk operations are offered only for regular text files (mode 100644 or 100755) with one diff header; other changes are whole-file only (patch.rs:175-196, 209-215).
- [ ] 13-034 Refusal: hunk selection with an invalid, duplicated or out-of-range hunk id (patch.rs:207-212).
- [ ] 13-035 Refusal: a hunk whose original lines no longer match the file is not applied (patch.rs:249-251).
- [ ] 13-036 Reverse a selection of hunks (used to unstage hunks) (patch.rs:224-228, 244-248).
- [ ] 13-037 Commit preview: list of changed files with status (added, modified, deleted, renamed, copied, type changed) and full diff text (commit.rs:702-743, 905-945).
- [ ] 13-038 Refusal: "no changes to commit" when the preview is empty (commit.rs:735-737).
- [ ] 13-039 Commit everything staged (CommitScope::AllStaged, commit.rs:357-363; quick_commit_staged 107-114).
- [ ] 13-040 Commit selected files and hunks, with the rest of the working tree left alone (selected_plan 500-585).
- [ ] 13-041 Commit selected paths using their full worktree content, or only their staged content (checked_paths_plan 385-498).
- [ ] 13-042 Refusal: one path selected both as full and staged-only (commit.rs:398-400).
- [ ] 13-043 Refusal: nothing selected to commit (commit.rs:401-403, 508-510).
- [ ] 13-044 Refusal: a path that is conflicted cannot be committed until resolved (commit.rs:351-353, 420-426, 434-438, 522-524).
- [ ] 13-045 Refusal: same file selected twice on the same side (commit.rs:517-519).
- [ ] 13-046 Partial unstaged selection of an edited file is merged into the commit while the rest stays uncommitted, using a 3-way merge; refused as "cannot safely separate" when unsafe (apply_unstaged_selection commit.rs:587-646).
- [ ] 13-047 Commit with a message; empty or whitespace-only messages and messages with NUL bytes are refused (commit.rs:185-187).
- [ ] 13-048 Sign-off option adds Signed-off-by (commit.rs:213-215).
- [ ] 13-049 Skip-hooks option passes --no-verify (commit.rs:216-218).
- [ ] 13-050 Amend the last commit with a chosen scope; unselected staged changes stay staged; parents are kept, including none for a root commit (amend_with_scope 129-148; guarded_commit_command 766-784).
- [ ] 13-051 Refusal: amend refused when HEAD is not the commit the user saw (commit.rs:137-139).
- [ ] 13-052 Refusal: commit refused during merge, cherry-pick, revert, rebase or sequencer (commit.rs:303-323).
- [ ] 13-053 Refusal: commit refused when the index or HEAD changed after the preview (commit.rs:83-85, 199-207, 344-347).
- [ ] 13-054 Git hooks run during commit (pre-commit, prepare-commit-msg, commit-msg, post-commit, post-rewrite, post-index-change, pre-auto-gc, reference-transaction), forwarded from the repository's own hooks path (commit.rs:802-820, 994-1059).
- [ ] 13-055 A blocking hook's name is shown in the failure message when a hook rejects the commit (commit.rs:276-291).
- [ ] 13-056 Long hook or commit output is cut to the first 4 KiB and last 12 KiB, with URLs redacted (output.rs:12-13, 17-48, 75).
- [ ] 13-057 Post-commit recovery: when the commit exists but the index could not be published, the error gives the commit id and the path of the remaining index (commit.rs:246-258).
- [ ] 13-058 Uncertain commit outcome keeps the scratch directory and reports its path for recovery (commit.rs:225-240).
- [ ] 13-059 Commit on an unborn branch (first commit) (commit.rs:708-719, 783, 797).
- [ ] 13-060 Refusal: a second staging write cannot run while the index lock is held (commit.rs:193; staging.rs:834).
- [ ] 13-061 Hunk-level and whole-file selections are rechecked against the shown preview before committing (commit.rs:521, 576).

<!-- S3 -->

## 4. UI

<!-- S4 -->

## 5. Child processes and network

### From client/src/staging.rs
Shared runner (outside this manifest, cited for the policy): `git.rs:1583` `run()` = `auto_fetch::output` when inside a budget, else `git_output()`. `git.rs:1593` `checked()` turns a non-zero exit into an error. `git.rs:881-938` `base_git_command` sets `GIT_LITERAL_PATHSPECS=1`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `GIT_ASKPASS=""`, `SSH_ASKPASS=""`, `stdin` null, `--no-pager`, `-C <root>`, `--git-dir=.git` (`git.rs:830`). `wsl.rs:59-68` finalizes env per spawn. No timeout, no output cap, no kill in `run()` outside an auto-fetch budget (`git/auto_fetch.rs:11-12`, 90 s and 8 MiB apply only inside that budget).
Commands from this file (exact args as written):
- `git symbolic-ref --quiet HEAD` (staging.rs:610); exit 1 = detached.
- `git rev-parse --verify --quiet HEAD^{commit}` (624).
- `git status --porcelain=v2 -z --branch --no-ahead-behind --renames --ignore-submodules=none --untracked-files=all|no -- <paths>` (685-704).
- `git diff --cached --ita-invisible-in-index --ignore-submodules=none --no-ext-diff --no-renames --name-only -z <empty-tree> --` with `GIT_NO_REPLACE_OBJECTS=1` (863-877).
- `git ls-files --stage -z` (851-853), `git ls-tree -r -z <tree> -- <paths>` (896-899).
- `git cat-file blob <oid>` (322-325, 983-985, 1008-1010).
- `git hash-object -w --stdin` with the bytes on stdin (374-377).
- `git update-index -z --index-info` with records on stdin (383-388, 941-946).
- `git add -A -- <paths>` (965-968).
- `git apply -c apply.ignoreWhitespace=no apply --cached --whitespace=nowarn [--reverse] --` with the selected patch on stdin (989-1003).
- Patch preview: `git diff ...` through `patch::diff_args_with_options`, `read_preview_with_limit` (see patch.rs). Nested repo: `git::commit_oid` (744).
- Input is passed as stdin in `checked_input` (1380-1399), never as argv. Paths reach git after `--` in each call. `GIT_LITERAL_PATHSPECS=1` (git.rs:929) turns pathspec magic off.
- Output caps: none in this file (patch read limits live in patch.rs). Cancellation: `preview_if_current` takes a `current()` closure checked around each step (174-222). No kill.
- Untrusted input guards: `is_worktree_path` (1373), `path_bytes` (1365), and the `.gitignore` symlink check (521-531).

### From patch.rs, commit.rs, commit/output.rs
Runner policy as in the staging.rs section above (git.rs:881-938; no timeout or cap in `run()`/`checked()`).
- Preview diffs: `git -c diff.suppressBlankEmpty=false diff --patch --no-color --no-ext-diff --no-textconv --full-index --src-prefix=a/ --dst-prefix=b/ --diff-algorithm=myers --no-indent-heuristic --inter-hunk-context=0 --unified=3|999999 --submodule=short --ignore-submodules=none [--ignore-all-space] ...` (patch.rs:25-48). Output is streamed through `capture()` (patch.rs:94-124): read to the end, only the first 512 KiB or 4 MiB kept. Child is not killed when the limit is reached (no early exit). Reader thread at patch.rs:76.
- Commit steps (commit.rs): `git rev-parse --git-path hooks` (757); `git show -s --no-show-signature --format=%P <oid> --` for amend (770-778); `git read-tree <tree-or---empty>` on a temp index (648-655); `git write-tree` (658); `git hash-object -w --stdin` (667) and `git hash-object -w -t tree --stdin` with empty stdin (711-717); `git merge-file --stdout --object-id <ours> <base> <theirs>` via `merge_file_command` with `GIT_CEILING_DIRECTORIES` set to the parent of the worktree (677-683, git.rs:838-848); `git diff --no-ext-diff --find-renames --ignore-submodules=none --name-status -z <base> <tree> --` (720-731); patch text diff (739-741).
- The commit: `git -c core.hooksPath=<scratch>/hooks ... commit --file=- [--amend] [--signoff] [--no-verify]` (209-218, 823-827). Message on stdin (output.rs:64). Env: `GIT_INDEX_FILE` = commit index; `GITHALO_*` variables for the hook shims (commit.rs:829-868). Stdout and stderr share one pipe (output.rs:54-60). No timeout, no kill. Commit output is read until EOF (output.rs:65).
- Hook shims run the repository's own hooks from its original hooks path with `"$original" "$@"` (commit.rs:994-1008). Reference-transaction shim runs `git symbolic-ref --quiet HEAD`, `git rev-parse --verify "$new^{tree}"` and `git --no-pager show -s --no-show-signature --format=%P "$new"` (commit.rs:1035-1042).
- Untrusted input: the commit message goes on stdin, not argv (output.rs:50-79). Messages with NUL are refused (commit.rs:185). Paths go through `path_bytes` and `is_worktree_path` (commit.rs:909, 923). Error output passes `redact_urls_in_text` (output.rs:75). Patch text in describe is read from git only.
- Output caps: commit output head 4 KiB and tail 12 KiB (output.rs:12-13). Name-status list and merge-file output: uncapped (`run()` collects all stdout in memory).
- Cancellation: none. Each function runs to completion.

<!-- S5 -->

## 6. State, threads, caches and files on disk

### From client/src/staging.rs
- `<git-dir>/index.lock`: created exclusively (`create_new`) by `lock_index` (staging.rs:834-848). Owned by `IndexLock`; removed on drop if still owned (1342-1350). A crash leaves it behind; there is no stale-lock recovery here.
- Temporary index: a `TempDir` named `githalo-*` inside the git dir (818-823), removed when the scope ends. Holds a copy of `index` (copy_index 825; copy mtime preserved 1253-1261).
- `.gitignore` in the worktree root, rewritten whole with `fs::write` (557). No size cap; reads the whole file (533).
- In-memory caps: none on the snapshot (all status records kept). Patch preview cap: 512 KiB for partial context, `patch::FULL_PREVIEW_LIMIT` for full context (staging.rs:727-731).
- Owners: `Repo` (private), `ChangesSnapshot` and `ChangeDiff` (returned to the caller, which keeps them as state in workspace/daily.rs).

<!-- S6 -->

## 7. Suspicions (unverified)

### From client/src/staging.rs (all unverified)
- Slow path, many processes per action: a preview runs symbolic-ref, rev-parse, status, diff, and the HEAD checks again (staging.rs:174-235, 1141-1148). `update_index` and `batch_*` copy the index and run ls-files and status twice (238-285, 403-445). Each call is a separate process with no batching (unverified cost; measure).
- `entries()` can start a second `git diff --cached` when an empty-blob entry exists (856-888). Runs on every index read.
- `add_to_gitignore` writes with `fs::write` (557), not a temp file and rename; a crash mid-write can truncate `.gitignore`. Also a TOCTOU gap: the symlink check at 521-531 is not re-checked before the write.
- `add_to_gitignore` reads the whole `.gitignore` into memory with no cap (533).
- `IndexLock` has no stale-lock handling (834-848). A crash leaves `index.lock` and blocks later writes until a user removes it.
- `checked_input` (1380-1399): git's exit status is checked first (1394), then the stdin write result (1397). If git exits 0 without reading all stdin, the write error (broken pipe) is returned as an error. Looks deliberate; not verified.
- No timeouts on any of these git calls outside an auto-fetch budget (git.rs:1583-1591). A hung `git status` (for example a stuck lock or a network filesystem) blocks the caller indefinitely.
- `update_index` path (238-285) and `apply_diff_block_to_index` (290-400) rely on `DiffSide` and `ChangeKind` checks only; the hunk checks in `apply_hunks` compare the result to the expected preview (1012-1014). Good, but the preview itself can go stale between read and apply; `confirm_diff` (790-816) catches this.

<!-- S7 -->

## 8. Unclear

<!-- S8 -->

## 9. Coverage

<!-- S9 -->
