# 11 - Workspace (UI-free state layer)

Slice: `client/src/workspace.rs` and `client/src/workspace/*.rs` (14 files, 13,784 lines).
Paths are relative to `C:/Users/v3dqn/Work/0901/githalo`.

Status: IN PROGRESS. Sections are appended as each file is fully read.

## 1. What this slice does

The workspace is the desktop-independent application model. The UI never runs Git or
touches SQLite itself. It calls `Workspace::dispatch(Action)` (a command) and later
calls `Workspace::apply(Update)` or `apply_to_view(Update)` with results that worker
threads send back over an async channel (events). Slow work runs on named thread pools;
every result carries a request id or target, and stale results are dropped.

```mermaid
flowchart LR
  UI[Desktop UI] -- "dispatch(Action)" --> WS[Workspace state]
  WS -- "runtime.store / pool.execute" --> POOLS[Thread pools: status, dirty, detail, prefetch, fetch, branch_counts, auto_fetch, write, file_io, scan]
  WS -- "store_handle().run" --> REG[(Registry thread: single SQLite connection)]
  POOLS -- "Update(Event)" --> CH[[async_channel]]
  REG -- "Update(Event)" --> CH
  CH -- "apply / apply_to_view" --> WS
  WS -- "read fields (pub)" --> UI
```

Parts:
- `workspace.rs`: `Workspace` struct, `Action` (commands), `Event` (results), `Update`, dispatch and apply, board/catalog state, nested repo scans, container import.
- `workspace/runtime.rs`: thread pools and the single registry (SQLite) worker.
- `workspace/refresh.rs`: ref-probe based change detection.
- `workspace/status.rs`: per-repo status, fetch, auto-fetch, batch fetch.
- `workspace/browse_cache.rs`: history, commit details, diff caches.
- `workspace/details.rs`: commit and project file tree details, file editor loads.
- `workspace/daily.rs`: Commit panel (working changes, staging, commit, diff).
- `workspace/stashes.rs`, `workspace/shelves.rs`, `workspace/cherry_pick.rs`, `workspace/repo_ops.rs`: panel-specific state and operations.
- `workspace/ignored.rs`: ignored-file batches for the project tree.
- `workspace/file_search.rs`: file search over the project.
- `workspace/indicators.rs`: tab badge counts.

## 2. Files

### 2.1 `client/src/workspace.rs` (2,301 lines, read 1-2301)

Purpose: root of the state layer. Declares submodules (lines 2-13), owns the `Workspace` struct, the command enum `Action`, the result enum `Event`, and the catalog/board logic.

Main types and functions:
- `const BACKGROUND_DIRTY_MAX_IN_FLIGHT = 2`, `BACKGROUND_DIRTY_REFRESH_COOLDOWN = 15s` (27-28).
- `struct AutoFetchConfig { interval, scope }`, default Off / ActiveRepo (59-73).
- `enum Panel { Repositories, ProjectFiles, Commit, Worktrees, Stash }` (75-82).
- `struct ActiveLinkedWorktree` - a linked worktree opened for viewing without registering it in SQLite (85-97).
- `struct GroupView`, `NestedChildrenView`, `RemovalImpact`, `ContainerDiscovery`, `NestedAdoptMode` (100-140).
- `struct OpenProjectFile` - an open editor tab: path, preview flag, loading, content, error, revision, version, gutter diff, inline blame (143-158).
- `struct ProjectTabs` - lightweight per-checkout tab metadata (163-169).
- `enum Action` - every command the UI can send (172-302). Listed in section 4.
- `Action::cancels_commit_location` - which commands cancel a pending commit lookup (307-322).
- `struct Update(Event)`, `Update::is_decoration` - display-only results that need repaint only (326-350).
- `enum Event` - internal results from workers and the registry (352-467).
- `enum ProjectFileMutation` (469-474).
- `struct Workspace` - all public and private state (476-586).
- `fn database_path()` - `GITHALO_DB`, else `GIT_CLIENT_DB`, else `<local data>/githalo/workspace.sqlite3` (588-598).
- `fn format_fetch_time(SystemTime)` - local time "YYYY-MM-DD HH:MM" (600-604).
- `Workspace::new(db_path) -> (Self, Receiver<Update>)` - starts the runtime (607-720). Headless default: auto-fetch Off (see 67-70).
- `prefer_initial_tabs(ids)` - stores startup tabs until the registry board arrives (724-728).
- `is_background_dirty_scanning()` (730-732).
- `repo(id)`, `repo_index`, `repo_mut` - binary search on sorted `repos` (734-736, 887-896).
- `removal_impact_for_repo(id, remove_nested)` and `removal_impact_for_group(group)` - preview of what a removal deletes (740-827). Group removal protects nested children whose parent stays.
- `custom_group_members`, `nested_adjacency`, `expand_exclusive_nested` (829-885). A nested child is deleted only if no other parent references it.
- `owner_target`, `active_target`, `active_branch`, `active_sync_counts`, `active_upstream` - select the linked worktree when it belongs to the selected repo, else the repo row (898-964).
- `visible_worktree_ids()` - selected repo plus members of expanded groups and expanded nested children (972-991).
- `refresh_active_view()` - for `Action::RefreshActive`: probes refs, tree or project status, working changes, then status for visible repos. Collapsed repos are marked stale and queued for a background dirty sweep, at most once per 15 s (993-1041).
- `mutate(op)`, `edit_catalog(op)` - run a registry write and reply with a board (1048-1064).
- `add_repository(path, group, note)` - `git::discover` on the status pool, then registers (1066-1084).
- `repository_note(id)`, `save_repository_note(target, note)` - note text, saved in registry order (1086-1110).
- `dispatch(action)` - the command switch (1112-1705).
- `status_update_target(update)` - which repo row a result refers to (1709-1731).
- `apply_to_view(update) -> bool` - applies a result and says if the visible view changed (1734-1757). Cache-only results return false.
- `apply(update)` - applies every result, dropping results whose request id is no longer current (1759-1923).
- `apply_board(board, reload)` - rebuilds repo rows, groups, nested views, discovery banners, selection; starts status and dirty checks (1925-2158).
- `start_nested_scan(target, manual)` - nested repo scan on the scan pool (2160-2186).
- `apply_nested_scan`, `apply_container_scan` (2188-2251).
- `fn discover_unique_roots(paths)` - resolves roots, deduplicates; serial for 8 or fewer, else scoped threads, 2 to 6 workers (2256-2301).

Who calls them: `Workspace::dispatch` and `apply` are called from the desktop shell (grep `\.dispatch(` and `\.apply_to_view(` under `client/src` outside this folder; not verified in this slice, see section 8).

Notes on dispatch details (all in `workspace.rs`):
- Each dispatch first cancels a pending commit lookup if the action is one of the listed commit/file/panel actions (1113-1115).
- `Action::RemoveRepo`, `RepairRepo`, `RemoveRepoWithNested`, `DeleteGroupWithRepos`, `ClearGroup` refuse while a write runs on an affected repo, setting `message` (1299-1314, 1404-1407, 1427-1432).
- `Action::AddRepos` with no Git root but a folder: runs a nested scan of that folder as a container and shows a "scanning" notice (1318-1376). With no Git roots at all: sets an error via the registry (1380).
- `Action::ShowPanel` switches panels, cancels review, cherry-pick and repo-op previews, suspends stash and shelf reads, and loads the target panel's data (1139-1172).
- `Action::SetBranchFilter` resets `history_limit` and reloads history (1458-1465).
- `Action::SetDiffIgnoreWhitespace` updates three diff flags (workspace, daily, stashes) and reopens the current diff (1495-1530).
- `Action::ScanUnscannedDirty` queues background dirty checks for all non-selected repos with unscanned dirty state (1694-1702).

