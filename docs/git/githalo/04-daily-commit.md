# Slice 04: daily commit (staging screen), diffs and change menus

Source (relative to `C:/Users/v3dqn/Work/0901/githalo`):
- `client/src/ui/daily.rs` (5512 lines): the Daily / Working-tree screen. Staging, commit composer, working-tree file tree, working diff with per-hunk stage/revert, and the commit-tree view used for checked-file commits.
- `client/src/ui/change_menu.rs` (4013 lines): right-click menus for changed files and directories in commit details, custom diff and repository-version tabs, and the dialogs for extract, drop, get-from-revision and create-patch.

Status: in progress. Sections are filled as each chunk is read.

## 1. What this slice does

<!--S1-->

## 2. Files

### 2.1 `client/src/ui/change_menu.rs` (4013 lines)

Purpose: right-click menus for changed files and directories in the commit details tree, the custom Diff and Repository Version tabs (including the apply/undo of diff blocks into the local file), the four dialogs (extract, drop, get-from-revision, create-patch), and the keyboard actions for the selected change.

Main items:
- `MAX_LOCAL_DIFF_UNDO_STEPS` 20 (l30), `MAX_LOCAL_DIFF_UNDO_BYTES` 5 MiB per snapshot (l31), `MAX_LOCAL_DIFF_UNDO_TOTAL_BYTES` 16 MiB (l94), `MAX_CUSTOM_TABS` 16 (l93).
- `local_compare_apply_tooltip` (l33-46): tooltip per block kind; Modified uses Alt (macOS) or Ctrl as the "append" modifier.
- `empty_diff_tooltip` (l48): returns empty string.
- `CommitChangeFileTarget` (l53-60), `CommitChangeDirTarget` (l63-71): right-click targets (oids, file or dir, parent oid, total file count, a `Cell` that caches whether the path exists locally).
- `DiffTabSource` enum (l73-91): `CommitFile` or `LocalCompare`; the source needed to reload a tab.
- `CustomMainTabKind` (l96-132): `Diff` variant (about 25 fields: loading, error, patch, undo_stack, request_seq, scroll, images) and `RepoVersion` variant (blob snapshot token, content, editor).
- `CustomMainTab` (l134-140), `CustomTabsUi` (l142-147).
- `CustomTabsUi` methods (l149-260): `clear` (l150), `alloc_id` (l155), `push_tab` (l160, evicts oldest non-active tab over 16), `active` (l171), `find_mut` (l176), `close` (l180, activates previous tab or first), `rehighlight_all` (l193), `invalidate_editor_layouts` (l217), `set_editors_soft_wrap` (l228), `set_editors_line_numbers` (l239), `set_editors_git_markers` (l250).
- Dialog state structs: `ExtractChangesDialog` (l262), `DropChangesDialog` (l270), `GetFromRevisionDialog` (l277), `CreatePatchDialog` (l284).
- Helpers: `short_hash` (l294, first 8 chars), `file_name` (l298), `format_bytes` (l304), `ctx_item` (l317-398, the shared menu row: optional check mark, shortcut, subtitle; disabled rows are dimmed and get no click handler).
- `impl DesktopView` (l400-4008):
  - `rehighlight_custom_tabs` (l401).
  - `commit_changed_file_menu_items` (l409-901): builds the file menu, four groups separated by rules (l634, l743, l834).
  - `commit_changed_dir_menu_items` (l904-1148): builds the directory menu.
  - `deactivate_other_main_panes` (l1154-1172): hides other panes when a custom tab opens.
  - `open_commit_file_diff_tab` (l1174-1266): opens or focuses a Diff tab keyed by commit, parent and path.
  - `open_compare_revisions_fullscreen_tab` (l1269-1348): Diff tab between two revisions, full context, opens fullscreen.
  - `custom_diff_tab_full_context` (l1350), `set_custom_diff_full_context` (l1366), `scroll_fullscreen_custom_diff_to_line` (l1386).
  - `load_commit_diff_tab_async` (l1405-1552): background `git diff` for a commit file, parse, highlight; stale results dropped by `request_seq`.
  - `open_local_compare_tab` (l1554-1641): Diff tab between a commit and the local file (or the "before" side).
  - `load_local_compare_tab_async` (l1644-1835): background compare with the local file; builds image request or text patch; sets `diff_applicable`.
  - `refresh_custom_diff_tab` (l1837), `refresh_all_custom_diff_tabs` (l1879), `rebuild_custom_diff_patches_for_tab_size` (l1891-1948, re-parses when the tab size changes).
  - `apply_custom_diff_block` (l1952-2074): writes one block into the local file in the background, pushes undo snapshot, reloads.
  - `undo_custom_diff_block` (l2077-2169): restores the last snapshot in the background.
  - `open_repo_version_tab` (l2171), `open_version_tab` (l2181-2285): read-only file at a revision; cancellable blob read.
  - `render_custom_main_tab_strip` (l2291-2383), `render_active_custom_tab` (l2385-2883): tab strip, toolbar and body for both tab kinds.
  - `jump_custom_diff_block` (l2885-2928), `render_custom_diff_body` (l2931-3028), `render_fullscreen_custom_diff` (l3030-3295).
  - `open_extract_changes_dialog` (l3302), `extract_changes_dialog` (l3348), `submit_extract_changes` (l3416).
  - `open_drop_changes_dialog` (l3448), `drop_changes_dialog` (l3475), `submit_drop_changes` (l3546).
  - `open_get_from_revision_dialog` (l3571), `get_from_revision_dialog` (l3597), `submit_get_from_revision` (l3666).
  - `open_create_patch_dialog` (l3687-3757, background `build_files_patch`), `create_patch_dialog` (l3759-3891), `save_patch_to_disk` (l3893-3941).
  - `trigger_selected_change_show_diff` (l3947), `trigger_selected_change_edit_source` (l3964-4007).
