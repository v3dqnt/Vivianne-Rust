# 16-tests-b: integration tests (slice survey)

Source root: `C:/Users/v3dqn/Work/0901/githalo`. Paths below are relative to `client/tests/`.
Status: complete. All 22 manifest files were read in full. 112 tests are listed in section 3.

## 1. What this slice does

This slice is the test suite of the `githalo` client crate, minus the files the manifest omits (see Coverage). It has two groups:

- `i18n.rs` and `locale.rs`: localization guards. `i18n.rs` parses the production Rust sources and fails if user-facing text is inline Chinese or an English-only label. It also checks the `.ftl` catalogs. `locale.rs` runs alone in its own binary to test the process-global language switch.
- `integration/*.rs`: end-to-end tests that create real Git repositories in temp dirs and call the library (`githalo::history`, `shelf`, `staging`, `diff_apply`, `history_ops`, `cherry_pick`, `rebase_ops`, etc.). `main.rs` folds them into one test binary.

Windows-only: `windows.rs`, `wsl_live.rs` (both behind `#[cfg(windows)]` in `main.rs`).

```mermaid
flowchart TD
  subgraph Localization
    I18N[i18n.rs: source audit + catalog checks]
    LOC[locale.rs: language switch, own binary]
  end
  subgraph Integration[integration/ one binary via main.rs]
    MAIN[main.rs: module list]
    HIST[history_advanced.rs: file history, blame, compare]
    SHELF[shelf_ops.rs: shelve / unshelve / delete]
    DIFF[diff_block_apply.rs: block accept, stage, revert]
    OTHER[manifest-listed files in this slice]
  end
  I18N -->|reads src/ and locales/| SRC[(production sources, .ftl)]
  LOC --> LIB[githalo lib]
  HIST --> GIT[(git binary, temp repo)]
  SHELF --> GIT
  DIFF --> GIT
  OTHER --> GIT
  MAIN --> HIST
  MAIN --> SHELF
  MAIN --> DIFF
```

## 2. Files

### i18n.rs (263 lines, read 1-263)
Purpose: audit production code for untranslated text and check the locale catalogs.
- `Audit` (l.18): collects errors. `check_label` (l.50) flags bilingual-less English labels in calls such as `text_button`, `tooltip`, `aria_label`. `visit_lit_str` (l.136) flags CJK characters and CJK punctuation.
- `is_test` (l.22): skips `#[test]` and `#[cfg(test)]` items, so test code is not audited.
- `scan` (l.148): walks a directory tree and parses every `.rs` file with `syn`.
- `#[path = "../build/locales.rs"] mod locales` (l.12): reuses the build-script locale loader (`load`, `validate`, `compile`, `parse`, `BASE`) directly.
- Tests: see section 3.

### locale.rs (155 lines, read 1-155)
Purpose: one test that changes the global language and checks every localized string. It is alone in its binary because the locale is process-global (module doc, l.1-2).
- Uses `githalo::i18n` (`apply_preference`, `current_locale`, `LanguagePreference`, `GROUP_NAME`), `Registry`, `Workspace`, `RepoRow::test_with_status`, `tr_format!`.
- Callers: none (test only).

### integration/main.rs (33 lines, read 1-33)
Purpose: one test binary. Declares 24 always-on modules (l.4-27) plus `windows` and `wsl_live`, which are `#[cfg(windows)]` (l.29-33). Header comment (l.1-2) gives the filter syntax, e.g. `cargo test git_sync`.
- Note: 7 of the 26 declared modules are not in this manifest: `branch_ops`, `daily_workspace`, `staging_ops`, `stash_content`, `stash_ops`, `stash_workspace`, `workspace_flow` (see Coverage). They are still compiled into the same binary.

### integration/history_advanced.rs (94 lines, read 1-94)
Purpose: file history, blame and revision comparison against a real repo.
- `git` (l.5-33): runs `git -C <root>`, removes `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`, sets `GIT_CONFIG_NOSYSTEM=1` and fixed author/committer env. Panics on non-zero exit.
- `file_history_blame_and_revision_comparison_work_accurately` (l.35-94): uses `history::file_history`, `file_blame`, `compare_revisions`, `compare_file_diff`, `recent_with_limit`.