Suspicions and notes are collected in section 7.

### 2.2 `client/src/workspace/runtime.rs` (282 lines, read 1-282)

Purpose: thread pools and the single SQLite registry worker. Everything else sends work here.

- `struct LatestRead` - replaceable read token. `start()` returns a closure that reports whether the read is still current; `cancel()` drops the token (18-37).
- `type Job`, `type StoreJob` - boxed closures (39-40).
- `struct Pool { jobs, events }` (42-46).
  - `Pool::new(name, threads, events)` spawns named detached threads `githalo-<name>-<i>` that loop on an unbounded queue (48-63).
  - `run(f)` - runs `f` on the pool and sends its `Event` as an `Update` (64-69).
  - `read_latest(latest, request, read)` - skips the read if a newer request exists, both before and after the read (72-88).
  - `execute(job)` - enqueue with `try_send` on an unbounded channel; the job is skipped if the event channel is closed (90-97).
- `struct Runtime` - nine pools plus the registry queue (100-121).
- `struct StoreHandle` - cloneable handle to the registry queue (123-127).
  - `run(op)` - enqueue a registry write; on failure sends `Event::Error` (129-139).
  - `query(op)` - blocking query that waits on a sync channel for the registry thread (143-156).
- `Runtime::new(path)` - opens the registry on thread `githalo-registry`. It creates the parent folder, opens `Registry::open`, and sends the first board. Open failure sends `Event::Error` and stops (159-233). Pool sizes come from CPU count (206-212, table in section 6).
- `events_sender`, `store_handle`, `store` (234-250).
- Test `replaced_reads_skip_queued_work_and_drop_in_flight_results_before_ui_delivery` (253-281).

Notes: `Pool::run` and `Pool::execute` never block the caller. A pool job that calls `run` on another pool only enqueues (this matters for `AddRepos`, see 1353).

### 2.3 `client/src/workspace/refresh.rs` (215 lines, read 1-215)

Purpose: cheap change detection for read-only refreshes. It reads `.git` file stamps (mtime and size), not Git.

- `struct RefStamp { files: BTreeMap<PathBuf,(SystemTime,u64)>, head: Vec<u8> }` (6-10).
- `RefStamp::read(root)` - returns None on WSL paths (cfg windows, line 16) (15-21).
- `RefStamp::read_local(root, elapsed)` - the real reader (24-96). Returns None (use Git instead) when: `.git` is not a plain directory; `commondir`, `worktrees`, `reftable`, `MERGE_HEAD`, `REVERT_HEAD`, `CHERRY_PICK_HEAD`, `rebase-apply`, `rebase-merge`, `sequencer` or `BISECT_START` exists (29-44); `HEAD` is larger than 4096 bytes (46-48); a stamped file is a symlink (64-66); more than 512 directory entries are read (77-80); the walk exceeds 12 ms (78); an entry is neither file nor dir (88). Stamped files: `HEAD`, `config`, `config.worktree`, `packed-refs`, `shallow`, `logs/refs/stash`, `githalo-shelf`, `info/grafts`, and all loose files under `refs/` (51-70, 70-91).
- `struct RefreshState { previous, checked, request, running, repeat }` (99-106).
- `Workspace::probe_refresh(initial)` - runs `RefStamp::read` on the status pool. If a probe is already running, it sets `repeat` and returns (108-123).
- `Workspace::finish_refresh_probe(id, initial, stamp)` - ignores stale ids. A stamp equal to the previous one, checked within 30 s, is "fresh". When not fresh, it reloads: branch counts (non-initial only), history, branches, cherry-pick and repo-op state, stashes and shelves, worktrees, linked status. Fresh results skip most of these unless the panel or cache needs them (125-174).

Who calls: `refresh_active_view` (workspace.rs 995) and the Stash/Worktrees panel paths. Tests at 177-215.

### 2.4 `client/src/workspace/indicators.rs` (163 lines, read 1-163)

Purpose: display-only facts for the repository toolbar (tab badges). Never a write-capable snapshot.

- `struct TabIndicators` - public read model: changes count, staged/unstaged split, stash count, shelf count, worktree total, linked count, prunable count (6-15).
- `WorktreeCounts`, `LastRead` - last known counts, plus cherry-pick and other operation "blocked" hints (17-33).
- `IndicatorCache { recent: Recent<WorktreeTarget, LastRead, 128>, key, current }` (35-40).
- `IndicatorCache::activate(key)` - swap the current tab's counts with the recent LRU (up to 128 tabs). Linked checkouts keep only the worktree total of their owner (42-67).
- `Workspace::tab_indicators()` - pub. Uses live changes if the snapshot is for this target, else the cached count while loading, else nothing (73-116).
- `Workspace::operation_was_blocked()` - pub. Paint hint only (120-123).
- Test at 126-163.

Who calls: UI toolbar (not in this slice; see section 8).

### 2.5 `client/src/workspace/browse_cache.rs` (293 lines, read 1-293)

Purpose: bounded in-memory snapshots for history, commit details, refs, diffs and working-copy displays. Memory only, never disk.

- `type CommitIndex = HashMap<String, usize>` (6).
- `struct Page { commits, index, selected, cacheable }` (8-14). `Page::new` builds the index on the history worker; `cacheable` only when 1000 commits or fewer and about 1 MiB or less (18-51).
- `struct Details { files, bodies, parents, contiguous, cacheable }` (54-61). `From<CommitChangesBundle>` computes `cacheable`: at most 8 parent groups and 256 KiB of estimated bytes (63-90).
- `struct Recent<K,V,N>` - LRU list with fixed size N. `take`, `get` (promote), `put` (evict back) (92-120).
- `DetailKey { target, oid, parents }` and `PatchKey { target, revisions, parent, file, options }` (122-137).
- `PatchCache(Recent<PatchKey, Arc<str>, 24>)` - stores only diffs up to 256 KiB and up to 32 revisions (139-151).
- `struct BrowseCache` - all of the above plus `pages` (8 entries), `working` (6), `details` (64), `refs` (64), `wanted`, `locating`, `explicit_empty`, `pending_patch`, `prefetching`, `restored_tip` (153-169).
  - `page`, `store_page` (172-182), `remember_selection` (184-198), `details`, `store_details` (200-208), `refs`, `store_refs` (210-218; at most 256 refs and 32 KiB of names), `invalidate_refs` (220-222).
  - `retain_targets(repos)` drops entries whose repo is gone or whose `path_revision` changed (224-236).
- Tests at 239-293.

Who calls: `Workspace` history, changes and patch paths in `details.rs`, `daily.rs`, `stashes.rs`, and `apply()` in workspace.rs (1838-1857).

### 2.6 `client/src/workspace/file_search.rs` (266 lines, read 1-266)

Purpose: file name search across the active project folder, with optional ignored files.