- `tab_id_of` (l4011-4013): identity function, does nothing.

Callers (grep, see section 9): filled after the grep pass.

### 2.2 `client/src/ui/daily.rs` (5512 lines)

Purpose: the Daily (working tree) screen. Staging and unstaging, the commit composer with conventional-commit prefixes, the working-tree file list, the commit-tree view used when committing checked files, the working diff with per-block stage / revert / undo, and the working-patch view.

Main items (filled in the daily.rs pass):
- consts and tooltips: `MAX_WORKING_UNDO_STEPS` 20 (l34), `MAX_WORKING_UNDO_BYTES` 5 MiB (l35), `MAX_WORKING_UNDO_TOTAL_BYTES` 16 MiB (l628), `DEFAULT_DRAFT_HEIGHT` 92 (l67); tooltip fns l37-63.
- `CheckState` (l70), `CommitGroupKind` (l77-94), `PathInclusion` (l105), `CommitTreeStats` (l111), `CommitTreeRow` (l273), `DirNode` (l299-377), `WorkingChangeMenuTarget` (l599), `CommitTreeCache` (l617), `WorkingViewport` (l630), `DailyUi` (l638-694), `WorkingPatch` (l729-776).

<!--S2-->

## 3. Features

Changed-file context menu (commit details), in menu order:
- [ ] 04-001 Show diff (Ctrl+D, Cmd+D on macOS): selects the file in the commit and expands the diff. Parent oid used when set. (change_menu.rs:480-505, shortcut 463-467)
- [ ] 04-002 Show diff in new tab: opens a Diff tab for the file (oids, parent). (change_menu.rs:513-532, 1174-1266)
- [ ] 04-003 Compare with local: Diff tab commit vs local file. Enabled unless deleted in the commit and no local copy exists. (change_menu.rs:534-560, 1554-1641)
- [ ] 04-004 Compare before-local: Diff tab with the parent or earlier side vs local file. Enabled unless added in the commit and no local copy exists. (change_menu.rs:562-589)
- [ ] 04-005 Edit source (F4, Cmd+Down on macOS): opens the local file in the editor. Enabled only if a local file exists (falls back to the old path after a rename). Disabled subtitle "does not exist locally". (change_menu.rs:591-611, 434-440)
- [ ] 04-006 Open repository version: read-only view of the file at this commit. Disabled for deleted files. Subtitle "was deleted in commit". (change_menu.rs:613-632)
- [ ] 04-007 Revert selected changes: applies the file's change in reverse to the working tree. Needs write access and a selected commit. No confirmation in this file. (change_menu.rs:637-664)
- [ ] 04-008 Cherry-pick selected changes: applies the file's change forward to the working tree. Same enabling as 04-007. (change_menu.rs:666-693)
- [ ] 04-009 Extract selected changes into separate commit: opens the extract dialog. Enabled only for one non-merge root-level commit that has more than one changed file and no parent override. A disabled subtitle gives the reason (busy, multiple commits, merge, primary list, only one file). (change_menu.rs:695-717, 442-460)
- [ ] 04-010 Drop selected changes from commit: opens the drop dialog. Same enabling as 04-009. (change_menu.rs:719-741)
- [ ] 04-011 Create patch: opens the create-patch dialog for this file. (change_menu.rs:746-770)
- [ ] 04-012 Get from revision: opens the get-from-revision dialog (write access, primary commit). (change_menu.rs:772-794)
- [ ] 04-013 History up to here: opens the file inspect dialog at the commit (or HEAD if none). (change_menu.rs:796-815)
- [ ] 04-014 Show changes to parents: check item that toggles a saved preference and saves preferences. (change_menu.rs:817-832)
- [ ] 04-015 Copy relative path to clipboard, with a notice. (change_menu.rs:837-853)
- [ ] 04-016 Copy absolute path to clipboard (worktree root + path), with a notice. (change_menu.rs:855-871)
- [ ] 04-017 Reveal in file manager (Finder on macOS). Enabled only if a local file exists. Errors show as a notice. (change_menu.rs:873-898)