### integration/shelf_ops.rs (200 lines, read 1-200)
Purpose: shelves (the app's own patch store, separate from `git stash`).
- `init_repo` (l.43-66): creates a repo with `a.txt`, `b.txt`, one commit, `WorktreeTarget` id 1.
- `git` (l.13-41): same isolation as history_advanced.rs, with different author names.
- Tests: see section 3. Calls `shelf::shelve_files`, `file_diff`, `list_shelves`, `unshelve`, `unshelve_files`, `delete_shelf`, `UnshelveOutcome`.
- The fourth argument of `shelve_files` is a bool. In the tests `false` refuses a repo whose index and worktree differ on an unborn branch (l.186) and `true` makes a copy (l.192). The name of this flag is not read in this slice (see Unclear).

### integration/diff_block_apply.rs (240 lines, read 1-240)
Purpose: applying a single diff "block" (hunk piece) from the compare view, and from the commit workspace's stage/unstage/revert actions.
- Module doc (l.1-4) lists the three flows.
- `git` (l.21-34): plain `Command::new("git")` in the repo dir. No env isolation (unlike the two files above). See Suspicions.
- `setup_repo` (l.36-48): `git init -b main`, local user name and email, returns `(TempDir, root, WorktreeTarget)`.
- `local_compare_applies_individual_blocks_with_append_and_undo` (l.50-142) and `working_diff_supports_single_block_stage_unstage_and_revert` (l.144-240).
- Calls: `diff_commit_file_with_local`, `parse_diff_blocks`, `apply_diff_block_to_local_file`, `restore_local_file_bytes`, `staging::changes`, `staging::diff`, `staging::apply_diff_block_to_index`, `DiffBlockKind`.

### integration/windows.rs (271 lines, read 1-271)
Purpose: Windows-only regressions: WSL launcher failures, custom Git routing, long paths, CRLF, junctions. Compiled only on `cfg(windows)`.
- Imports `nested::scan_nested_repos`, `platform::git_path`, `project_files`, `repo_admin::init_repository`, `git_env` override helpers (l.100-103, l.145-149).
- `OverrideGuard` (l.106-111): drop-guard that clears a test Git override for the parent repo.
- Tests: see section 3. Shells out to `git`, `wsl.exe` (indirectly, via `history::recent` and `git::read_sync` on a `\\wsl.localhost\` path), and `cmd.exe /d /c mklink /j` (l.253-255).

### integration/wsl_live.rs (108 lines, read 1-108)
Purpose: optional, `#[ignore]`d live test on a real installed WSL2 distro. Header (l.1-3) gives the run command.
- `linux_git` (l.14-29): calls `wsl.exe -d <distro> --cd / --exec git -C <path>` with `WSLENV` removed. It is the independent oracle, bypassing GitHalo's forwarding.
- Single test: see section 3.

### integration/rebase_ops.rs (284 lines, read 1-284)
Purpose: standard rebase, interactive rebase (reword / pick / squash / drop), and conflict recovery (continue / skip / abort), each re-read from disk with `read_state`.
- `git_cmd` (l.15-34) removes `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`, `GIT_OBJECT_DIRECTORY`; sets `GIT_CONFIG_NOSYSTEM=1` and author env. Does not isolate the user's global Git config.
- `init_repo` (l.47-66) and `commit_file` (l.68-77).
- Calls: `rebase_ops::preview_rebase`, `execute_rebase`, `preview_interactive`, `execute_interactive`, `continue_rebase`, `skip_rebase`, `abort_rebase`, `read_state`; `conflict_ops::read_conflict`, `resolve_conflict` with `ConflictStrategy::KeepBothYoursFirst`.

### integration/cherry_pick_ops.rs (460 lines, read 1-460)
Purpose: cherry-pick preview and execute, conflict continue / abort, merge commits with mainline, stale-preview and dirty-tree guards, empty commits, linked worktrees, and ref decoration in `history::recent`.
- `git_cmd` (l.14-33), `git` (l.35-44), `init_repo` (l.46-65), `commit_file` (l.67-76): same pattern as rebase_ops.rs, with "Cherry Author" identities.
- Calls: `cherry_pick::preview`, `execute` (with `CherryPickOptions { append_source, mainline }`), `continue_pick`, `mark_resolved`, `abort_pick`, `read_state`; `history::recent`; `CommitRefKind`.
- Remote test (l.117-177) clones a bare repo from a local path; no network.

### integration/cherry_pick_workspace.rs (370 lines, read 1-370)
Purpose: the same cherry-pick flows driven through the `Workspace` action layer (`Action::CherryPick(...)`), with asynchronous waits.
- `Harness` (l.15-104): owns a `Workspace`, its update channel and a temp dir. `new` (l.22-32), `create_repo` (l.34-50), `register` (l.52-69) dispatch `Action::AddRepo`. `wait` (l.71-96) polls up to 15 s and applies updates; `drain` (l.98-103) asserts the channel is empty afterwards.
- `git` (l.106-134) and `commit_file` (l.136-141): same isolation pattern as above.
- Tests: see section 3.

### integration/branches_panel_ops.rs (306 lines, read 1-306)
Purpose: branch snapshot (local, remote, tags), remote branch checkout and delete, checkout-and-rebase, branch-filtered history, working-tree compare, and tag comparison with remotes.
- `git` (l.11-26): the only helper here that sets `GIT_CONFIG_GLOBAL=/dev/null`. It does not strip `GIT_*` variables inherited from the parent process (unlike the other helpers).
- `setup_repo_with_remote` (l.28-52): bare `remote.git` plus `local`, pushes `main`.
- Calls: `branch_ops::read_branches`, `checkout_remote_branch`, `delete_remote_branch`; `rebase_ops::checkout_and_rebase`; `history::recent_for_branch`, `compare_with_working_tree`, `compare_working_tree_file_diff`; snapshot methods `tag_remotes`, `read_remote_tags`, `local_tag`, `local_projection`, `same_tag_source`, `same_local_tags`.

### integration/sync_recovery.rs (282 lines, read 1-282)
Purpose: remote sync: retry after a missing repository, keeping verified counts after a failed fetch (persisted across reopen), and fetch with a custom tracking refspec.
- `LOCAL` / `UPSTREAM` constants (l.13-14), `BUNDLE` = `src/git/fixtures/sync.bundle` (l.15) via `CARGO_MANIFEST_DIR`. The fixture file must exist.
- `Fixture` (l.17-64): clones the bundle into a bare `remote.git` and a worktree on branch `base`; optionally `--single-branch`.
- `git` (l.66-86): the most isolated helper in this slice. It removes every `GIT_*` variable, sets `GIT_CONFIG_GLOBAL` to a file in the fixture dir and `init.templateDir=`.
- `wait_for` (l.88-106): 10 s poll loop. `rename_fixture_dir` (l.108-124): retries a directory rename for 5 s on Windows sharing violations (os errors 5 and 32).
- Calls: `Workspace::new`, `Action::AddRepo` / `Reload` / `RefreshRepo`; `git::fetch_upstream`, `read_sync`, `discover`; `history::recent`.

### integration/conflict_rollback_amend.rs (409 lines, read 1-409)
Purpose: merge conflict resolution (yours / theirs / custom / keep-both, delete-modify), file rollback (unstaged, staged, untracked, batch), amend of HEAD, and a large truncated conflict.
- `git_cmd` (l.16-35), `git` (l.37-46), `init_repo` (l.48-67), `commit_file` (l.69-78): same pattern as rebase_ops.rs, with "Conflict Author" identities.
- Calls: `merge_ops::preview`, `execute` (`MergeMode::Default`), `read_state`, `commit_merge`, `abort_merge`; `conflict_ops::read_conflict`, `resolve_conflict` (`ConflictStrategy::{AcceptYours, AcceptTheirs, KeepBothYoursFirst, KeepBothTheirsFirst, CustomContent}`), `rollback_file`, `rollback_files`, `read_head_message`, `amend_commit`; `staging::changes`.

### integration/history_and_merge_ops.rs (554 lines, read 1-554)
Purpose: undo last commit, reset modes and identity guard, revert (clean, conflict, abort), tags (create, list, push, delete), merges (fast-forward, no-ff, three-way, squash), branch create/rename/delete, and the same merge and tag flow through `Workspace` actions.
- `git_cmd` (l.19-38), `git` (l.40-49), `init_repo` (l.51-70), `commit_file` (l.72-81): "Ops Author" identities.
- `wait_workspace` (l.388-408): 15 s deadline, but it calls `rx.recv_blocking().unwrap()` (l.403), which has no timeout. See Suspicions.
- Calls: `history_ops::{undo_last_commit, preview_reset, execute_reset, preview_revert, execute_revert, continue_revert, mark_revert_resolved, abort_revert, read_revert_state, create_tag, list_tags, push_tag, delete_tag}`; `merge_ops::{preview, execute, read_state, commit_merge, mark_resolved, abort_merge}`; `branch_ops::{create_branch_at_commit, read_branches, rename_branch, delete_branch, switch_branch}`; `Workspace` actions `RepoOp(CreateTag | PrepareMerge | ExecuteMerge | MarkMergeResolved | CommitMerge)`.

### integration/proxy_flow.rs (431 lines, read 1-431)
Purpose: HTTP proxy routing for clone, fetch and probe, per-repo proxy rules (explicit, inherited, direct), precedence over Git's own proxy settings, and redaction of credentials in proxy and remote URLs.
- `MockHttpListener` (l.40-121): a loopback-only (`127.0.0.1:0`) TCP recorder. Every connection gets `502 Bad Gateway`, and the first request line is stored. Drop joins the worker thread (l.113-121). No external network is used.
- `ProxyGuard` (l.19-37): clears per-repo proxy overrides on drop. `run_git_local` (l.123-136): plain `git -C` with no env isolation.
- Calls: `repo_admin::{clone_repository_with_proxy, add_remote, init_repository}`, `git::{fetch_all_remotes, read_sync}`, `proxy::{effective_proxy_for, inspect_repo_proxy, probe_proxy_connectivity, set_test_repo_proxy}`, `git_env::set_test_repo_override`.
- The `clone_proxy_overrides...` test (l.169) is `#[cfg(unix)]` and uses a shell wrapper script. It is not built on Windows.

### integration/browsing.rs (673 lines, read 1-673)
Purpose: history browsing and diffs: same-named diffs in two worktrees, root commits, literal pathspecs, reading historical trees and blobs without touching the checkout, project file listing (including symlinks and live changes), multi-commit net and combined diffs, batch cherry-pick and revert, containing refs, and full-context staging.
- `clone_fixture` (l.9-37): clones the bundle `src/git/fixtures/sync.bundle` into `仓库 [branch]` with `GIT_CONFIG_GLOBAL` isolated. This is the only place that isolates the global config. The library calls made later are not isolated.
- `changed_file` (l.39-45): helper that finds a path in `changed_files`.
- `run_git` (l.245-265): sets identities and removes `GIT_DIR` and `GIT_WORK_TREE`, but does not isolate the global config.
- Calls: `history::{recent, changed_files, file_diff, changed_files_for_commits, file_diff_for_commits, file_diff_for_commits_with_context, changed_files_for_commits_with_parents, containing_refs}`; `commit_tree::{read_directory, read_file}`; `project_files::children`; `cherry_pick::execute_batch`; `history_ops::{execute_revert_batch, ...}`; `staging::{changes, diff_with_context, apply_diff_block_to_index}`.

### integration/commit_change_actions.rs (429 lines, read 1-429)
Purpose: per-file compare of a commit with the local file, merge-parent diffs, file patch, selected-file revert and cherry-pick, extract and drop of selected changes from an earlier commit, and markdown `---` and `+++` lines in a patch body.
- `git` (l.14-42): "Alice" identities; global config not isolated.
- `init_repo` (l.44-64): returns `(TempDir, root, WorktreeTarget)`.
- Calls: `history::{diff_commit_file_with_local, file_content_at_revision, file_history_at, changed_files_to_parents, file_diff_to_parent, build_files_patch}`; `history_ops::{apply_commit_file_changes, checkout_files_from_revision, extract_selected_changes, drop_selected_changes}`.
- Line 353 holds a stray English comment ("Wait:"). It is not a bug.

### integration/git_sync.rs (739 lines, read 1-739)
Purpose: sync counts against upstream, upstream configuration states, promisor (partial clone) safety, discovery in nested and linked worktrees, the scope of a refresh fetch, custom refspecs and exclusions, raw non-UTF-8 refs (Unix), environment inheritance, fetch of all remotes with prune, and local change counts.
- Constants `BASE`, `LOCAL`, `UPSTREAM` (l.16-18) are object ids inside `src/git/fixtures/sync.bundle` (l.19). The tests depend on that fixture.
- `Fixture` (l.21-59): bare clone of the bundle plus `clone(name, single_branch)` (`--no-local --branch base`).
- `command` (l.61-77): the best-isolated helper here. It strips all `GIT_*` variables, sets `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL` to `NUL` / `/dev/null`, and `init.templateDir=`.
- `git_output` (l.79-87), `git` (l.89-94, uses `githalo::platform::git_location`), `target` (l.96-102), `counts` (l.104-106).
- Calls: `git::{read_sync, fetch_upstream, fetch_all_remotes, discover, common_dir, read_local_changes_count}`.
- `inherited_repository_environment_does_not_retarget_commands` (l.563-605) re-runs the test binary itself (`--exact`) as a child process.

### integration/remote_and_upstream_ops.rs (518 lines, read 1-518)
Purpose: pull (merge, rebase with autostash, conflict stop), push (force-with-lease, push up to a given commit), upstream set and unset, remote branch listing, ahead / behind / gone, and pull and push for a branch that is not checked out.
- `git_cmd` (l.18-37): strips the repo env vars, sets `GIT_CONFIG_NOSYSTEM=1`. It does not isolate the global config.
- `git` (l.39-51) uses `githalo::platform::git_location` for each argument. `setup_remote_and_clones` (l.53-87): bare `origin.git`, a `seed` that pushes `main`, then `local` and `peer` clones. `configure_repo` (l.89-98), `commit_file` (l.100-109).
- Calls: `branch_ops::{preview_pull, preview_pull_branch, preview_push, preview_push_branch, run_remote_with_options, read_branches, list_remote_branches, set_branch_upstream}`; `PullStrategy`, `PushOptions`, `RemoteOutcome`; `merge_ops` and `rebase_ops` read and abort.

### integration/repo_admin_ops.rs (735 lines, read 1-735)
Purpose: repository admin end to end: init, clone, remote CRUD, linked-worktree lifecycle (add, list, lock, unlock, remove, prune), the state stamp that detects external worktree changes, per-worktree metrics with cancel, remove-with-branch, and worktree sync (fast-forward, rebase, merge, autostash, alternate base, conflicts).
- `git` (l.9-37): strips `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR` (not `GIT_OBJECT_DIRECTORY`). Sets `GIT_CONFIG_NOSYSTEM=1` and identities. Does not isolate the global config.
- Calls: `repo_admin::{init_repository, clone_repository, add_remote, list_remotes, set_remote_url, remove_remote, add_worktree, list_worktrees, lock_worktree, unlock_worktree, remove_worktree, remove_worktree_with_branch, prune_worktrees, read_worktree_metrics, preview_worktree_sync, execute_worktree_sync, detect_in_progress_op}`; `git::{read_sync_with_common, read_local_changes_count}`; `rebase_ops::abort_rebase`; `merge_ops::abort_merge`.

### integration/worktree_workspace.rs (476 lines, read 1-476)
Purpose: the same worktree flows driven through `Workspace` actions: select a linked worktree that is not in the repo list, stage and commit in it, remove the active linked worktree and fall back to main, shelving inside the combined Stash panel, and worktree-sync conflict attention with abort.
- `Harness` (l.21-90): as in cherry_pick_workspace.rs, with a 15 s wait. `init_main_repo` (l.40-71) registers the repo through `Action::AddRepo`.
- `git` (l.92-120): identities set, global config not isolated.
- Tests: see section 3.

## 3. Features (tests)

Convention for every test below: the tests build repos in `tempfile` dirs and run the `git` on PATH. Setup commands made by the test's own helpers usually set `GIT_CONFIG_NOSYSTEM=1` and local `user.name` / `user.email` / `commit.gpgSign=false`. Only `branches_panel_ops.rs`, `sync_recovery.rs`, `git_sync.rs` (`command`) and `browsing.rs` (`clone_fixture`) also isolate the global config for setup commands. The library calls each test makes (for example `read_branches`, `read_sync`, `history::recent`) run `git` inside the test process, and this slice never sets `GIT_CONFIG_GLOBAL` for them, so `user cfg no` below means "setup isolated", not "library isolated" (see Unclear). `net no` means no external network; loopback mocks still count as no. `wsl no` means no WSL distro is used unless marked.

Format: `Needs: <git/none> | net <yes/no> | wsl <yes/no> | user cfg <yes/no>`.

### i18n.rs
- [ ] 16-001 `production_strings_are_localized` (i18n.rs:170-180): walks `src/` (relative to the crate dir) and fails on any CJK string literal or bilingual-less English label in UI calls, outside `#[test]` / `#[cfg(test)]` items. Needs: none | net no | wsl no | user cfg no.
- [ ] 16-002 `audit_rejects_inline_text_even_inside_macros_and_language_branches` (i18n.rs:182-200): an inline fixture must yield exactly 6 violations: CJK in `dialog_heading`, English-only `aria_label`, `text_button` label `Save`, CJK in `format!`, CJK in `tr("名称", ...)`, CJK in an `is_zh()` branch. The `tr!(ID)` key and the `cfg(test)` module are not flagged. Needs: none | net no | wsl no | user cfg no.
- [ ] 16-003 `all_shipped_catalogs_are_complete_for_both_shortcut_styles` (i18n.rs:202-215): loads `locales/` for mac and non-mac shortcut styles; every catalog has every base key; `zh-CN` exists; compiled output contains `⇧⌘` or `Ctrl+Shift+`. Needs: none | net no | wsl no | user cfg no (reads the repo's `locales/`).
- [ ] 16-004 `compiler_uses_english_for_an_incomplete_locale_including_formatters` (i18n.rs:217-239): missing keys fall back to English, the English table is emitted before German, and `{ $path }` becomes `{path}` in each table. Needs: none | net no | wsl no | user cfg no.
- [ ] 16-005 `invalid_resources_and_inconsistent_arguments_are_rejected` (i18n.rs:241-263): duplicate key, empty value, unclosed placeholder, unknown reference and duplicate select variant are rejected. A locale with missing or extra placeholders is rejected, and reordered placeholders are accepted. Needs: none | net no | wsl no | user cfg no.

### locale.rs
- [ ] 16-006 `switch_languages_for_commit_previews_groups_and_access_errors` (locale.rs:11-155): alone in its binary because the language is process-global. Unknown, empty, `C` and `POSIX` keys map to English and `system` maps to System. The test then switches EN, ZH, EN and checks: workspace group names, the repo issue `Detached HEAD` / `分离 HEAD`, the `git::discover` error prefix, the registry error, reset/merge/cherry-pick/rebase preview labels, the diff-apply refusal of a truncated preview, plural forms of `tr_format!`, and that formatter args are evaluated once. Needs: git (probably, see Unclear) | net no | wsl no | user cfg no.

### integration/history_advanced.rs
- [ ] 16-007 `file_history_blame_and_revision_comparison_work_accurately` (history_advanced.rs:35-94): `file_history` lists only the two commits that touch `lib.rs` (skips the unrelated c2); `file_blame` attributes line 1 to c1 and lines 2-3 to c3; `compare_revisions` c1..c3 returns 2 files; `compare_file_diff` contains the edits; `recent_with_limit(2)` returns 2 commits. Needs: git | net no | wsl no | user cfg yes.

### integration/shelf_ops.rs
- [ ] 16-008 `shelve_selected_files_preserves_remaining_work_and_leaves_git_stash_untouched` (shelf_ops.rs:68-122): shelving only `a.txt` and an untracked `notes.txt` reverts those two and leaves `b.txt` edited. Shelf diffs show the content. `unshelve(keep=false)` restores both files and deletes the shelf. `git stash list` stays empty throughout. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-009 `shelf_keep_entry_and_delete` (shelf_ops.rs:124-142): shelving all changes (empty path list) reverts the file; `unshelve(keep=true)` restores it and keeps the entry; `delete_shelf` removes it. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-010 `restoring_one_shelf_file_leaves_other_paths_and_the_original_shelf` (shelf_ops.rs:144-171): `unshelve_files` rejects an empty list and an unknown path. Restoring only `a.txt` leaves `b.txt` at base and the index unchanged, and the shelf still holds both files. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-011 `shelving_an_unborn_mixed_file_preserves_the_worktree_and_index` (shelf_ops.rs:173-200): on an unborn branch with index and worktree differing, the default call refuses and leaves both untouched. The flag-`true` call makes a copy whose diff shows the working content and leaves the index as it was. Needs: git | net no | wsl no | user cfg yes.

### integration/diff_block_apply.rs
- [ ] 16-012 `local_compare_applies_individual_blocks_with_append_and_undo` (diff_block_apply.rs:50-142): a compare with local classifies 3 blocks (Modified, Added, Removed). Applying the Removed block re-inserts the line; undo restores the exact previous bytes; `append=true` keeps the local line and adds the historical one; after a re-diff, applying the Added block removes the local-only line. Needs: git | net no | wsl no | user cfg yes (no git env isolation, see Suspicions).
- [ ] 16-013 `working_diff_supports_single_block_stage_unstage_and_revert` (diff_block_apply.rs:144-240): two blocks inside one hunk. Staging block 0 writes only `beta-changed` to the index and leaves the worktree alone. Reverting the other block restores the index content; undo restores the worktree bytes. Unstaging from the staged diff puts the index back to HEAD and leaves the worktree alone. Needs: git | net no | wsl no | user cfg yes.

### integration/windows.rs (only built on Windows)
- [ ] 16-014 `unavailable_wsl_reports_launcher_errors_without_blocking_native_repositories` (windows.rs:11-96): for an unregistered `\\wsl.localhost\` distro, `history::recent`, `git::discover`, `read_local_changes_count`, `project_files::children` and `read_file` all return the same launcher diagnostic. `read_sync` gives `WorktreeUnavailable`. A native repo in the same workspace reaches status `main` within 20 s, and the missing repo's row carries the diagnostic. Needs: git and Windows; wsl.exe launcher (see Unclear) | net no | wsl no (no distro needed, but the launcher path is exercised) | user cfg yes.
- [ ] 16-015 `custom_git_routes_windows_paths_and_child_repositories_without_affecting_siblings` (windows.rs:98-168): a broken per-repo Git override makes the parent and its child fail (no silent fallback to PATH) while a sibling still reads `UnbornBranch`. Pointing the override at the real Git makes the child inherit it, the sibling has none, and an upper-cased path routes the same way. Needs: git on PATH, Windows | net no | wsl no | user cfg yes. Writes a process-global override (`set_test_repo_override`), restored by `OverrideGuard` only for the parent (l.106-111, l.124).
- [ ] 16-016 `long_unicode_file_stages_crlf_and_preserves_working_bytes` (windows.rs:170-209): a path over 275 characters with Unicode and brackets. With `.gitattributes` `eol=crlf`, staging stores LF in the index (`one\ntwo\n`) while the working file keeps CRLF. Needs: git, Windows (uses `core.longpaths=true` explicitly, l.197) | net no | wsl no | user cfg yes.
- [ ] 16-017 `long_worktree_root_matches_native_git_or_reports_its_path_limit` (windows.rs:211-243): a root of 280+ characters. If `git init` succeeds, `discover` returns the canonical root. Otherwise `init_repository` must fail with a message containing `repository path`. Either branch passes, so this proves little on its own. Needs: git, Windows | net no | wsl no | user cfg yes.
- [ ] 16-018 `junctions_do_not_expand_nested_repos_or_delete_the_target_directory` (windows.rs:245-271): a junction (`mklink /j`, no admin needed) inside the workspace points at an outside repo. The nested-repo scan skips it, the listing marks it not a directory, creating through it or as `.GIT` is refused, and deleting the junction leaves the outside files. Needs: Windows, `cmd.exe` | git no | net no | wsl no | user cfg no.

### integration/wsl_live.rs (ignored by default)
- [ ] 16-019 `real_wsl_preserves_unset_git_environment_for_diff_index_and_commit` (wsl_live.rs:31-108, `#[ignore]`): on a real WSL2 distro named by `GITHALO_TEST_WSL_DISTRO`, the repo is created under `\\wsl.localhost\<distro>\tmp`. The test checks clean status, `file_diff` contains `+before`, a Unicode block is staged to the Linux index, a commit made through GitHalo matches the Linux `HEAD`, and the tree is clean afterwards. Needs: git on the distro, WSL2 distro | net no | wsl yes | user cfg yes (on the distro).

### integration/rebase_ops.rs
- [ ] 16-020 `standard_rebase_replays_two_commits_onto_another_branch` (rebase_ops.rs:79-111): `preview_rebase` onto `refs/heads/main` lists the two feature commits in order. `execute_rebase` completes with HEAD two commits above main's tip, and `read_state` is `None` afterwards. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-021 `interactive_rebase_reorders_rewords_squashes_and_drops_commits` (rebase_ops.rs:113-164): a plan of reword, pick, squash-with-new-message and drop yields exactly the two expected subjects. The dropped file is gone and the others remain. No state is left. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-022 `rebase_conflict_recovery_supports_continue_skip_and_abort_across_fresh_reads` (rebase_ops.rs:166-239): a conflict stops with `conflicts == [shared.txt]` and progress `(1, 2)`. Three runs, each re-reading state with `read_state`: (a) resolve with `KeepBothYoursFirst` then continue (content `main-1\nfeat-1\n`); (b) skip (content `main-1`, next commit kept); (c) abort (HEAD and branch `feature` restored to the original tip). Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-023 `interactive_rebase_skip_after_conflict_does_not_overwrite_previous_commit` (rebase_ops.rs:241-284): picking c1, dropping c2 and picking c3 conflicts on c3. Skipping c3 keeps c1 as HEAD's subject and `a.txt` intact, and clears state. Needs: git | net no | wsl no | user cfg yes.

### integration/cherry_pick_ops.rs
- [ ] 16-024 `cherry_pick_from_local_branch_creates_new_commit_with_expected_parent_and_patch` (cherry_pick_ops.rs:79-114): preview shows branch `refs/heads/main`, one file, not a merge, not already on HEAD. Execute gives a new commit whose parent is the old main tip, with the file content and the original subject; no state left. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-025 `cherry_pick_from_remote_tracking_branch_with_append_source_suffix` (cherry_pick_ops.rs:117-177): a bare repo on a local path is pushed to and cloned; `origin/hotfix/patch` decorates the commit in `history::recent`. Cherry-picking with `append_source=true` adds `(cherry picked from commit <oid>)` to the message. Needs: git | net no (local bare repo) | wsl no | user cfg yes. The `clone` exit status is not checked (l.129-137).
- [ ] 16-026 `cherry_pick_conflict_resolve_and_continue_commits_merged_tree` (cherry_pick_ops.rs:180-245): conflict stops with `CHERRY_PICK_HEAD`, the subject and `shared.txt`. `continue_pick` and `mark_resolved` with markers still on disk must fail. After a manual resolve, `mark_resolved` works and `continue_pick` creates the merged commit. `ls-files -u` is empty afterwards. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-027 `cherry_pick_conflict_abort_restores_head_index_and_worktree` (cherry_pick_ops.rs:248-276): abort after a conflict returns HEAD to the pre-pick tip, the file to `main`, leaves `status --porcelain` empty and no unmerged entries. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-028 `cherry_pick_merge_commit_requires_mainline_and_applies_with_mainline` (cherry_pick_ops.rs:279-321): picking a merge without mainline is an error. With `mainline=1` the feature diff applies cleanly. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-029 `cherry_pick_rejects_stale_head_dirty_overwrite_and_unborn_branch` (cherry_pick_ops.rs:324-353): preview on an unborn branch with a fake oid errors. A dirty file that the pick would overwrite makes `execute` fail with no state left and the dirty content kept. A preview taken before HEAD moves is rejected by `execute`. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-030 `cherry_pick_empty_commit_stops_cleanly_and_can_abort` (cherry_pick_ops.rs:356-376): picking a commit already on HEAD (`already_on_head`) stops with `is_empty_commit`, no conflicts. `continue_pick` fails, `abort_pick` returns HEAD to the same oid and clears state. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-031 `cherry_pick_on_linked_worktree_is_isolated_from_main_worktree` (cherry_pick_ops.rs:379-428): a conflict in a linked worktree (branch `linked-branch`) is visible only through that worktree's target. The main worktree reads no state. Aborting clears only the linked one. Needs: git (worktree support) | net no | wsl no | user cfg yes.
- [ ] 16-032 `history_recent_attaches_head_local_remote_and_tag_refs` (cherry_pick_ops.rs:431-460): `history::recent` decorates HEAD with `Head` (`dev`), the first commit with `LocalBranch` (`main`) and annotated tag `v1.0`. The remote-branch case is covered by 16-025 only. Needs: git | net no | wsl no | user cfg yes.

### integration/cherry_pick_workspace.rs
- [ ] 16-033 `workspace_cherry_pick_success_and_conflict_continue_abort_flow` (cherry_pick_workspace.rs:144-287): through `Workspace` actions: the default branch filter is `HEAD` and hides feat-only commits until the filter is cleared. A clean pick applies. A conflicting pick stops, `MarkResolved` clears the conflict, `Continue` finishes. A second conflict is aborted and HEAD returns to the pre-pick commit. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-034 `workspace_switching_repos_isolates_cherry_pick_state_and_rejects_stale_preview` (cherry_pick_workspace.rs:290-370): a preview taken on repo A is rejected (`daily.error` set) when executed after selecting repo B. Conflict state in A does not show in B. Re-selecting A shows the conflict again, and an external `git add` in A clears it on reload. Needs: git | net no | wsl no | user cfg yes.

### integration/branches_panel_ops.rs
- [ ] 16-035 `read_branches_includes_local_remote_and_tags` (branches_panel_ops.rs:54-92): the snapshot lists 2 local branches, the remote `origin/gitbutler/target` with remote and short name, an annotated tag whose oid is the branch tip, and a lightweight tag. Needs: git | net no | wsl no | user cfg no (`GIT_CONFIG_GLOBAL=/dev/null`).
- [ ] 16-036 `checkout_and_delete_remote_branch` (branches_panel_ops.rs:94-136): checking out a remote-only branch creates a local tracking branch whose upstream is `refs/remotes/origin/fix/remote-only`. `delete_remote_branch` removes it from the bare remote. Needs: git | net no (local bare repo) | wsl no | user cfg no.
- [ ] 16-037 `checkout_and_rebase_switches_and_replays_commits` (branches_panel_ops.rs:138-170): `checkout_and_rebase` switches to `feature/a` and replays it onto `main`, leaving both files present. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-038 `recent_for_branch_filters_commit_history` (branches_panel_ops.rs:172-206): with no branch, `recent_for_branch` returns all 3 commits. With a branch ref it returns only that branch's commits (the other branch's commit is excluded). Needs: git | net no | wsl no | user cfg no.
- [ ] 16-039 `compare_with_working_tree_detects_branch_and_disk_changes` (branches_panel_ops.rs:208-228): a dirty `README.md` shows as one `M` file, its diff contains the added line, and the branch snapshot's HEAD oid is unchanged. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-040 `tag_locations_compare_real_refs_without_writing_or_fetching` (branches_panel_ops.rs:230-306): the most detailed test in the file. It covers tag-remote ordering, remote tag snapshots against local tags (moved, unchanged, re-annotated), remote-only tag projection, a cancel closure that returns an error, rejection of a raw URL as remote name, `show-ref` unchanged (no writes), and change detection through `same_tag_source`, `same_local_tags` and `remote set-url`. Needs: git | net no | wsl no | user cfg no.

### integration/sync_recovery.rs
- [ ] 16-041 `first_retry_fetches_after_the_repository_reappears` (sync_recovery.rs:126-163): hiding `.git` gives an issue containing `Unable to access`. Restoring it and moving the remote branch forward, then `RefreshRepo`, gives `behind: 1` and a `last_fetch` time. Needs: git | net no | wsl no | user cfg no. Windows-only retry loop (l.108-124).
- [ ] 16-042 `failed_fetch_keeps_the_counts_and_time_from_the_verified_success` (sync_recovery.rs:165-243): after a good fetch, moving the remote away shows `Fetch failed`. The row is `historical` and keeps the counts and time of the last verified success, and this survives reopening the workspace database. Needs: git | net no (local remote directory) | wsl no | user cfg no.
- [ ] 16-043 `history_includes_the_commit_at_a_custom_tracking_ref` (sync_recovery.rs:245-282): with a custom fetch refspec `+refs/heads/*:refs/custom/team/*` and `branch.base.merge`, `fetch_upstream` returns the upstream oid, `behind` is 1, and `history::recent` includes that commit. Needs: git | net no | wsl no | user cfg no.

### integration/conflict_rollback_amend.rs
- [ ] 16-044 `three_way_conflict_reads_all_stages_and_resolves_yours_theirs_and_both` (conflict_rollback_amend.rs:80-144): three conflicts stop a merge. `read_conflict` returns base, yours and theirs. A custom content with leftover markers is rejected. AcceptYours, AcceptTheirs and KeepBothYoursFirst write the expected files. `commit_merge` clears the state. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-045 `three_way_conflict_handles_delete_modify_conflict` (conflict_rollback_amend.rs:146-175): with yours deleted and theirs modified, `KeepBothYoursFirst` is an error. AcceptYours removes the file and clears the unmerged index entries. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-046 `rollback_file_reverts_unstaged_untracked_and_staged_independently` (conflict_rollback_amend.rs:177-236): rolling back one unstaged edit keeps another. An untracked file is removed. A staged edit is restored from HEAD and a staged new file is removed. The index is clean afterwards. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-047 `amend_commit_updates_message_and_staged_tree_preserving_parent` (conflict_rollback_amend.rs:238-266): amend changes the message and adds the staged file, keeping the parent. A stale expected head oid is rejected. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-048 `rollback_files_batch_handles_staged_added_modified_unstaged_and_untracked` (conflict_rollback_amend.rs:268-324): a batch of 5 items (two staged new nested files, a staged edit, an unstaged edit, an untracked file) returns count 5, removes the new files and the untracked file, restores both edited files, and leaves `status --porcelain` empty. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-049 `keep_both_merges_only_conflict_hunks_without_duplicating_shared_context` (conflict_rollback_amend.rs:326-380): with `KeepBothYoursFirst` and `KeepBothTheirsFirst`, only the conflicting middle lines are duplicated. The shared header and footer appear once. Aborting and re-previewing works in between. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-050 `truncated_conflict_can_accept_the_complete_side_but_cannot_stage_a_preview` (conflict_rollback_amend.rs:382-409): a ~336 KB conflicted file. `editable_working_copy()` is `None`. A custom content built from the truncated side is rejected and the file is unchanged. `AcceptYours` writes the full content and the index matches it. Needs: git | net no | wsl no | user cfg yes.

### integration/history_and_merge_ops.rs
- [ ] 16-051 `undo_commit_soft_resets_head_and_keeps_changes_staged` (history_and_merge_ops.rs:83-103): undo is refused for a root commit and for a non-HEAD commit. Undoing HEAD moves HEAD back, leaves the change staged, and keeps the worktree content. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-052 `reset_modes_soft_mixed_hard_and_keep_match_git_semantics` (history_and_merge_ops.rs:105-153): soft keeps the change staged. Mixed unstages it and keeps the worktree. Hard discards it and the preview reports `dirty_files == 1`. Keep is refused when a local edit would be overwritten, and HEAD and the file are unchanged. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-053 `hard_reset_rejects_a_replacement_at_the_same_path_and_head` (history_and_merge_ops.rs:155-175): a preview is taken, then the repo directory is replaced by a clone at the same path with the same HEAD and a different uncommitted file. Hard reset is refused and the replacement file is not touched. This is the identity-guard test. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-054 `revert_clean_and_conflict_continue_and_abort` (history_and_merge_ops.rs:177-230): a clean revert removes the added file. A conflicting revert stops with `revert_head`. `continue_revert` is refused while conflicts remain. After a manual resolve it creates the revert commit. A second conflicting revert is aborted and HEAD is restored. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-055 `tag_create_list_push_and_delete` (history_and_merge_ops.rs:232-262): light and annotated tags are created (annotated subject is the message). A duplicate name is refused. `list_tags` counts 2. `push_tag` writes to a local bare origin. `delete_tag` removes the local tag and leaves the remote one. Needs: git | net no (local bare repo) | wsl no | user cfg yes.
- [ ] 16-056 `merge_fast_forward_no_ff_squash_and_conflict_recovery` (history_and_merge_ops.rs:264-348): despite the name, squash is not in this test (see 16-059). It covers: fast-forward (`FastForwarded`); `--no-ff` creates a two-parent commit; a three-way conflict where `FastForwardOnly` is refused and `Default` stops with `merge_head`. `commit_merge` before resolve fails. After `mark_resolved` the merge commit has both parents. Abort restores the file. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-057 `branch_create_at_commit_rename_and_delete` (history_and_merge_ops.rs:350-386): a branch is created at an older commit and checked out. It is renamed while checked out. Deleting the checked-out branch is refused. Deleting an unmerged branch without force is refused, and force delete works after switching back to `main`. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-058 `workspace_merge_conflict_and_tag_flow` (history_and_merge_ops.rs:410-491): through `Workspace` actions, a tag is created, a merge is prepared and executed to a conflict, the conflict is marked resolved, and the merge is committed with the resolved file content. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-059 `squash_merge_conflict_detect_commit_and_abort` (history_and_merge_ops.rs:493-554): a squash conflict is detected by `read_state` (`is_squash`). After resolving, `commit_merge` creates a single-parent commit with the given subject. A second squash conflict is aborted: HEAD is restored, `.git/SQUASH_MSG` is removed, and the status is clean. Needs: git | net no | wsl no | user cfg yes.

### integration/proxy_flow.rs
- [ ] 16-060 `clone_with_proxy_routes_traffic_to_proxy_and_redacts_credentials_on_failure` (proxy_flow.rs:138-167): a clone with a custom proxy URL (credentials in the URL) hits the loopback proxy and never the target. The clone fails with 502 and the error text does not contain the password. Needs: git | net no (loopback mocks only) | wsl no | user cfg yes.
- [ ] 16-061 `clone_proxy_overrides_config_loaded_after_destination_initialization` (proxy_flow.rs:169-220, `#[cfg(unix)]`, not built on Windows): a config file included late through `includeIf gitdir:` sets a different proxy, and the explicitly requested proxy still wins. A shell wrapper points Git at a custom global config. Needs: git and a POSIX shell | net no | wsl no | user cfg no (wrapper sets `GIT_CONFIG_GLOBAL`).
- [ ] 16-062 `per_repo_proxy_supports_parent_inheritance_and_direct_bypass_over_local_gitconfig` (proxy_flow.rs:222-314): a child repo inherits the parent's explicit proxy (traffic goes to the mock proxy). A child set to Direct bypasses the proxy even though its local `http.proxy` is set. The TCP connectivity probe against the proxy succeeds. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-063 `explicit_repo_proxy_overrides_git_url_and_remote_proxy_settings` (proxy_flow.rs:316-376): the app's repo proxy beats `http.<url>.proxy`. After adding `remote.origin.proxy`, the probe still uses the app proxy. In `SystemDefault` mode, Git's own proxy is used. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-064 `inspect_repo_proxy_detects_local_proxy_redaction_and_ssh_only_remotes` (proxy_flow.rs:378-431): credentials are redacted in both `http.proxy` (`bob:***`) and an HTTPS remote URL (`alice:***`). A repo with only an SSH remote is flagged `ssh_only_remotes`. Needs: git | net no | wsl no | user cfg yes.

### integration/browsing.rs
- [ ] 16-065 `history_and_same_named_diffs_follow_the_selected_worktree` (browsing.rs:47-88): two clones of the same bundle, on branches `local` and `upstream`, have different tips. Their history lists do not include each other's tip. The same-named `src/main.rs` diff differs in each. Needs: git | net no | wsl no | user cfg yes (library calls not isolated).
- [ ] 16-066 `root_commit_displays_an_added_file_diff` (browsing.rs:90-108): the root commit lists `README.md` as `A` with no previous path. Its diff has `--- /dev/null` and `+++ ... README.md`. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-067 `file_diff_rejects_paths_outside_the_worktree_and_uses_literal_pathspecs` (browsing.rs:110-126): `../outside.rs` and an absolute path outside the repo are refused. The magic pathspec `:(glob)**` is treated literally and returns an empty diff. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-068 `snapshot_tree_reads_only_the_selected_revision_and_never_the_checkout` (browsing.rs:128-172): `read_directory` and `read_file` at `HEAD~1` return the old tree and blob even though the checkout has a dirty README, an untracked file and a deleted `src/main.rs`. HEAD and `status --porcelain` are unchanged. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-069 `project_directories_follow_the_worktree_and_read_live_changes` (browsing.rs:174-216): `children` lists the second worktree's folders, and the first worktree is unaffected. Files created or removed on disk show on the next call. `..` and absolute paths outside the worktree are refused. Needs: none (no git calls) | net no | wsl no | user cfg no.
- [ ] 16-070 `project_file_tree_does_not_descend_into_symlinks` (browsing.rs:218-243, `#[cfg(unix)]`, not built on Windows): symlinks pointing outside and inside the tree are listed as not directories. Listing through either fails and a real empty directory is empty. Needs: none | net no | wsl no | user cfg no.
- [ ] 16-071 `multi_commit_selection_computes_contiguous_net_diff_and_non_contiguous_combined_diff` (browsing.rs:267-349): for a contiguous range, the net diff cancels a file added and deleted inside it (`temp.txt` absent). A range that reaches the root reads the body and marks files `A`. A non-contiguous selection gives per-commit sections (the combined diff contains `commit `). Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-072 `multi_commit_batch_handles_cross_branch_merge_empty_and_rename_commits` (browsing.rs:351-422): for each of five commits (root, empty, rename, feature, merge) a one-commit batch equals `changed_files`. A merge gives two parent groups. A cross-branch selection includes the renamed, main-only and feature-only files, and the diff against the first parent contains `+feat`. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-073 `single_commit_read_preserves_paths_and_rejects_missing_shallow_parents` (browsing.rs:424-457): an awkward file name is kept (newline and tab on Unix, spaces and `ü` on Windows). The body is split correctly. A commit in a `--depth=1` clone cannot be diffed because its parent is missing, and that is an error. Needs: git | net no (local clone) | wsl no | user cfg yes.
- [ ] 16-074 `batch_cherry_pick_and_batch_revert_apply_multiple_commits` (browsing.rs:459-515): `execute_batch` cherry-picks two feature commits oldest first. `execute_revert_batch` then reverts the two newest commits on `main`, removing both files. Needs: git | net no | wsl no | user cfg yes (identity set locally, as the test notes).
- [ ] 16-075 `containing_refs_sorts_head_local_branches_remote_branches_and_tags` (browsing.rs:517-563): `containing_refs` for the base commit returns, in order, HEAD (`release/31.41`), local `main` and `release/31.40`, remote `origin/main`, and tag `v1.0.0`. The tip commit returns only the HEAD ref. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-076 `full_context_diff_returns_entire_file_and_supports_staging_single_block` (browsing.rs:565-673): a compact commit diff has two hunks and omits the middle. The full-context diff has one hunk and every line. The working tree has two edits: the full-context diff of it shows both. Staging only the second block writes just that change to the index, and the other edit stays unstaged. Needs: git | net no | wsl no | user cfg yes.

### integration/commit_change_actions.rs
- [ ] 16-077 `compare_with_local_before_and_after_plus_repo_version_and_history_up_to_here` (commit_change_actions.rs:67-158): "After" compares the commit with the local file (v2 vs v4). "Before" compares the parent (v1 vs v4). An added file compared "Before" has only the right side. `file_content_at_revision` returns the exact old blob with its byte count. `file_history_at` from c2 stops at c2 (two entries). Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-078 `show_changes_to_parents_lists_each_parent_diff_for_merge_commit` (commit_change_actions.rs:160-196): for a merge, `changed_files_to_parents` gives two groups: the main parent with `feat.txt` and the feature parent with `main.txt`. `file_diff_to_parent` against the feature parent shows the main-side text. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-079 `revert_cherry_pick_get_from_revision_and_create_patch_work_on_selected_file` (commit_change_actions.rs:198-262): `build_files_patch` contains only `a.txt`. `apply_commit_file_changes` with revert=true reverts `a.txt` in the worktree only, with no commit, and `b.txt` is untouched. With revert=false it re-applies. `checkout_files_from_revision` restores `a.txt` from the older commit. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-080 `extract_selected_changes_splits_earlier_commit_in_memory_preserving_dirty_worktree` (commit_change_actions.rs:264-324): `extract_selected_changes` splits commit c2 into a commit with `a.txt` only and a new commit `c2b` with `b.txt` only, on top of a rewritten history that keeps c3. The dirty `a.txt` in the worktree is kept. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-081 `drop_selected_changes_rewrites_head_and_earlier_commit_safely` (commit_change_actions.rs:326-388): dropping is refused while the target file has unsaved edits. With a clean file, dropping from HEAD removes it from the commit. Dropping a file from an earlier commit (c3) rewrites history and keeps the later commits and the unrelated files. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-082 `local_compare_diff_preserves_markdown_dashes_and_pluses_in_body` (commit_change_actions.rs:390-429): the patch header is rewritten to `a/doc.md` and `b/doc.md`. Body lines `---` and `+++ keep plus line` are kept as they are. Needs: git | net no | wsl no | user cfg yes.

### integration/git_sync.rs
- [ ] 16-083 `sync_counts_match_git_in_both_directions` (git_sync.rs:108-133): ahead and behind counts for four ref layouts (equal, 3 behind, 2 ahead, 2 ahead and 1 behind) match `git rev-list --left-right --count`. `branch.base.pushRemote` does not change the counts. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-084 `sync_distinguishes_unconfigured_unavailable_local_and_special_heads` (git_sync.rs:135-201): no upstream gives `NotConfigured` and `NoUpstream`. A missing remote branch gives `Unavailable` with a tracking ref, and without `remote.origin.fetch` the tracking ref is `None`. A local upstream (`remote = .`) gives counts 0/2 and `Local`. A detached HEAD gives `DetachedHead` and `NoUpstream`. An empty repo gives `UnbornBranch`. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-085 `local_sync_does_not_fetch_missing_promisor_objects` (git_sync.rs:203-231): with `remote.origin.promisor=true` and a tracking ref pointing at an absent object, `read_sync` reports `ReadFailed` and does not lazily fetch (checked with `GIT_NO_LAZY_FETCH`). Needs: git | net no (the test checks that no fetch happens) | wsl no | user cfg no.
- [ ] 16-086 `discovery_and_reads_stay_with_the_registered_worktree` (git_sync.rs:233-274): `discover` from a subfolder returns the repo root. A bare remote path and an empty path are refused. A nested repo whose `.git` is renamed away is reported as `WorktreeUnavailable`, and `discover` returns the outer repo. A linked worktree has its own root, and both worktrees share one common dir (`outer/.git`) with counts 0/0 and 2/1. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-087 `refresh_fetches_only_the_bound_ref_and_preserves_head_index_and_files` (git_sync.rs:276-330): `fetch_upstream` moves only the bound tracking ref. HEAD, index, `FETCH_HEAD`, a staged and unstaged file and an untracked file keep their bytes, and the ref names are unchanged. A second call returns the same result. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-088 `explicit_fetch_recovers_missing_custom_tracking_ref_and_can_retry` (git_sync.rs:332-397): with a custom refspec `+refs/heads/*:refs/custom/team/*` and a missing upstream, the state is `Unavailable` and the fetch errors. After the remote branch is created, the fetch succeeds into `refs/custom/team/upstream` and counts become 0/1. `origin/base` stays at BASE. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-089 `refresh_snapshot_survives_a_branch_switch_but_rejects_a_remapped_upstream` (git_sync.rs:399-443): a snapshot taken on `base` still fetches the original upstream after a switch to `release` tracking another remote. Changing `remote.origin.fetch` to a custom refspec makes the old snapshot's fetch fail, and the new state is unchanged. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-090 `fetch_respects_exclusions_and_preserves_local_branches` (git_sync.rs:445-490): a negative refspec (`^refs/heads/ba*`) makes the fetch error and leaves the tracking ref at BASE. An alias refspec plus a symbolic ref is refused. A refspec that would overwrite local branch `other` is refused. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-091 `raw_refs_and_literal_paths_round_trip_through_git` (git_sync.rs:492-561, `#[cfg(unix)]`, not built on Windows): non-UTF-8 ref names and a repo path with a newline, tab and brackets round-trip through `read_sync` and `fetch_upstream`. The test uses `--ref-format=reftable` only if `git init -h` advertises it. Needs: git (POSIX) | net no | wsl no | user cfg no.
- [ ] 16-092 `inherited_repository_environment_does_not_retarget_commands` (git_sync.rs:563-605): a child test process with `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR`, `GIT_OBJECT_DIRECTORY` and `GIT_CONFIG_COUNT` pointing at a different repo still reads the intended repo (root and branch `base`, counts 0/0). The test re-runs its own binary with `--exact`. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-093 `fetch_all_remotes_discovers_new_branches_prunes_deleted_and_handles_detached_head` (git_sync.rs:607-711): `fetch_all_remotes` counts 1 new and 1 updated branch with no warnings. A deleted remote branch is pruned (`pruned_branches == 1`). On a detached HEAD, new remote branches are still fetched and upstream is `NoUpstream`. With a second, broken remote, the healthy remote's new branch is fetched and one warning is recorded. Needs: git | net no | wsl no | user cfg no.
- [ ] 16-094 `read_local_changes_count_tracks_edits_untracked_and_staged_without_locking` (git_sync.rs:713-739): a clean repo gives 0 files and no conflicts. A file both staged and unstaged counts once, plus one untracked file, for a total of 2. Needs: git | net no | wsl no | user cfg no.

### integration/remote_and_upstream_ops.rs
- [ ] 16-095 `pull_merge_and_rebase_strategies_handle_diverged_history_and_conflicts` (remote_and_upstream_ops.rs:111-194): a Merge pull of diverged, non-conflicting branches creates a two-parent merge that includes the peer tip. A Rebase pull replays the local commit on the peer tip and keeps a dirty file (autostash). A conflicting Merge returns `PulledWithConflict(Merge)` with a merge state that `abort_merge` clears. The same holds for a conflicting Rebase with `abort_rebase`. Needs: git | net no (local bare origin) | wsl no | user cfg yes.
- [ ] 16-096 `push_force_with_lease_and_push_up_to_commit` (remote_and_upstream_ops.rs:196-276): a normal push is refused after an amend. `force_with_lease` succeeds when the lease matches the tracking ref, and is refused after the peer advances the remote without a fetch. `up_to_oid` pushes only the ancestor, and local HEAD stays on the later commit. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-097 `set_and_unset_branch_upstream_and_list_remote_branches` (remote_and_upstream_ops.rs:278-331): `list_remote_branches` includes `origin/main` and `origin/release` and excludes `origin/HEAD`. `set_branch_upstream` sets `refs/remotes/origin/release`, and `None` unsets it. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-098 `read_branches_reports_ahead_behind_and_gone` (remote_and_upstream_ops.rs:333-384): `dev` is behind 2 and ahead 0. `main` is ahead 1 and behind 0. A branch whose remote branch was deleted and pruned is flagged `upstream_gone`. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-099 `pull_non_current_branch_fast_forwards_without_touching_worktree` (remote_and_upstream_ops.rs:386-438): pulling `dev` while on `feature` with a dirty file fast-forwards `refs/heads/dev` and the tracking ref. HEAD stays on `feature` and the dirty file is kept. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-100 `pull_non_current_branch_rejects_diverged_non_ff_and_occupied_worktree` (remote_and_upstream_ops.rs:440-490): for a diverged, non-current branch, Merge is refused with `Only fast-forward updates`, and FastForwardOnly is refused with `has diverged`. A branch checked out in a linked worktree is refused with a message containing `worktree` and `checked out`. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-101 `push_non_current_branch_succeeds_without_checkout` (remote_and_upstream_ops.rs:492-518): `preview_push_branch` for `dev` lists one outgoing commit. Pushing succeeds, the remote `dev` moves, and HEAD stays on `feature`. Needs: git | net no | wsl no | user cfg yes.

### integration/repo_admin_ops.rs
- [ ] 16-102 `init_clone_and_remotes_crud_work_end_to_end` (repo_admin_ops.rs:39-123): `init_repository` makes `main`. Remote add, list, fetch and push URL change, push URL reset, push of `main`, add and remove of a second remote, and clone into a new folder all work and leave `README.md` and `main`. Needs: git | net no (local bare) | wsl no | user cfg yes.
- [ ] 16-103 `linked_worktree_add_lock_unlock_remove_and_prune` (repo_admin_ops.rs:125-186): adding a linked worktree on a new branch shows two entries, the second with that branch. Lock stores its reason, and removing the main worktree is refused. Unlock clears it, and removing the linked worktree deletes its folder. A worktree whose folder was deleted by hand is `prunable`, and `prune_worktrees` removes it. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-104 `fast_linked_worktree_count_and_state_stamp_detect_external_changes` (repo_admin_ops.rs:188-231): `read_sync_with_common` reports 0 linked worktrees and a state stamp. Adding a worktree outside the app invalidates the stamp, and the count becomes 1. Removing it invalidates the stamp again and the count returns to 0. The comment at l.217 mentions zero subprocesses, but the test does not check that. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-105 `read_worktree_metrics_reports_dirty_counts_and_ahead_behind_and_honors_cancel` (repo_admin_ops.rs:233-287): the clean main worktree shows 0 changed files and no ahead/behind. A linked worktree with one dirty file, two commits ahead and one behind main shows 1 file and `(2, 1)`. A cancel closure that returns true yields an empty map. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-106 `remove_worktree_with_branch_handles_merged_and_unmerged_branches` (repo_admin_ops.rs:289-379): a merged branch is deleted with its worktree (`branch_deleted`, no warning). An unmerged branch is kept without force and returns a warning, while its folder is still removed. Force delete (`-D`) removes the unmerged branch too. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-107 `worktree_sync_fast_forward_and_autostash_preserve_local_changes` (repo_admin_ops.rs:381-446): with main 2 commits ahead and a dirty linked worktree, the preview shows behind 2, ahead 0, one changed file and FastForward recommended. Executing with autostash keeps the dirty content and brings in the new files. Afterwards metrics show `(0, 0)` and no in-progress op. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-108 `worktree_sync_diverged_rebase_merge_and_remote_alternate_base` (repo_admin_ops.rs:448-583): with no upstream the recommendation is Rebase, and `origin/main` is offered as a remote alternate base. Switching to that base offers local `main` back. After the worktree branch is pushed with an upstream, the recommendation becomes Merge. A Rebase brings in both sides, and metrics show ahead 1, behind 0. Needs: git | net no (local bare origin) | wsl no | user cfg yes.
- [ ] 16-109 `worktree_sync_conflicts_and_autostash_conflict_isolated_from_main` (repo_admin_ops.rs:585-735): a Rebase conflict stays in the linked worktree. `detect_in_progress_op` returns Rebase for it and None for main, and metrics show `has_conflicts`. `abort_rebase` restores the file. A Merge conflict is detected and aborted the same way. FastForward with autostash on a dirty conflicting file returns `AutostashConflict`, and the worktree reports conflicts. Needs: git | net no | wsl no | user cfg yes.

### integration/worktree_workspace.rs
- [ ] 16-110 `seamless_linked_worktree_switch_commit_and_fallback_without_polluting_board` (worktree_workspace.rs:122-260): an external linked worktree shows in the worktree list and the owner's `linked_worktree_count` is 1, but the repo list still has one row. Selecting it makes it the active target (branch `ai/feat-1`). A file is staged and committed there; main HEAD is unchanged. Removing the active worktree with branch force-delete returns the active target to main and deletes the branch. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-111 `shelf_operations_work_inside_combined_stash_panel` (worktree_workspace.rs:262-344): in the Stash panel, a shelve of `README.md` reverts it in the worktree. Selecting the entry and file loads a diff containing the change. Unshelving with `keep_entry=false` restores the file and empties the list. Needs: git | net no | wsl no | user cfg yes.
- [ ] 16-112 `workspace_sync_linked_worktree_triggers_conflict_attention_and_abort_recovers` (worktree_workspace.rs:346-476): through the workspace, a Rebase sync from a linked worktree raises conflict attention for that worktree. Main keeps its file, and metrics show an in-progress Rebase with conflicts. Aborting from the workspace clears the state and restores the worktree file. Needs: git | net no | wsl no | user cfg yes.

### Behaviours that look untested (from reading this slice and grepping it)

- Rebase todo actions `Edit`, `Fixup`, `Exec` and `Break`: not used in any test here (only `Pick`, `Reword`, `Squash`, `Drop` appear; rebase_ops.rs:131-143, 256-264).
- Interactive rebase `abort`: not tested. Only `continue` and `skip` after a conflict are covered (rebase_ops.rs:166-239 uses standard rebase for abort).
- Cherry-pick `skip`: no test. Only `continue_pick` and `abort_pick` appear (cherry_pick_ops.rs:216, 371).
- Batch cherry-pick and batch revert: only the success path (browsing.rs:459-515). No conflict inside a batch.
- Merge `--ff-only` success: only the refusal is tested (history_and_merge_ops.rs:307). Octopus merges: none.
- Writes and deletes through a symlink or junction on Unix: none. `create_file` and `delete_entry` through a junction are tested only on Windows (windows.rs:266-268). Listing through a symlink is tested (browsing.rs:218-243).
- Rename of a project entry (`rename_entry`): not in this slice.
- Commit and merge hooks, `--no-verify`, GPG-signed commits: none (every test sets `commit.gpgSign=false`).
- Submodules, Git LFS, sparse checkout, reflog, bisect, fsmonitor, `index.lock` contention: none in this slice (grep of the manifest files).
- Shallow repos: only the error on a missing parent (browsing.rs:456). No unshallow fetch.
- Proxies: SOCKS proxies are not exercised (only a label string in i18n.rs:73). Credential redaction is tested for clone (proxy_flow.rs:164-166) and for inspect (proxy_flow.rs:406-416), not for fetch or push error text. No proxy timeout test.
- Timeouts and kill: no test of a hung git child, no output cap on git output (the 512 KiB preview cap is only a string in locale.rs:54), no kill-on-cancel. Cancellation is tested only for `read_remote_tags` (branches_panel_ops.rs:279) and `read_worktree_metrics` (repo_admin_ops.rs:285).
- Two operations on one repo at once, and stale previews after an external write (only reset and cherry-pick are covered: history_and_merge_ops.rs:155-175, cherry_pick_workspace.rs:290-325).
- UNC network repos (`\\server\share`), except the missing WSL distro (windows.rs:17-44). Long-path rename and delete: not tested.
- Non-UTF-8 ref names: only on Unix (git_sync.rs:492-561).
- Read-only files and permission-denied writes: none in this slice.

## 4. UI

This slice has no UI of its own. The three `Harness` types (cherry_pick_workspace.rs:15-104, worktree_workspace.rs:21-90) and `wait_workspace` (history_and_merge_ops.rs:388-408) drive the `Workspace` state machine through `Action` values and poll fields that the UI reads. Those fields are: `selected`, `history_loading`, `message`, `daily.error`, `daily.changes`, `cherry_pick.status`, `cherry_pick.preview`, `repo_ops.merge_status`, `repo_ops.rebase_status`, `repo_ops.worktree_metrics`, `repo_ops.conflict_attention_seq`, `shelves.snapshot`, `shelves.diff`, `active_linked`, `ready`. There are no views, dialogs, menus, sizes or tooltips to port from these tests. Their checks on localized labels live in locale.rs:12-155 and i18n.rs:202-239.

## 5. Child processes and network

All child processes below are spawned with `std::process::Command` and use `.output()` or `.status()`. None has a timeout, cancellation or output cap in the test code.

| Where | Program and arguments | Note |
|---|---|---|
| browsing.rs:12-30 | `git -c protocol.file.allow=always clone --quiet --no-tags --single-branch --branch <b> <bundle> <dir>` | Global config isolated with `GIT_CONFIG_GLOBAL` (browsing.rs:13) |
| git_sync.rs:61-77 | `git -c init.templateDir= -C <dir> ...` with every `GIT_*` env removed | Best isolated helper in the slice |
| sync_recovery.rs:66-86 | same pattern as git_sync.rs | `GIT_CONFIG_GLOBAL` set to a file in the fixture dir |
| windows.rs:197-201, 219-227 | `git -c core.longpaths=true ...` | Long paths; no timeout |
| windows.rs:253-255 | `cmd.exe /d /c mklink /j linked ..\external` | Junction creation, no admin needed |
| wsl_live.rs:16-22 | `wsl.exe -d <distro> --cd / --exec git -C <wsl path> ...`, `WSLENV` removed | `#[ignore]`d; needs `GITHALO_TEST_WSL_DISTRO` |
| git_sync.rs:583-598 | re-runs the test binary (`--exact`) with `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE`, `GIT_OBJECT_DIRECTORY`, `GIT_CONFIG_COUNT=1` set to a foreign repo | Tests that library reads ignore inherited env |
| proxy_flow.rs:203-208 | a shell wrapper `#!/bin/sh` that runs `git` with a custom global config | Unix only |
| proxy_flow.rs:124-136, 255-258, 330-355 | `git -C <repo> config --local http.proxy / remote.origin.proxy ...` | Test URLs with credentials; values are fake |

Network: no external host is contacted. `MockHttpListener` binds `127.0.0.1:0` (proxy_flow.rs:49), reads with a 500 ms timeout (proxy_flow.rs:62) and answers `502 Bad Gateway` (proxy_flow.rs:83). The SSH remote `git@github.com:chobitsX/githalo.git` (proxy_flow.rs:425) is only written to config and inspected; the test does not fetch it (unverified that no connection is made, since the library code was not read).

Untrusted-input guards the tests check: `..` and absolute outside paths are refused (browsing.rs:122-123, 214-215); `.GIT` and a path through a junction are refused (windows.rs:266-267); a junction is not expanded by nested-repo scan (windows.rs:264); a symlink is not listed as a directory (browsing.rs:239); credentials are removed from clone errors (proxy_flow.rs:164-166) and from proxy info (proxy_flow.rs:406-416); a missing or wrong per-repo Git override fails instead of falling back to PATH (windows.rs:128-139).

## 6. State, threads, caches and files on disk

- Temp dirs: every test uses `tempfile` and keeps the `TempDir` alive for its whole body. Drop removes them. The WSL live test writes into `\\wsl.localhost\<distro>\tmp` (wsl_live.rs:36-39) and relies on the same drop.
- SQLite: each `Workspace` test opens its own `workspace.sqlite3` in its temp dir (cherry_pick_workspace.rs:24, sync_recovery.rs:42, windows.rs:48, history_and_merge_ops.rs:420, worktree_workspace.rs:30). Registry is opened directly in locale.rs:32 and windows.rs:50.
- Background work: `Workspace::new` returns an `async_channel` receiver of `Update` values; the tests drain it (cherry_pick_workspace.rs:98-103). Whether it spawns threads was not read.
- Process-global state (may race between parallel tests in one binary):
  - Language: `apply_preference` in locale.rs:61. This is why locale.rs is its own binary (locale.rs:1-2).
  - Git executable override by repo path: `set_test_repo_override` (windows.rs:109, 128, 149; proxy_flow.rs:177, 210). `OverrideGuard` clears only the parent (windows.rs:106-111, 124).
  - Proxy override by repo path: `set_test_repo_proxy` (proxy_flow.rs:34, 263-264, 342). `ProxyGuard` clears them on drop (proxy_flow.rs:31-37).
- Mock HTTP servers: a thread per listener, joined on drop (proxy_flow.rs:113-121). Each request is read into a 2048-byte buffer (proxy_flow.rs:63); only the first line is kept.
- Fixtures on disk: `src/git/fixtures/sync.bundle` (23,432 bytes) plus `README.md` and `SCAP-LICENSE.txt` in the same folder (sync_recovery.rs:15, git_sync.rs:19, browsing.rs:10).
- Sizes: one test writes a 336 KB conflicted file (conflict_rollback_amend.rs:390). The 512 KiB diff cap is not exercised with real git (locale.rs:54).
- Deadlines: 5 s for directory rename (sync_recovery.rs:109), 10 s for workspace waits (sync_recovery.rs:93), 15 s (cherry_pick_workspace.rs:72, worktree_workspace.rs:74, history_and_merge_ops.rs:394), 20 s for mixed WSL and native status (windows.rs:55). Poll sleeps are 2 ms, 5 ms or 10 ms.

## 7. Suspicions (unverified: read from the test code, not run)

- history_and_merge_ops.rs:403: `rx.recv_blocking().unwrap()` has no timeout. The 15 s deadline in `wait_workspace` (l.394) is checked only between messages. If the worker sends nothing, the test blocks forever instead of failing.
- cherry_pick_workspace.rs:102: `drain` asserts that the update channel is empty at the end of `wait`. A background update that arrives late makes the test fail intermittently.
- sync_recovery.rs:199-203: `fs::rename(&fixture.remote, ...)` has no sharing-violation retry, unlike `rename_fixture_dir` (l.108-124). The same applies to git_sync.rs:248 (`fs::rename(nested.join(".git"), ...)`) and history_and_merge_ops.rs:166-167 (directory renames with possibly open handles on Windows).
- windows.rs:211-243: the test accepts either a successful `git init` or a `repository path` error, so it cannot fail for a wrong limit. It only checks that `discover` matches the canonical root when `init` works.
- windows.rs:17-44: the test expects an unregistered `\\wsl.localhost` distro to fail without blocking. Its own comment (l.31-32) warns that a filesystem probe can start the interactive WSL installer. The test does not prove that no installer starts.
- proxy_flow.rs:62-83: a 500 ms read timeout on the mock proxy can race a slow git client, so the "request recorded" assertion (proxy_flow.rs:153-158) could be flaky.
- branches_panel_ops.rs:11-18 and diff_block_apply.rs:21-26: these helpers do not strip inherited `GIT_DIR`, `GIT_INDEX_FILE` and similar variables. diff_block_apply.rs:21-26 also does not set `GIT_CONFIG_NOSYSTEM`. A test run under a git hook could be retargeted. The other helpers in the slice do strip these variables.
- cherry_pick_ops.rs:129-137: the `git clone` status is not checked. A failed clone surfaces later as a confusing error.
- diff_block_apply.rs:37-40 (`setup_repo`): no `core.autocrlf=false`, unlike the other files. On a machine with `autocrlf=true` in global config, byte comparisons can differ.
- conflict_rollback_amend.rs:390-408: the 336 KB fixture is slow to build and asserts with `show :large.txt` against `ours.trim_end()`. The trim hides a trailing-newline difference.
- repo_admin_ops.rs:217 comment says the linked-worktree count is read with zero subprocesses. The test does not check that no process was spawned. It only asserts the count goes 0, 1, 0.
- Tests with `#[ignore]` (wsl_live.rs:32) never run in default CI. Their only coverage is manual.

## 8. Unclear

- `shelf::shelve_files` fourth argument (a bool): the test uses `false` to refuse an unborn mixed index and worktree and `true` to copy (shelf_ops.rs:186, 192). Its name is not in this slice.
- Closure meaning in `read_remote_tags` (branches_panel_ops.rs:261, 275, 279, 298), `read_directory` and `read_file` (browsing.rs:142, 162), `read_worktree_metrics` (repo_admin_ops.rs:274, 285). The tests use `|| true` and `|| false` in different ways; the meaning is inferred from assertions, not from the source.
- Whether library git calls (for example `read_sync`, `read_branches`, `history::recent`) read the user's `~/.gitconfig`. The tests do not set `GIT_CONFIG_GLOBAL` for those calls. The git runner in `githalo::git` was not in this slice.
- Whether `git::discover` on a missing path spawns git (locale.rs:84). If it does, locale.rs needs git.
- Whether `wsl.exe` must exist for windows.rs:11-44 to pass. The comment says neither WSL nor Linux is needed, but the code path runs the WSL launcher.
- The contents of `src/git/fixtures/sync.bundle` (the object ids `BASE`, `LOCAL`, `UPSTREAM` in git_sync.rs:16-18 and sync_recovery.rs:13-14 are assumed to exist in it). Not checked, since running git on the bundle is outside this slice's rules.
- `build/locales.rs` (used by i18n.rs:12-13 through `#[path]`): only the names `load`, `validate`, `compile`, `parse`, `BASE` are seen. Their behaviour is inferred from i18n.rs:202-263.
- `Workspace::new` threads and their shutdown (every test that uses it).
- `RebaseOutcome::Stopped { status }` `progress()` value `(1, 2)` (rebase_ops.rs:187): the unit of the pair is inferred.
- `git_sync.rs:16-18`, `sync_recovery.rs:13-14`, `browsing.rs`: the bundle may contain refs named `base`, `local`, `upstream` and `feature/...`. Their exact list is not read.
- Whether tests are expected to run in parallel within this binary and whether they share `tempfile` roots (none found, but global overrides in windows.rs and proxy_flow.rs use real paths).

## 9. Coverage

Manifest: `C:/Users/v3dqn/AppData/Local/Temp/claude/s/892955240938/scratchpad/halo/16-tests-b.txt` (22 entries). Paths are relative to `C:/Users/v3dqn/Work/0901/githalo/`. Every line was read to its end.

| File | Lines | Last line read |
|---|---|---|
| client/tests/i18n.rs | 263 | 263 |
| client/tests/locale.rs | 155 | 155 |
| client/tests/integration/main.rs | 33 | 33 |
| client/tests/integration/branches_panel_ops.rs | 306 | 306 |
| client/tests/integration/browsing.rs | 673 | 673 |
| client/tests/integration/cherry_pick_ops.rs | 460 | 460 |
| client/tests/integration/cherry_pick_workspace.rs | 370 | 370 |
| client/tests/integration/commit_change_actions.rs | 429 | 429 |
| client/tests/integration/conflict_rollback_amend.rs | 409 | 409 |
| client/tests/integration/diff_block_apply.rs | 240 | 240 |
| client/tests/integration/git_sync.rs | 739 | 739 |
| client/tests/integration/history_advanced.rs | 94 | 94 |
| client/tests/integration/history_and_merge_ops.rs | 554 | 554 |
| client/tests/integration/proxy_flow.rs | 431 | 431 |
| client/tests/integration/rebase_ops.rs | 284 | 284 |
| client/tests/integration/remote_and_upstream_ops.rs | 518 | 518 |
| client/tests/integration/repo_admin_ops.rs | 735 | 735 |
| client/tests/integration/shelf_ops.rs | 200 | 200 |
| client/tests/integration/sync_recovery.rs | 282 | 282 |
| client/tests/integration/windows.rs | 271 | 271 |
| client/tests/integration/worktree_workspace.rs | 476 | 476 |
| client/tests/integration/wsl_live.rs | 108 | 108 |

Total manifest lines: 8,030. Every file is fully read. Test count in this slice: 16-001 to 16-112 (112 tests).

Not in this manifest, but compiled into the same binary by `main.rs:4-27` and not read by this slice (owned by another slice): `branch_ops.rs` (868 lines), `daily_workspace.rs` (940), `staging_ops.rs` (1,733), `stash_content.rs` (347), `stash_ops.rs` (861), `stash_workspace.rs` (769), `workspace_flow.rs` (3,893). Together 9,411 lines. The "untested" list above may be wrong for behaviours these files cover (for example stash, staging and daily workspace).