- `enum SearchUpdate { Index(tag, ignored, Result<Arc<FileIndex>>), Matches(tag, Result<(Arc<SearchResults>, usize)>) }` (8-11).
- `struct FileSearch` (13-30) with public read methods: `cursor`, `select(index)` (only when results are ready), `query`, `includes_ignored`, `has_index`, `results`, `ready`, `busy`, `error`, `searching_ignored` (32-76).
- `Workspace::set_file_search(text, include_ignored)` - pub. Empty text or wrong panel clears results and keeps only `base` index (82-91). Otherwise, if the query is unchanged, it returns; else it cancels the old match, and when ignored is switched off it cancels the ignored listing (92-117).
- `refresh_file_search()` - keeps the query and selection while the new index loads (119-132).
- `run_file_search()` - starts index listing on the prefetch pool (`FileIndex::read(root, ignored, current)`, 151-160) and match work on the detail pool (`base.matches(extra, query, current)`, 177-192). Both use `LatestRead` cancellation tokens.
- `apply_file_search(update)` - accepts only results whose tag still matches (195-233).
- Test at 236-266.

### 2.7 `client/src/workspace/ignored.rs` (356 lines, read 1-356)

Purpose: ignore and untracked decorations for the project file tree and editor tabs. Display only.

- `const MAX_CACHE = 4096` (9). Cache is FIFO (`fifo`) and evicts the oldest entry when full (53-66).
- `enum PathMark { Ignored, CanInherit, Plain }` (11-18). `CanInherit` means a file may take an untracked directory summary.
- `struct IgnoreCache` - entries map, FIFO, `tracked` (from `project_files::ignored::query`), viewport indices, `visible` range Cell, `LatestRead`, `busy`, `failed` (20-32).
  - `refresh()` - cancels the read, clears `tracked`, and if the last batch failed clears all entries (41-51).
- `struct Batch { paths, marks, tracked }` (34-38).
- `can_inherit(root, path, current)` - stats `<ancestor>/.git` up to `MAX_BATCH` levels, stopping on any file found, on cancel, or on a non-NotFound error (71-88).
- `Workspace::path_mark`, `file_status`, `project_file_status`, `project_file_decoration`, `project_path_ignored`, `needs_project_ignore`, `remember_project_viewport` - read helpers for the tree and editor (91-148).
- `refresh_project_ignores()` - cancels, then re-requests the last viewport and the active file (150-160).
- `request_project_ignores(indices)` - pub. Builds a batch from viewport rows plus the active editor file, at most `MAX_BATCH` paths, and runs `project_files::ignored::query` on the prefetch pool. Only one batch in flight (163-241).
- `apply_project_ignores(tag, batch)` - ignores stale tags. A null `marks` (query failed or truncated) sets `failed` until the next refresh (243-261).
- Tests at 264-356.

Notes: `MAX_BATCH` and `MAX_PATH` are defined in `project_files::ignored` (outside this slice). The untracked-directory logic is at 97-115 and says Git collapses fully untracked dirs to `dir/`.

### 2.8 `client/src/workspace/shelves.rs` (310 lines, read 1-310)

Purpose: shelves (saved partial changes in the `githalo-shelf` area), listing, diff preview, shelve, unshelve and delete. Backend is `crate::shelf` (outside slice).

- `enum ShelfAction` (14-47): `Reload`, `SelectEntry{snapshot, entry}`, `SelectFile{entry, file}`, `CloseDiff`, `Shelve{target, name, paths, keep_local}`, `UnshelveFiles{snapshot, entry, paths, keep_entry}`, `Unshelve{snapshot, entry, keep_entry}`, `Delete{snapshot, entry}`.
- `struct ShelfState` (49-62): `previews` LRU of 12 diffs, `read`, `snapshot`, `selected`, `selected_file`, `diff`, `loading`, `diff_loading`, `error`, request ids. `preview_request()` and `suspend_reads()` (64-73).
- `enum ShelfEvent { List, Diff }` (75-78).
- `load_shelves()` - skips if the target repo is being written. Stash panel uses the detail pool, other panels the prefetch pool. Uses `read_latest` (84-106).
- `current_shelf_snapshot(snapshot)` - the snapshot must still be the panel's current one (108-116).
- `close_shelf_diff()`, `open_shelf_file(entry, file)` - the diff runs on the detail pool with a cancel token. A cached preview shows at once (118-158).
- `dispatch_shelf(action)` (160-217):
  - `Shelve` runs `shelf::shelve_files` through `self.write` (the write pool) and reports the count.
  - `Unshelve`/`UnshelveFiles` go to `restore_shelf` (219-249): `unshelve_files` or `unshelve`, reports whether the entry was kept.
  - `Delete` runs `shelf::delete_shelf` through `self.write`. Refused while loading or when the snapshot is stale (200-214).
- `apply_shelf(event)` (251-309): accepts only the current request ids. A list error clears the selection and sets `error` on the Stash panel. Diffs longer than 256 KiB are not cached (295-298).

Notes: `restore_shelf` and `Delete` use `daily_error` for the refusal message (`WORKSPACE_SHELVES_WORKTREE_OR_SHELF_LIST_CHANGED_REFRESH_TRY_AGAIN`).

### 2.9 `client/src/workspace/stashes.rs` (440 lines, read 1-440)

Purpose: stash list, file list, diff preview and stash save, restore and drop. Backend `crate::stash` (outside slice).

- `enum StashAction` (11-37): `Reload`, `SelectEntry{snapshot, entry}`, `SelectFile{entry, file}`, `CloseDiff`, `SetDiffFullContext(bool)`, `Save{snapshot, options: StashSaveOptions}`, `Restore{snapshot, entry, mode: StashRestoreMode}`, `Drop{snapshot, entry}`.
- `type EntryKey = (oid, base_oid)`, `FileKey` (39-40). Reflog index is never a key (48).
- `struct StashState` (46-68): `lists` LRU of 8 file lists, `patches` LRU of 16 diffs, cancel tokens, `pending`, `snapshot`, `selected`, `files`, `selected_file`, `diff`, flags `diff_full_context`, `diff_ignore_whitespace`, loading flags, `error`. `suspend_reads()` (74-82).
- `enum StashEvent { List, Files, Diff }` (85-89).
- `load_stashes()` - skips a repo being written; detail pool on Stash panel, prefetch otherwise (92-116).
- `current_stash_snapshot`, `stash_action_available(snapshot, entry)` - refuse while loading, when stale, or when the entry is not selected. Calls `daily_error` (118-145).
- `close_stash_diff()`, `read_stash_files(entry, keep_file)` - detail pool `stash::files` (147-191). The file list cache is used unless `keep_file` is set.
- `open_stash_file(entry, file)` - `pub(super)`. Uses `stash::diff_with_options` on the detail pool. Image-diff capable files (`image_diff::supports_change`, desktop feature) skip the text diff (219-225). Cache hit when the file differs (226-230) (193-242).
- `dispatch_stash(action)` (244-320): `Save` -> `stash::save_stash` (`Saved{oid}` or `NoChanges`), `Restore` -> `restore_stash` (`Applied`, `Popped`, `Branched{name}`), `Drop` -> `drop_stash`. All three run through `self.write`.
- `apply_stash(event)` (322-435): when the list is equal, it keeps selection. Otherwise it keeps the selected entry if exactly one log entry matches (`same_log_entry`). File lists of 512 or fewer entries are cached (386-392). Diffs of 256 KiB or less are cached (418-422).
- `short_oid(oid)` (438-440): first 8 characters, safe on short input.