Changed-directory context menu (commit details), in menu order:
- [ ] 04-018 Revert N selected changes (N = files under the directory). Needs write access. (change_menu.rs:944-966)
- [ ] 04-019 Cherry-pick N selected changes. Same enabling as 04-018. (change_menu.rs:973-995)
- [ ] 04-020 Extract N changes into separate commit: enabled only when N is less than the total for the commit, on one non-merge root commit. (change_menu.rs:1001-1013, 929-934)
- [ ] 04-021 Drop N changes from commit. Same enabling as 04-020. (change_menu.rs:1019-1031)
- [ ] 04-022 Create patch for N changes (directory). (change_menu.rs:1040-1059)
- [ ] 04-023 Get from revision for N changes (directory). Needs write access. (change_menu.rs:1065-1083)
- [ ] 04-024 Show changes to parents: check item, same preference as 04-014. (change_menu.rs:1085-1100)
- [ ] 04-025 Copy relative directory path. (change_menu.rs:1104-1120)
- [ ] 04-026 Reveal directory in file manager. Enabled only when the directory exists locally (checked when the menu was built). (change_menu.rs:1122-1145)

Diff tabs (commit file, compare, and local):
- [ ] 04-027 Reopening the same commit-file diff focuses the existing tab instead of opening another. (change_menu.rs:1191-1197, 1572-1579)
- [ ] 04-028 Compare two revisions (from, to) in a full-file fullscreen diff tab. Reopening focuses the existing tab. (change_menu.rs:1269-1348)
- [ ] 04-029 Full-context toggle per diff tab; changing it reloads the tab. (change_menu.rs:1350-1384, 2596-2605)
- [ ] 04-030 Previous / next difference buttons (up/down arrows) in tab toolbar and fullscreen; wraps around at the ends; scrolls to the block. (change_menu.rs:2462-2484, 2885-2928, 3114-3136)
- [ ] 04-031 Refresh diff tab: reloads; disabled while loading or applying a block. (change_menu.rs:2521-2538, 1837-1877)
- [ ] 04-032 Ignore-whitespace setting changes the diff loaded for commit-file and local-compare tabs. (change_menu.rs:1467, 1668)
- [ ] 04-033 Image diff: supported image types show an image comparison instead of text. Multi-commit selections show a notice "not contiguous" for commit-file tabs. (change_menu.rs:1431-1458, 1737-1762)
- [ ] 04-034 Empty-state messages: "no text diff for this file" (l1522), "file does not exist at either revision" (l1790), "contents identical to local file" (l1800), "no differences" (l3024). Whitespace-only empty state with its own view (l3013-3019).
- [ ] 04-035 Diff load errors are shown in the tab body (l1534-1539, 2952-2953); loading shows "computing diff" (l2950-2951, 3011-3012).
- [ ] 04-036 Apply one difference block from the revision into the local file (replace, or append with Alt/Ctrl held). Only in compare-with-local tabs, only with write access, only when the block applies cleanly, and not while ignoring whitespace. Each block has a left-to-right button with a tooltip. (change_menu.rs:1952-2074, 2983-2994, 33-46, 2447, 2444-2447)
- [ ] 04-037 Undo last applied block: restores the byte snapshot of the local file. Button reads "Undo N" and appears only when there is history. Up to 20 steps, 5 MiB per snapshot, 16 MiB total per tab. (change_menu.rs:2077-2169, 2510-2524, 2042-2047)
- [ ] 04-038 Edit local file button (opens the editor) and Get version button (opens get-from-revision) in compare tabs when the local file exists / the revision has a version. (change_menu.rs:2539-2593)
- [ ] 04-039 Unified / side-by-side toggle (global setting; saved). (change_menu.rs:2607-2626, 2618-2625)
- [ ] 04-040 Fullscreen button opens the full-file diff in fullscreen. (change_menu.rs:2628-2646)
- [ ] 04-041 Close tab button (×) on each tab and a close button in the toolbar; clicking a tab activates it. (change_menu.rs:2340-2370, 2647-2653, 2371-2375)
- [ ] 04-042 Tab strip cap: at most 16 custom tabs; the oldest non-active tab is evicted when more are opened. (change_menu.rs:93, 160-169)
- [ ] 04-043 Repository version tab: read-only code editor of the file at the revision; uses a cancellable blob read in the background (closing the tab cancels it); large files show the first 2 MiB with a note. (change_menu.rs:2171-2285, 2239-2240, 2710-2720, 2745-2748)
- [ ] 04-044 Repository version toolbar: read-only pill with short hash; Compare with local (only when opened without a blob snapshot); Get this version (write access); Copy all text (text files); close. (change_menu.rs:2723-2821)
- [ ] 04-045 Repository version body: image preview for image files, a message for binary files with their size, a loading state, and an error state. (change_menu.rs:2823-2871)
- [ ] 04-046 Full-context toggle is disabled for non-contiguous commit-file tabs. (change_menu.rs:2436-2443)
- [ ] 04-047 Whitespace controls and mode toggle appear in the tab toolbar when the tab is not an image. (change_menu.rs:2594-2605, 3250-3262)
- [ ] 04-048 Expanding an omitted run of unchanged lines opens fullscreen at that line. (change_menu.rs:2955-2970)
- [ ] 04-049 Fullscreen custom diff header: prev / next, badge, path, loading, difference count, undo, refresh, edit local, get version, whitespace, context, mode. (change_menu.rs:3030-3263)
- [ ] 04-050 Edit local in fullscreen exits fullscreen and opens the file. (change_menu.rs:3218-3222)
- [ ] 04-051 Block apply buttons in fullscreen are not gated on ignore-whitespace (the apply itself refuses). (change_menu.rs:3106, 3279 vs 2447)