### 2.10 `client/src/workspace/cherry_pick.rs` (365 lines, read 1-365)

Purpose: cherry-pick preview, single and batch execution, conflict resolution steps (mark resolved, continue, abort). Backend `crate::cherry_pick` (outside slice).

- `enum CherryPickAction` (17-44): `ReloadState`, `Prepare{target, oid}`, `CancelPreview`, `Execute{preview_id, options}`, `ExecuteBatch{target, oids_oldest_first, append_source}`, `MarkResolved{status, path}`, `Continue{status}`, `Abort{status}`.
- `struct CherryPickState` (46-57): `status`, `loading`, `state_failed`, `preparing`, `preview`, `preview_id`, `error`, request ids.
- `enum CherryPickEvent { State, Preview }` (59-62).
- `load_cherry_pick_state()` - skips a repo being written; `read_latest` on the prefetch pool (69-88).
- `cancel_cherry_pick_preview()` - bumps the request id, clears preview (90-95).
- `dispatch_cherry_pick(action)` (106-317):
  - `Prepare` checks the target is current and not being written, then runs `cherry_pick::preview` on the detail pool (110-129). The git work is not cancelled, only its result is ignored (see notes).
  - `Execute` needs a live preview whose id matches `preview_id`, on the current worktree. It runs `cherry_pick::execute` on the write pool and reports applied, conflicts (file names joined), empty commit or paused (130-190).
  - `ExecuteBatch` checks the target and that no write is running. It runs `cherry_pick::execute_batch` (oldest first, optional source suffix) on the write pool (191-248).
  - `MarkResolved` (249-263), `Continue` (264-300), `Abort` (301-315) require the status to be current and no state load in progress. They run on the write pool.
- `apply_cherry_pick(event)` (319-360): accepts a `State` only for the current request. `Ok(None)` clears status. `Preview` sets `preview_id` to the request id (347). A preview error calls `daily_error`.
- `short_oid` (363-365) - first 8 characters.

Notes: `ExecuteBatch` does not carry a preview id, so the batch OIDs come straight from the UI and are validated only inside `cherry_pick::execute_batch` (outside this slice, unverified). The `Prepare` git work runs on the detail pool and is not cancelled when superseded (see section 7).

### 2.11 `client/src/workspace/status.rs` (2,876 lines; read 1-1400 so far, see progress)

Purpose: per-repository sync status, ahead/behind counts, branch summaries, fetch (single, all-remote and batch), auto-fetch scheduling, focus fetch, and the local dirty count. It is the largest file in the slice.

Read progress: lines 1-2876 read in full.

Remaining functions (1401-2876):
- `related_worktrees(target)` (1394-1407): worktrees sharing the common dir, else the target itself.
- `refresh_fetch_results(affected)` (1412-1424): reloads history and branches for the selected repo, then restarts status for each affected repo.
- `apply_fetch(before, common, result, at, silent)` (1426-1494): silent (auto) path records failures or the successful outcome and refreshes only when the snapshot is stale or the upstream OID changed. Manual path sets `failure` on error and reports the message when the repo has no source branch (1479-1481).
- `apply_fetch_all(...)` (1496-1596): silent path records no-remote repos separately (1522-1526) and refreshes when refs changed. Manual path shows a summary (`format_fetch_all_summary`) for a non-batch fetch, and sets `daily.recheck_tags_after_fetch` when the selected repo was fetched (1582-1584).
- `record_full_fetch` (1598-1631), `record_fetch_outcome(target, common, outcome, at)` (1634-1699): verifies a receipt, skips reference namespaces `refs/bisect/`, `refs/worktree/`, `refs/rewritten/` for sharing (1651-1653), writes the fetch timestamp through `record_fetch_success` on the registry thread.
- `known_common_dir` (1701-1703), `set_auto_fetch_activity(active, background)` (1707-1716, pub): pauses auto-fetch when the window is inactive and not in background.
- `reserve_focus_fetch()` (1720-1738, pub): reserves a focus round on window activation, excluding in-flight and busy repos.
- `focus_fetch_active()` (1740-1746, pub), `cancel_focus_fetch()` (1748-1757, pub), `start_focus_fetch(visible)` (1761-1779, pub): plans selection, then visible rows, then all others once.
- `plan_focus_fetch` (1781-1811), `eligible_on_focus` (1813-1830): bypasses only the success cooldown; the failure circuit breaker still applies.
- `auto_fetch_interval()` (1832-1837): None when not ready, paused or a focus round runs.
- `configure_auto_fetch(config)` (1839-1845, pub via dispatch), `rebuild_auto_fetch_scope()` (1849-1865): scope is `ActiveRepo`, `ActiveAndVisibleTopLevel` or `ActiveAndAllTopLevel`.
- `auto_fetch_scope_count()` (1869-1875, pub), `resume_auto_fetch()` (1878-1882, pub), `stop_auto_fetch()` (1886-1895, pub): returns a closure that waits on the barriers; caller runs it off the UI thread.
- `check_due_auto_fetches()` (1897-1899, pub), `auto_fetch_tick(reset_stale_backoff)` (1901-1923): replaces the bounded queue and pumps.
- `plan_auto_fetch(interval, now, wall)` (1925-2018): the selected repo first (full fetch), then up to `AUTO_FETCH_EXTRA_LIMIT` (24) oldest due top-level repos (upstream-only fetch), with at most one per shared Git dir.
- `maybe_auto_fetch_selected()` (2020-2050): puts a due selected repo at the front.
- `cancel_queued_auto_fetch_for(id, common)` (2052-2073), `in_flight_auto_fetch_barriers(id, common)` (2077-2092): revokes ownership and returns the barriers that manual fetches wait on.
- `auto_fetch_failed(id)` (2094-2098, pub).
- `record_auto_fetch_success`, `record_auto_fetch_no_remotes`, `record_auto_fetch_failure` (2100-2158): the failure backoff is `interval * 2^min(n-1, 4)`, capped at 1 hour (2343-2351).
- `has_repo_conflict_for_auto_fetch` (2160-2172), `pump_auto_fetch` (2174-2299): at most 2 auto-fetch jobs in flight. Each job runs on the `auto_fetch` pool (2 threads) under `git::auto_fetch::with_budget` and an `AutoFetchBarrierGuard`. Full jobs call `git::fetch_all_remotes_silent`, upstream-only jobs call `git::fetch_upstream`.
- `snapshot_upstream_oid`, `row_eligible_for_auto_fetch`, `compute_auto_fetch_backoff`, `is_auto_fetch_due`, `format_fetch_all_summary` (2302-2425).
- Tests: `auto_fetch_tests` (2428-2780) and `comparison_issue_tests` (2783-2876).

Settings used by auto-fetch (from `crate::i18n`): `AutoFetchInterval` (Off, Minutes10 and others; `duration()`), `AutoFetchScope` (ActiveRepo, ActiveAndVisibleTopLevel, ActiveAndAllTopLevel).

Child processes (status.rs, all via `crate::git`, outside slice, args not visible here): `read_sync_with_common`, `read_sync`, `read_local_changes_count`, `read_summary` (5 s timeout), `fetch_all_remotes`, `fetch_all_remotes_silent`, `fetch_upstream`. Exact arguments are in `client/src/git` (not in this slice).

Constants (11-15):
- `AUTO_FETCH_MAX_IN_FLIGHT = 2`, `AUTO_FETCH_EXTRA_LIMIT = 24`, `AUTO_FETCH_MIN_ATTEMPT_GAP = 15 s`, `AUTO_FETCH_MAX_BACKOFF = 1 h`, `AUTO_FETCH_ACTIVATION_BACKOFF_RESET = 60 s`.

Types and functions:
- `AutoFetchBarrier(Arc<(Mutex<bool>, Condvar)>)` - a one-shot latch. `wait()` blocks the calling worker thread until `release()` (17-39). `AutoFetchBarrierGuard` releases on drop (41-47).
- `AutoFetchRecord` - per-repo backoff: last attempt, last success, consecutive failures, next allowed time, no-remotes flag (49-56).
- `AutoFetchJob { id, revision, full }` (58-63).
- `OutageGuard` - after 4 repo failures within 180 s, extra probes pause for 60 s and only one runs at a time (65-98).
- `AutoFetchFlight { common, barrier, owner, on_focus }` (100-106).
- `FocusFetch` - a single reserved focus-round queue plus exclusions by repo and common dir (108-133).
- `pub struct BatchFetchProgress` (135-145) - shown by the UI. `BatchScope { All, Named, Multiple }` (147-152). `BatchFetchTracker` (154-182) with `snapshot()`.
- `pub struct RepoRow` (184-224): the sidebar row. It holds name, branch, upstream, counts, branch summary, `local_changes`, linked worktree count, issue text, fetch time, flags `loading`, `fetching`, `auto_fetching`, `stale`, `dirty_stale`, and private stamp/receipt data (see fields).
- `struct Receipt` (226-232): the verified comparison sample after a fetch.
- `source`, `tracking`, `display_ref`, `parse_sync_status` (234-340): derive branch label, upstream label, local-remote flag and an issue message from `SyncSnapshot`.
- `pub struct SidebarPull` (344-363): the exact branch and upstream a Pull review must match. `matches_preview` checks it.
- `pub enum ComparisonIssue` (367-377): NoUpstream, MissingUpstream, DeletedUpstream, Detached, Unborn, Unavailable, FetchFailed, ReadFailed.
- `impl RepoRow` (379-528): pub read methods `repository_counts`, `branch_counts_stale`, `summary_pending`, `comparison_issue`, `has_status`, `is_dirty_loading`, `is_dirty_unscanned`, `is_auto_fetching`; hidden test helpers `test_stub`, `test_with_status`; `new`; `publish` (copies parsed status into the row and applies a failure message to the cached counts).
- `Workspace::on_language_changed()` (533-567, pub): clears transient messages, renames the Ungrouped group, re-publishes issues, retries status reads that failed with "Unavailable" or "ReadFailed".
- `start_status` (569-571), `start_status_inner(id, skip_if_unchanged)` (773-803): status read on the status pool with `git::read_sync_with_common`. A stored `RepoStateStamp` that is unchanged returns `StatusUnchanged` without a Git read (line 790-794).
- `start_status_if_changed` (769-771).
- `start_dirty_check(id)` (574-589): `git::read_local_changes_count` on the dirty pool.
- `enqueue_background_dirty(ids, notify)` and `pump_background_dirty` (592-635): queue of repos with unscanned dirty counts, at most `BACKGROUND_DIRTY_MAX_IN_FLIGHT` (2) in flight.
- `apply_dirty_count` (637-682) and `sync_row_local_changes` (685-707).
- `load_active_linked_status` (709-736) and `apply_active_linked_status` (738-766): status of a linked worktree opened in view (`git::read_sync`) on the status pool.
- `load_branch_counts(id)` (805-838): `read_summary` on the branch-counts pool (2 threads) with a 5 s timeout via `git::auto_fetch::with_timeout`. A dropped owner cancels it.
- `apply_branch_counts` (840-868), `apply_status_unchanged` (870-885), `apply_status` (887-1014): stores the snapshot, verifies a receipt against the upstream OID, records a comparison in SQLite (`record_comparison`), loads `last_fetch_success` and `last_comparison` on the registry thread (`Event::FetchTime`), and may trigger auto-fetch on the selected repo.
- `apply_time` (1016-1052): applies the fetch time and confirmed comparison.
- `can_review_summary`, `summary_is_current` (1054-1069, pub): a branch summary can be reviewed only when it is current, not fetching, not being written.
- `sidebar_pull(id)` (1071-1082, pub): returns `SidebarPull` unless the row is fetching, being written, or the selected repo is preparing a commit.
- `batch_fetch_progress()` (1084, pub), `can_fetch_all_repositories()` (1088, pub: ready, has repos, no batch), `can_extend_batch_fetch()` (1092, pub).
- `start_batch_fetch(scope, ids)` (1098-1140): cancels focus fetch, reuses the batch cancel flag, queues repos through `enqueue_fetches`, and merges into the running tracker.
- `cancel_batch_fetch()` (1142-1152): sets the shared cancel flag.
- `apply_fetch_cancelled` (1154-1160) and `record_batch_fetch_settlement` (1162-1197): finish a batch and show a notice when it was cancelled.
- `start_fetch(id)` (1199-1201): single-repo upstream fetch, through `enqueue_fetches`. This is the `RefreshRepo` action.
- `start_fetch_all(id)` (1204-1267): `git::fetch_all_remotes` (all remotes, prune, tags). This is the `FetchRepo` action. Refused while a write runs on the same repo or a linked worktree sharing its common Git dir. Waits on auto-fetch barriers before reading status.
- `enqueue_fetches(ids, cancel)` (1271-1374): reserves each common Git dir once, skips repos being written or already fetching. Each job runs on the fetch pool: waits on auto-fetch barriers, reads status, then `git::fetch_all_remotes_silent` (batch) or `git::fetch_upstream` (single).
- `common_members(common)` (1378-1392): lazy index of worktrees by common Git dir.
- `related_worktrees(target)` (1394-): lists worktrees whose Git locks are shared.

Notes for section 7 (unverified until the rest is read):
- `AutoFetchBarrier::wait` blocks a pool thread with no timeout (25-31). Fetch jobs wait on barriers (1249-1252, 1339-1341), so an auto-fetch that never releases would hold fetch threads. Check the release paths in the rest of the file.
- `start_status_inner` stamps only the first result (790-794) and `apply_status` returns early on `read_again` (911-913).

### 2.12 `client/src/workspace/repo_ops.rs` (2,465 lines; read 1-1600 so far)

Purpose: repository-wide operations: reset, revert, merge, rebase (plain, interactive, checkout-and-rebase), conflict resolution, rollback, tags, branch rename/delete/checkout, remote management, linked worktrees (add, lock, unlock, remove, prune, sync), clone and init, file history and blame, revision compare, and file inspection. The backends are `history_ops`, `merge_ops`, `rebase_ops`, `conflict_ops`, `repo_admin`, `branch_ops`, `staging` (outside slice).