Dialogs:
- [ ] 04-052 Extract changes dialog: commit message field prefilled with the commit's subject and body; lists up to 5 files with "+N more"; an empty message shows an error; the field is ignored while IME composition is active. Submit runs the extract. (change_menu.rs:3302-3446, 3310-3324, 3354-3366, 3428-3432, 3424)
- [ ] 04-053 Drop changes dialog: lists up to 6 files with "+N more"; the warning text differs for HEAD (restores affected files) and older commits (replays later commits through rebase). Submit runs the drop. (change_menu.rs:3448-3569, 3481-3488, 3531-3535)
- [ ] 04-054 Get from revision dialog: lists up to 6 files; warns to overwrite when a listed file has staged or unstaged changes. Submit runs the restore. (change_menu.rs:3571-3685, 3579-3584, 3643-3656)
- [ ] 04-055 Create patch dialog: builds the patch in the background and shows a loading state; the preview shows at most 300 lines with an omitted-lines note; shows lines, bytes and file count; empty result shows "no patch diff generated". (change_menu.rs:3687-3891, 3742, 3789-3799)
- [ ] 04-056 Copy patch to clipboard (text stored in the dialog). (change_menu.rs:3864-3874)
- [ ] 04-057 Save patch to file: native save prompt suggests the worktree root and `<stem>-<short>.patch` (or `<N>-files-<short>.patch`); writes the file; shows the saved path or a write error. One save prompt at a time. (change_menu.rs:3885-3887, 3893-3941, 3696-3707)
- [ ] 04-058 Keyboard: Show diff for the selected change (Ctrl/Cmd+D). Falls back to the first change if none selected. Does nothing in the project-files panel. (change_menu.rs:3947-3962)
- [ ] 04-059 Keyboard: Edit source for the selected change (F4 / Cmd+Down). Checks the file exists on a background thread; ignores the result if the worktree or selection changed meanwhile; shows a notice if missing. (change_menu.rs:3964-4007)
- [ ] 04-060 Create-patch dialog Close button calls the shared overlay close; the extract, drop and get-from-revision submits also close the overlay before dispatching. Escape handling is not in this file (see section 8). (change_menu.rs:3852-3854, 3436, 3560, 3680)