Read progress: lines 1-2465 read in full.

Lines 1601-2465 (continued):
- Worktree sync result messages (1592-1641): `AlreadyUpToDate`, `FastForwarded`, `Rebased`, `Merged`, `MergeConflict`, `RebaseConflict`, `AutostashConflict`. Uses `repo_admin::execute_worktree_sync(preview, strategy, autostash)`.
- `AddLinkedWorktree` (1643-1677): `repo_admin::add_worktree(owner, path, new_branch, commit_or_branch)` on the write pool. It does NOT go through `self.write`. Result is `AdminCreated`.
- `LockLinkedWorktree{reason}` (1678-1690), `UnlockLinkedWorktree` (1691-1699), `RemoveLinkedWorktree` (1700-1733; `remove_worktree_with_branch(target, path, force, Option<(name, force_branch)>)`), `PruneLinkedWorktrees` (1734-1741): all through `self.write`.
- `LoadFileInspect` (1742-1801): checks the LRU cache first when the revision is a full OID (1753-1763). Otherwise runs `history::file_blame` and `history::file_revisions_at` in parallel, on the detail pool with `execute` plus `std::thread::scope` (1778-1800). Each result is sent on its own.
- `LoadCompareRevisions` (1802-1834) -> `history::compare_revisions`; `LoadCompareWorkingTree` (1900-1928) -> `history::compare_with_working_tree`.
- `LoadCompareDiff` (1835-1899) -> `history::compare_file_diff_with_options`. A PatchKey cache hit is used when both revisions are full OIDs (1876-1883). The compare diff always uses `full_context: false` and takes only `ignore_whitespace` from the workspace flag (1847-1850).
- `LoadCompareWorkingTreeDiff` (1929-1973) -> `history::compare_working_tree_file_diff_with_options`. Not cached.
- `LoadTags` (1974-1985) -> `history_ops::list_tags`. `LoadRemoteBranches` (1986-1997) -> `branch_ops::list_remote_branches`.
- `SetBranchUpstream` (1998-2024) -> `branch_ops::set_branch_upstream` through `self.write`; an empty upstream unsets it.
- `ApplySelectedFileChanges` (2025-2045) -> `history_ops::apply_commit_file_changes(target, oids, files, reverse, explicit_parent)`.
- `GetFilesFromRevision` (2046-2054) -> `history_ops::checkout_files_from_revision`.
- `ExtractSelectedChanges` (2055-2080) -> `history_ops::extract_selected_changes`.
- `DropSelectedChanges` (2081-2108) -> `history_ops::drop_selected_changes`; the outcome may be `RebaseStopped` with conflicts.
- `check_prepare_target(target)` (2112-2122): target must be current and not being written; sets a daily error otherwise.
- `start_repo_op_preview(op)` (2124-2135): runs a preview on the detail pool.
- `apply_repo_op(event)` (2137-2426): applies each result only when its request id matches. Shows errors through `daily_error`. A worktree list result also updates `indicators.current.worktrees`, `linked_worktree_count`, prunes metrics, and drops the active linked checkout if it is gone (2290-2311). Admin create (2337-2369) optionally registers the new repo (`add_repository`), reloads worktrees, and can switch to the new linked worktree. File history and blame arrive separately (2370-2395). Compare diff results are cached when keyed (2405-2423).
- Helpers: `rebase_stopped_message`, `autostash_conflict_message`, `short_oid` (2429-2465).

Child processes: all Git work is in backend modules outside this slice (`history_ops`, `merge_ops`, `rebase_ops`, `conflict_ops`, `repo_admin`, `branch_ops`, `history`, `staging`). Their arguments are not visible here; see section 8.

Suspicions (section 7, unverified):
- Admin operations (`AddLinkedWorktree`, `CloneRepository`, `InitRepository`) use `runtime.write.run` directly (1655, 1422, 1479). They do not register in `self.writes`, so `writing(id)` checks may not see them. Check `Workspace::write` in daily.rs.
- `DropSelectedChanges` and similar rewrite operations can leave `RebaseStopped` state. The UI is told only a message.

Types:
- `enum RepoOpAction` (36-333) - the command list. Grouped:
  - Reset: `PrepareReset`, `ExecuteReset{preview_id, mode}`.
  - Revert: `PrepareRevert`, `ExecuteRevert`, `ExecuteRevertBatch{oids_newest_first}`, `MarkRevertResolved`, `ContinueRevert`, `AbortRevert`.
  - Merge: `PrepareMerge{source_ref}`, `ExecuteMerge{preview_id, mode}`, `MarkMergeResolved`, `CommitMerge{message}`, `AbortMerge`.
  - Tags: `CreateTag`, `DeleteTag`, `PushTag{remote, name}`.
  - Branches: `CreateBranchAt`, `RenameBranch`, `DeleteBranch{force}`, `CheckoutRemoteBranch`, `DeleteRemoteBranch`, `CheckoutAndRebase`, `SetBranchUpstream`.
  - Conflicts and files: `OpenConflict`, `CloseConflict`, `ResolveConflict{strategy}`, `RollbackFile`, `RollbackFiles`, `LoadHeadMessage`, `AmendCommit`.
  - Rebase: `PrepareRebase`, `ExecuteRebase{autostash}`, `PrepareInteractiveRebase`, `ExecuteInteractiveRebase{items}`, `MarkRebaseResolved`, `ContinueRebase`, `SkipRebase`, `AbortRebase`.
  - Admin: `CloneRepository{url, destination, branch, group, proxy_override, save_proxy_override, note}`, `InitRepository{directory, initial_branch, group}`.
  - Remotes: `LoadRemotes`, `AddRemote`, `SetRemoteUrl{fetch_url, push_url}`, `RemoveRemote`.
  - Worktrees: `LoadWorktrees`, `AddLinkedWorktree{path, new_branch, commit_or_branch, register, switch_after}`, `LockLinkedWorktree{reason}`, `UnlockLinkedWorktree`, `RemoveLinkedWorktree{force, delete_branch}`, `PruneLinkedWorktrees`, `PrepareWorktreeSync`, `ExecuteWorktreeSync{strategy, autostash}`.
  - Inspect and compare: `LoadFileInspect`, `LoadCompareRevisions`, `LoadCompareDiff`, `LoadCompareWorkingTree`, `LoadCompareWorkingTreeDiff`, `LoadTags`, `LoadRemoteBranches`.
  - Selected-commit file changes: `ApplySelectedFileChanges{reverse}`, `GetFilesFromRevision`, `ExtractSelectedChanges{new_message}`, `DropSelectedChanges`.
  - Also `ReloadStates`, `CancelPreview`, `UndoLastCommit{head_oid}` (638-647).