<!--S3-->

## 4. UI

<!--S4-->

## 5. Child processes and network

<!--S5-->

## 6. State, threads, caches and files on disk

<!--S6-->

## 7. Suspicions (unverified)

All items below are UNVERIFIED reads from this slice. Each needs a check in the callee.

change_menu.rs:
- S-CM-1 (l1431-1447): image path calls `Request::between(...)` inside `cx.update` on the UI thread, not in the background job. If it runs git or reads blobs, that blocks the UI. Check `githalo::image_diff`.
- S-CM-2 (l2127, l2011): `local_path` (from the commit's file path, which is repo-controlled history data) is written by `diff_apply::apply_diff_block_to_local_file`. Check that the callee rejects paths that leave the worktree (`..`, absolute, symlink).
- S-CM-3 (l2134): undo with snapshot `None` calls `restore_local_file_bytes`. If the snapshot is `None` (file did not exist before the apply), the callee may delete the local file. Check it.
- S-CM-4 (l2032-2035): snapshots over 5 MiB are not pushed to undo. The apply succeeds and the user gets no undo for it, and no message says so. Data-safety gap.
- S-CM-5 (l3106 vs l2447): the fullscreen view shows apply buttons without the ignore-whitespace check. The action refuses (l1959), so the button is enabled but does nothing. Inconsistent gating.
- S-CM-6 (l1624, l1630): LocalCompare sets `local_path` to `file.path` (the new path). For renamed files the "before" side uses `previous_path` (l1739). Check whether the local file is always at the new path.
- S-CM-7 (l2545, l3204): the get-from-revision dialog gets a synthetic `ChangedFile` with status "M" hard-coded, whatever the real status. If the callee branches on status, added or deleted files could be handled wrong.
- S-CM-8 (l3728): `build_files_patch` has no size cap and the whole patch text stays in the dialog (l3745). Only the preview is capped (l3789). Large diffs can use a lot of memory.
- S-CM-9 (l3738): a finished patch build writes into whatever CreatePatch dialog is open now. There is no request id, so a stale result can fill a second dialog.
- S-CM-10 (l1191, l1572, l1269-1280): tab keys use `path.display()`, which is lossy for non-UTF-8 paths. Two distinct paths can collapse into one tab. The repo-version code avoids this (l2190-2194), but the diff keys do not.
- S-CM-11 (l490, l606, l2560, l3221, l3952, l3957, l3996): several handlers set `custom_tabs.active_id = None` directly, skipping `deactivate_other_main_panes`. Other pane state may be left stale.
- S-CM-12 (l1484-1491, l1914-1919): the whole raw diff is parsed on the background thread, but the result is kept in full per tab (`raw_diff`, `patch`). No cap on diff size. Compare with `load_commit_diff_tab_async`, which has no size check either.
- S-CM-13 (l3893-3919): save-patch writes with `std::fs::write` to a path the user picks. The path is not checked against the repo, and an existing file is overwritten after the native prompt. Low risk, but note it.
- S-CM-14 (l4011-4013): `tab_id_of` is an identity function. Dead abstraction.

<!--S7-->

## 8. Unclear

<!--S8-->

## 9. Coverage

<!--S9-->