- `FileInspectData`, `CompareRevisionsData`, `enum RepoOpPreview` (Reset, Revert, Merge, Rebase, InteractiveRebase, WorktreeSync) (336-367).
- `struct RepoOpsState` (369-422): all loaded lists, loading flags, preview, error, and request ids. `inspections` LRU of 3. `reset_for_worktree_switch` and `reset_for_linked_switch` keep admin ops and, for linked switches, the worktree list and metrics (445-484). `remember_inspect` caches at most 3 inspections with blame up to 15,000 lines and history up to 512 (429-441).
- `enum RepoOpStates`, `enum RepoOpEvent` (487-517).
- `load_repo_op_states` (524-550): merge, revert and rebase state read on the prefetch pool.
- `load_worktrees(include_metrics)` (553-578): `repo_admin::list_worktrees`. Detail pool on the Worktrees panel, else prefetch.
- `load_worktree_metrics` (580-598): `repo_admin::read_worktree_metrics(list, 32, cancel)` on the dirty pool, max 32 worktrees.
- `cancel_repo_op_preview` (600-605), `current_merge_status`, `current_revert_status`, `current_rebase_status` (607-632).
- `dispatch_repo_op(action)` (634-1600+): writes go through `self.write` (write pool). Prepares go through `start_repo_op_preview` and `check_prepare_target` (defined outside this part of the file). Execute checks that the preview id matches the current preview and the worktree is still current, then cancels the preview.
- Clone (1409-1469): runs on the write pool. Applies an effective proxy policy built from the repo rule (`crate::proxy::EffectiveProxyPolicy::from_repo_rule`), then `repo_admin::clone_repository_with_proxy`. Init (1470-1497): `repo_admin::init_repository`.
- Remote add, set URL, remove (1510-1538): write pool. Remotes list (1498-1509): detail pool.

Notes for section 7 (unverified):
- `RepoOpAction::CloneRepository` takes a `proxy_override` and `save_proxy_override` (1414-1457). A saved proxy is stored only after success.
- `ExecuteRevertBatch` and `ExecuteRebase` etc. have no preview id check for the batch forms (ExecuteRevertBatch at 751-798).

### 2.13 `client/src/workspace/daily.rs` (1,518 lines, read 1-1518)

Purpose: the Commit panel (working-tree changes, staging, unstaging, hunks, gitignore, quick commit, review-then-commit, branches, switch and create branch) and the central write path that every mutating operation uses. The single most important file for porting.

Types:
- `enum DailyAction` (24-100) - commands: `ReloadChanges`, `OpenChange{snapshot, side, path}`, `CloseChange`, `SetDiffFullContext`, `UpdateIndex{diff, hunks}` (stage or unstage hunks), `BatchStage{snapshot, paths}`, `BatchUnstage`, `AddToGitignore{target, paths}`, `QuickCommit{snapshot, scope, message, options}`, `PrepareCommit{snapshot, diff, hunks, message}`, `PrepareCheckedCommit{snapshot, include_full, include_staged_only, message}`, `ConfirmCommit{id, options}`, `LoadBranches`, `SwitchBranch{snapshot, reference}`, `CreateBranch{snapshot, name, checkout}`, `PrepareSidebarPull(SidebarPull)`, `PrepareBranchSync{summary, index, kind}`, `PrepareRemote{target, kind, branch_ref}`, `Confirm(id)`, `ConfirmRemote{id, pull, push}`, `CancelReview`.
- `DailyReview { id, kind }`, `enum ReviewKind { Commit{preview, message, scope}, Remote(Arc<RemotePreview>) }` (102-116).
- `CommitReceipt { id, worktree, message, oid }` (118-124).
- `WorkingDisplay` (128-133) - cached tab display (snapshot, summary, selection, preview).
- `DailyState` (135-191) - pub fields: `changes`, `changes_summary`, `selection`, `diff`, `diff_full_context`, `diff_ignore_whitespace`, `branches`, loading flags, `recheck_tags_after_fetch`, `preparing`, `review`, `error`, `notice`. Preview LRU of 12. `display_changes`, `awaiting_validation`, `display_diff`, `preview_request`, `cancel_diff` (184-190).
- `enum WriteKind { Pull, Push, Commit, Other }` (193-199), `ActiveWrite { kind, label, progress, percent }` (201-207) - pub, for the UI progress bar.
- `WriteRecord` (209-221) - per repo: target, serial, active state, final result, `running()`.
- `enum Effect` (223-244): `IndexChanged`, `Changed`, `TagPushed`, `Conflicted`, `Pulled`, `Committed`.
- `enum DailyEvent` (246-269): `Changes`, `Diff`, `Branches`, `Prepared`, `Progress`, `Written`.

Public methods:
- `Workspace::writing(id) -> bool` (280-282): true while a write runs on that repo.
- `Workspace::active_write(id) -> Option<&ActiveWrite>` (284-289).
- `Workspace::write`, `write_with_progress(target, kind, label, f)` (571-691): the write gate. It refuses (with a message) when the target is not current (`valid_target`), a linked sibling is writing, or a related repo is fetching. It cancels reviews and previews, cancels queued auto-fetch, and waits on in-flight auto-fetch barriers unless the write is a Commit (613-668). It checks the registry (`store.query` of `db.worktree`) and for linked checkouts the common dir, then runs `f` on the write pool (`runtime.write`, 3 threads). Progress reaches the UI through `DailyEvent::Progress` (670-679).
- `Workspace::reset_daily()` (291-345), `clear_daily_message()` (347-358, `ClearMessage`), `daily_error` (360-364).
- `load_working_changes()` (373-400): `staging::changes(target)` on the detail pool (Commit panel) or prefetch (other panels). Result is `DailyEvent::Changes`.
- `open_change(snapshot, side, path)` (408-476): runs `staging::preview_if_current` on the detail pool, with a 5 ms (or 15 ms when a cached preview is shown) debounce loop (459-464).
- `load_branches()` / `read_branches(check_stamp)` (478-522): `branch_ops::read_branches`. Skips the read when the `RefStamp` is unchanged and the last check was within 15 s.
- `valid_target`, `prepare_remote_review`, `prepare_review` (524-569): reviews run on the detail pool; remote previews have a 10 s timeout through `git::auto_fetch::with_timeout`.
- `confirm_commit_with_options` (1060-1079), `confirm_review_with_options` (1081-1215): commit (`staging::commit`/`commit_with_options`), pull, push. Remote runs use `branch_ops::run_remote_with_progress`.
- `apply_daily(event)` (1217-1329), `finish_write` (1331-1498): records the result, marks the write done, and reloads what changed (full reload for commit-like writes, index-only reload for stage, unstage and mark-resolved). Also sets the tag push and commit receipt, conflict attention, and the notice or error message.
- `summarize_changes_snapshot` (1501-1514), `short_oid` (1516-1518).

Dispatch arms (dispatch_daily, 693-1058):
- Stage and unstage: `UpdateIndex` (714-742) via `staging::update_index`; `BatchStage` (743-761) via `staging::batch_stage_paths`; `BatchUnstage` (762-780) via `staging::batch_unstage_paths`. All refuse if the snapshot is stale (`same` uses `Arc::ptr_eq`).
- `AddToGitignore` (781-793) via `staging::add_to_gitignore`.
- `QuickCommit` (794-817) requires a non-empty message (807-810) and runs `staging::quick_commit_scope`.
- `PrepareCommit` (821-886), `PrepareCheckedCommit` (887-933): build a review with `staging::prepare_commit`. The checked form supports fully-included and staged-only paths (`CommitScope::CheckedPaths`).
- `PrepareBranchSync` (934-968): pull or push a summary branch. Refused if the branch is occupied or a push has diverged.
- `PrepareSidebarPull`, `PrepareRemote` (969-1009) build remote previews.
- `SwitchBranch` (1020-1037), `CreateBranch` (1038-1056) via `branch_ops`.

Child processes (outside this file, in `staging`, `branch_ops`, `git`): all Git work. Argument details are not in this slice.

Notes for section 7 (unverified):
- `ReviewKind::Commit` confirmed via `Confirm(id)` (1010-1016) uses `confirm_review_with_options`, which calls `staging::commit` without the `CommitOptions` (1095). `ConfirmCommit` passes options (1074). Check whether `Confirm` should carry options (could drop hook or signing settings).
- `open_change` sleeps on a detail-pool thread for 5 to 15 ms per change selection (459-464). A cheap debounce, but it blocks one detail thread.
- The `preview` cache is not a capability (comment 143-144), and `same()` compares `Arc` identity, so a UI that rebuilds the snapshot Arc will see "changed" errors (274-277).

### 2.14 `client/src/workspace/details.rs` (1,934 lines, read 1-1934)

Purpose: tab and selection lifecycle, history paging and commit location, commit details (files, bodies, parents), file diffs (patches), the project file tree and editor tabs (open, preview, save, create, rename, delete), blame and gutter markers, and the `Panel::ProjectFiles` state.

Types and helpers:
- `enum OpenMode { Preview, Edit, Activate, Reload }` (8-14).
- `OpenProjectFile::placeholder` (16-34).
- `TreeBatch { version, dirs, failed, rows }` (36-41).
- `flatten_tree(dirs, expanded)` (43-73): depth-first, marks rows inside a nested worktree.
- `impl Workspace` (75-1842). Public or UI-facing:
  - `activate_tab(target, panel, filter, selected, limit) -> bool` (165-188, pub): enters a registered repo in one step. Refuses a target that is not registered.
  - `navigate_history(filter, selected, limit)` (191-206, pub): switches to the Repositories panel and loads history for a branch filter.
  - `browse_request()` (336-338), `history_prefetch_pending()` (341-343), `commit_position(oid)` (345-347), `patch_request()` (797-799).
  - `locate_commit(oid)` (381-400, pub): validates the OID with `git::is_oid`; selects a known row or loads a single page rooted at the OID.
  - `locating_commit()` (402-404), `cancel_commit_location()` (406-413, pub).
  - `select_indexed_file(index, path)` (870-930, pub): virtual tree knows the index; the path is verified before the patch read.
  - `project_tabs()` (1152-1167, pub) and `restore_project_tabs(tabs)` (1169-1189, pub): per-checkout tab metadata.
  - `save_project_files(saves) -> Receiver<Result<(), String>>` (1431-1466, pub): serial writes on the file-io pool. Refused for read-only preview tabs and while the repo is written.
- Internal:
  - `select(id, force)` (76-85), `select_linked_worktree(path)` (88-161): open a linked checkout in view. Its `path_revision` has the high bit set so it never collides with SQLite revisions (140).
  - `reload_active_context`, `reload_tab_context(reset_worktrees, filter, selected, limit)` (208-325): resets every per-tab cache, bumps request ids, and starts history, branches, cherry-pick, repo-op states, working changes, stashes, shelves, worktrees and the project tree (if open).
  - `browse_target()` (329-333), `restore_history()` (349-377), `load_history()` (415-442): history on the detail pool with `history::recent_for_branch(root, limit, filter)`.
  - `apply_history` (444-539): handles a locate result, a failed read (keeps the old page), `wanted` selection and multi-selection restore.
  - `select_commit`, `select_commits` (541-630): commit details on the detail pool with `history::changed_files_for_commits_with_parents`, or served from the cache.
  - `detail_key` (632-642), `request_commit_refs` (644-663): `history::containing_refs` on the prefetch pool.
  - `apply_commit_refs` (665-675), `display_changes` (677-685), `apply_changes` (687-708).
  - `prefetch_neighbors` (712-763): one speculative neighbour detail read, after a 16 ms sleep on the prefetch pool.
  - `apply_neighbors` (765-774), `set_show_changes_to_parents(show)` (776-795).
  - `restore_patch` (801-860): desktop image diffs use `image_diff::Request::between`; a patch over 32 revisions is refused.
  - `select_file(path)` (862-866), `select_parent_file` (932-988): file diff with `history::file_diff_to_parent_with_options` or `history::file_diff_for_commits_with_options`.
  - `close_diff()` (990-1003).
  - `load_dir`, `refresh_tree_silently` (1027-1099), `apply_tree_batch` (1101-1129): project tree on the detail pool; with 16 or more directories, three scoped threads read it.
  - `load_project_git_status` (1131-1142): `project_files::git_status_map` on the prefetch pool, then `refresh_project_ignores` and `refresh_file_search`.
  - `collapse_all_dirs` (1144-1150), `resume_project_file` (1191-1203), `open_project_file(path, mode)` (1205-1253), `cancel_project_reads` (1255-1259), `queue_project_file` (1261-1320): reads a file with `project_files::read_for_editor` (detail pool when foreground, prefetch otherwise). Desktop image and spreadsheet files skip the text read (1266-1281).
  - `reload_open_project_files_silently` (1322-1335), `load_project_file_blame` (1337-1354, `history::file_blame(root, "HEAD", path)`), `refresh_project_file_gutter` (1356-1376, `project_files::line_diff_markers`), `activate_project_file` (1378-1384), `close_project_file` (1386-1411).
  - `save_project_file` (1413-1427): single save; expects the file's stored version.
  - `create_project_file` (1468-1485), `create_project_dir` (1487-1504), `rename_project_entry` (1506-1523), `delete_project_entry` (1525-1542): all on the file-io pool, refused while the repo is written.
  - `apply_project_file_loaded` (1544-1606), `apply_project_file_blame_loaded` (1608-1626), `apply_project_files_saved` (1628-1668), `apply_project_file_mutated` (1670-1771): redirects a placeholder, updates open tab paths after rename, closes tabs under a deleted path.
  - `toggle_dir(path)` (1773-1786), `expand_project_dir(path)` (1788-1807), `apply_directory` (1809-1836), `rebuild_tree` (1838-1841).
- Tests at 1844-1934: history retry, late location cancel, late patch after worktree switch.

Child processes (in this file, via other modules; details outside the slice): `history::recent_for_branch`, `history::changed_files_for_commits_with_parents`, `history::single_commit_changes`, `history::containing_refs`, `history::file_diff_to_parent_with_options`, `history::file_diff_for_commits_with_options`, `history::file_blame`, `history::file_revisions_at` (repo_ops), `project_files::children`, `project_files::git_status_map`, `project_files::read_for_editor`, `project_files::line_diff_markers`, `project_files::create_file`, `create_dir`, `rename_entry`, `delete_entry`, `ProjectFileSave::write`.

Notes for section 7 (unverified):
- `refresh_tree_silently` uses `task.join().expect("directory reader")` (1078) and `expect("nonempty directory batch")` (1072). A reader panic propagates to the pool thread.
- `reset_tab_context` runs about 10 loaders on every tab switch even for panels not shown (lines 311-323). Check whether each is required.
- `prefetch_neighbors` sleeps 16 ms on a prefetch thread (749).
- File save paths reach disk through `ProjectFileSave::write(&target.root)` (1454). Path-escape checks live in `project_files` (not in this slice).

<!--APPEND-->
