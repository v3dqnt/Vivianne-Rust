# GitHalo survey 02: history parts

Slice: commit graph, history columns/tabs/dock, cherry-pick, rebase and cross-repository search.
Source root: `C:/Users/v3dqn/Work/0901/githalo` (paths below are relative to it).
Status: complete. All 12 manifest files read in full. 150 features listed in section 3.

## 1. What this slice does

This slice is the history view's detail and tool code in GitHalo's client UI. It covers:
- the commit graph (lanes, curves, dots) and the history columns, including the display options popup, hash copy and the "+N" hidden-refs popup (graph.rs, history/columns.rs, history/ref_overflow.rs);
- the right dock: its width and sash (history/dock.rs), the commit or file preview with its file list (history/preview.rs), file summaries for renames, moves, mode and empty changes (history/file_change.rs), and the full-tree snapshot of one commit (history/snapshot.rs);
- the main tab strip that keeps the active tab in view, and project file tabs (history/tabs.rs, history/file_tabs.rs);
- cherry-pick, batch cherry-pick, batch revert, pick banners and commit menus (cherry_pick.rs);
- rebase banners, rebase preview and the interactive rebase editor (rebase.rs);
- the modal cross-repository, read-only history search (cross_search.rs).

Git work is not in this slice. These views dispatch actions to the workspace and githalo layers (outside this manifest). Background reads use GPUI executors and cancellation tokens.

```mermaid
flowchart LR
  subgraph LOG["History log"]
    GR["graph.rs: lanes, curves, dots"]
    CO["columns.rs: column fit, display popup, hash copy"]
    RO["ref_overflow.rs: +N hidden refs popup"]
  end
  subgraph DOCK["Right dock"]
    DK["dock.rs: width and sash"]
    PV["preview.rs: commit and file preview"]
    FC["file_change.rs: rename, mode, empty summary"]
    SN["snapshot.rs: full tree at one commit"]
  end
  TB["tabs.rs: keep active tab visible"]
  FT["file_tabs.rs: project file tabs"]
  CP["cherry_pick.rs: pick, revert, batch, banners, menus"]
  RB["rebase.rs: banner, dialog, interactive editor"]
  XS["cross_search.rs: read-only search across repos"]
  LOG --> DK
  DK --> PV
  PV --> FC
  PV --> SN
  TB --> FT
  LOG --> CP
  LOG --> RB
  LOG --> XS
```

Files: 12 in manifest. Features: see section 3. Largest files: cherry_pick.rs (1726 lines) and cross_search.rs (1521 lines).

## 2. Files

### client/src/ui/graph.rs (466 lines)
Purpose: draws the commit graph (lanes, branch curves, commit dots) for each history row. Lane layout is computed once per commit list; painting is a canvas per row. Branch curves are rasterised as SVG sprites through a global budget, with a path fallback.

Main items:
- `Graph` struct, line 23: `rows`, `width`.
- `GraphRow`, line 28: per row node lane, colour index, head flag, incoming flag, `through` lanes, `parents` lanes.
- `Graph::from_commits`, line 38: assigns lanes and colours for every commit (parent lookup by oid, free-lane reuse, width tracking). Returns `Self`.
- `free_lane`, line 101: first empty lane slot, or pushes a new one.
- `LaneStroke`, line 108: stroke width and pixel snapping at a scale factor. `new` 114, `snap` 121, `device_pixels` 125, `center` 129, `paint_vertical` 134, `branch_path` 149 (one cubic, used by tests and fallback), `paint_branch` 164 (sprite first, path fallback).
- `branch_segments`, line 195: two cubic segments for a branch curve.
- `BranchSprite`, line 212: cache key (span, height, stroke, colour). `size` 221, `image` 229 (size limits and budget gate), `rasterize` 246 (builds an SVG string and renders it).
- `impl Asset for BranchSprite`, line 274: async load that rasterises off the frame and tracks in-flight count (280-286).
- `BranchSpriteBudget`, line 290: admitted set, pixel total, in-flight counter. `admit` at line 300.
- `cell`, line 320: the canvas element for one row. Paints through-lanes, incoming node, parents, then the head or normal dot (361-368).
- Tests, lines 376-466: pixel-edge alignment, sprite antialiasing, budget limits.

Callers (grep): `history.rs:672-681` (`cached_commit_graph`, builds `Graph::from_commits`), `history.rs:1161` (`graph::cell`), `history.rs:4277` (parameter type).

### client/src/ui/history/dock.rs (210 lines)
Purpose: the right-hand dock that holds commit details or the diff preview. It owns the window-wide width, separately for details and preview, and the sash drag state.

Main items:
- `Content`, line 9: `Details` or `Preview`.
- `DockLayout`, line 15: content, displayed width, maximum width.
- `Drag`, line 21: start layout, mouse origin, current width.
- `HistoryDock`, line 27: `details_width`, `preview_width` (saved as u16), and `drag`. Fields are `pub(in crate::ui)`.
- `new`, line 34.
- `layout`, line 42: automatic width is 33% of available, clamped 240 to 368 (lines 6, 48). Maximum is available minus 360 times scale, never below automatic (49). A saved width is clamped to min and maximum (50-58).
- `preference`, line 66: picks the saved slot for a content kind.
- `start`, line 73; `dragging`, line 81; `move_to`, line 85 (rounds and clamps to min and maximum); `finish`, line 99 (saves only if the width changed); `reset`, line 111 (clears drag, clears the saved slot).
- `DesktopView::history_dock_sash`, line 118: 6 px sash, positioned on the right edge. Mouse down starts a drag; a double click (`click_count >= 2`, line 140) resets the saved width and saves preferences. Hint text uses `LOG_RESIZE_DETAILS_WIDTH` or `DIFF_PREVIEW_DRAG_RESIZE_PREVIEW_DOUBLE_CLICK_RESET` (123-126).
- Tests, lines 154-210.

Callers (grep): `history.rs:547` (dock layout use), `history.rs:552` (`history_dock_sash`), `ui.rs:429` and `ui.rs:433` (field), `ui.rs:877` (`HistoryDock::new`), `ui.rs:1113-1114` (saved preferences), `ui.rs:3656-3657` (`finish` on mouse up), `ui.rs:4230` (`dragging`), `navigation.rs:386-387` (`move_to` during mouse move).

### client/src/ui/history/file_tabs.rs (153 lines)
Purpose: the tab strip and body for open project files, shown in the main area when the Files panel is active. It reuses the shared main tab viewport.

Main items:
- `project_files_pane`, line 6: empty state when no file is open (`FILES_EMPTY_TITLE`, `FILES_EMPTY_HINT`, lines 7-9). Otherwise a tab list (`project-file-tabs`, role TabList, 11-22), then the file viewer (43).
- `project_document_tabs`, line 46: one tab per open project file. Active when the panel is Files and the path matches. Dirty files show a "●" prefix (59-61). Preview tabs are italic and show a tooltip hint (60, 71-75, 108). Tab label is elided in the middle, max width 150 (106-109). Close button "×" (119-137) stops propagation and calls `request_close_project_file`.
- Tab click, lines 138-149: a single click on a preview tab (not keyboard) switches to the Files panel if needed and previews the file. Any other click opens it as a pinned tab.

Callers (grep): `history.rs:114` (`project_files_pane`), `history.rs:253` (`project_document_tabs`), `file_tabs.rs:22` (within itself).

### client/src/ui/history/tabs.rs (246 lines)
Purpose: keeps the active main tab visible in a horizontally scrolled strip, using the current frame's layout (module comment, lines 1-3). It does not own tab content.

Main items:
- `Tab` enum, line 11: `History`, `File(SharedString)`, `CommitDiff`, `Task`, `Custom(u64)`.
- `Layout`, line 20: viewport, left, width. `reveal`, line 27, clamps a scroll offset so the item is fully visible, or as far as its hidden edge.
- `Selection`, line 33; `State`, line 40 (`active`, `previous` cells).
- `MainTabs`, line 46: `scroll` handle and shared `state`. `reveal` (53) clears the previous selection so the same file reopens to the tab. `tab` (57) wraps a selected tab in `Measured`. `viewport` (71) wraps the strip. `position` (79) decides whether to move the scroll offset: it follows only a new tab identity or a changed layout while the tab was visible, so a manual wheel pan is kept.
- `Measured`, line 103: custom element. `request_layout` (126-144) remembers the selected tab's layout id; `prepaint` (146-169) reads its bounds and calls `position`; `paint` (171-182) delegates.
- Tests, lines 186-246.

Callers (grep): `history.rs:217`, `history.rs:263`, `history.rs:333` (`main_tabs.tab`); `change_menu.rs:2377` (`main_tabs.tab`); `file_tabs.rs:41` and `file_tabs.rs:65`; `ui.rs:429` (field), `ui.rs:873` (`MainTabs::default`); `history.rs:49-56` (module and re-export).

### client/src/ui/history/preview.rs (358 lines)
Purpose: right-dock preview. A selected file's diff can take over the dock from the commit summary. It has a collapsible commit header (expanded details), a changed-files tree with a count and previous/next buttons, and the patch body.

Main items:
- `PreviewState`, line 11: `commit_index`, `located`, `details_open`, `files_open` (tri-state), `scroll` (uniform list handle).
- `select`, line 20: keeps the commit index in sync with the selected commit and scrolls the file tree to the selected file (strict centre on first layout, else nearest).
- `reveal`, line 46: marks located, collapses details, opens files, centres a row.
- `show_files`, line 54: files tree shown only when it can switch, details are closed, and `files_open` is set or the dock height is at least 600 times scale.
- `preview_tree_height`, line 59: 8 px plus up to 5 rows of 26 px times scale (never reserves empty rows).
- `uses_preview_layout`, line 65: right-side commit details position or a narrow window.
- `right_diff_preview`, line 71-202: builds the dock. Header title is the commit subject, or "selected commits" count, or "commit details" (lines 90-99). Header click toggles details (152-156). Header height animates over 150 ms (168-172). Expanded details show a multi-commit header or the commit summary (173-182). Files header (183-185), file tree (186-200), patch (201).
- `preview_files_header`, line 204-300: toggle for the file list (sets `files_open`, closes details, 255-260); "n / count" label (263-268); previous and next file buttons (269-297) call `navigate_commit_file`. Disabled buttons are dimmed (288).
- Tests, lines 303-358.

Callers (grep): `history.rs` uses of `right_diff_preview` and `uses_preview_layout` (not in this pass's manifest, search only); `PreviewState` is held in `history_details.preview`.

### client/src/ui/history/ref_overflow.rs (440 lines)
Purpose: the "+N" pill that folds refs (branches, tags) hidden from a commit row. Hover shows a short preview. Click opens a popup list where each ref can be copied.

Main items:
- Constants `PREVIEW` 5, `ROW_REMS` 1.875 (lines 21-22).
- `Fold`, line 25: weak page pointer, source row, skip count. `refs` at line 32 returns the hidden refs only if the page is the same allocation and the slice is not empty.
- `heading`, line 43.
- `button`, line 47-104: the pill. Element id uses the page pointer (66). Hover tooltip after 280 ms (82-83). Mouse down is stopped (84). Click opens `Overlay::CommitRefs` anchored to the cursor (85-101), unless an overlay is open or refs are stale.
- `display_name`, line 108: names over 1024 bytes are cut to 480 bytes at each end, with an ellipsis. Char-boundary safe.
- `label`, line 117: icon, name and kind text for Head, LocalBranch, RemoteBranch and Tag.
- `card`, line 147: popup card styling.
- `Preview` (render), line 160-195: hover card with first 5 refs and a "more" line.
- `RefPopup`, line 197: `fold`, `anchor`, `scroll`, `scrollbar`, `selected`. `is_current` 206; `panel` 210-338: title, close button, uniform list of refs (each copies on click, 265-268), scrollbar when needed, keyboard actions PaletteUp, PaletteDown and Confirm (323-333). Height is up to 9 rows, capped to viewport minus 4 rem.
- `DesktopView::step_folded_ref` 342-355: keyboard movement with wrap-free clamping.
- `copy_folded_ref` 357-370: writes full ref name to the clipboard, sets a notice, closes the overlay.
- Tests, lines 373-440.

Callers (grep): `history.rs:1170` (`ref_overflow::button`); `history.rs` re-exports `RefPopup` (`history.rs:54`); `RefPopup::panel` and `is_current` are called from the overlay code (outside this manifest).

### client/src/ui/history/columns.rs (632 lines)
Purpose: decides which history columns fit in the log width (graph, hash, time, author, subject room) and draws the display options popup, hash cells and copy actions.

Main items:
- `Layout`, line 11: `graph`, `author`, `time`, `hash` (each `Option<Pixels>`), `avatars`, `mark_merges`, private `subject_room`, `compact_refs`.
- `Layout::new`, line 24-63: width budget. Graph width is limited to one third of width (narrower when hash is shown). Columns are reserved in this order: hash (80, min subject 68), time (118, min 185), author (110 with avatars, else 94, min 214). Each column is dropped when the subject would fall below its minimum (38-45). Fixed padding 28 and gaps of 8.
- `Layout::ref_limit`, line 65-72: number of refs shown inline (0 or 1) given subject room (threshold 148, or 214 for a lone tag, or 258 otherwise). Compact refs turns inline off.
- `Setting` enum, line 76-116: Hash, Author, Time, Avatars, CompactRefs, Merges. `label`, `field` (maps to `HistoryDisplay`), `hidden` (column auto-hidden by width).
- `history_display_button`, line 119-150: eye and chevron button. Click opens the popup anchored near the top right.
- `open_history_display`, line 152-163: sets overlay `HistoryDisplay(anchor)` and focus.
- `history_display_panel`, line 165-322: popup with a reset button (190-200), six checkbox rows that show a sample value (201-262), copy hint text. Toggle on single click (252-261); a double click does nothing. Width 17 rem, max height viewport minus 18 px, anchored top right with 8 px margin.
- `HashTarget`, line 326-395: weak page pointer and source row. `resolve` (358) checks the page is the same. `copy` (365) copies the chosen form. `menu` (373) returns three menu items (full hash, short hash, summary).
- `CopyKind`, line 332-355: Full, Short, Summary payloads and feedback text.
- `hash_cell`, line 397-469: hash cell. Hover shows the full oid in the hint row (442-450). Right click opens `MenuKind::HistoryHash` (452-460). Single click copies full hash, or short with Shift (461-468).
- `copy_history_text`, line 472-491: writes the clipboard and shows a 1400 ms feedback message in the hovered hint bar. Does not touch errors or reload.
- `copy_log_selection`, line 493-537: copies the selected commits that are visible (filtered by `visible_commit_indices`). One commit gives its payload; several give space-joined short hashes or newline-joined full hashes.
- Tests, lines 540-632.

Callers (grep): `history.rs` (display button and columns, not re-read here), `ui.rs` (`history_details.columns`, not re-read here); `HistoryDisplay` comes from `githalo::i18n`.

### client/src/ui/history/file_change.rs (709 lines)
Purpose: summary card for a file in a read-only commit diff. It recognises renames, copies, moves, mode changes, and empty add or delete from Git's extended headers, and shows a short summary above the code. Unknown or complex headers fall back to the normal patch view.

Main items:
- `Kind` enum, line 6: Move, Rename, Copy, Mode, EmptyAdd, EmptyDelete.
- `Transfer`, line 16: kind and similarity score. `from_file` 23 reads `previous_path` and status (C or R with score 0-100). `label` 35, `badge` 47, `similarity` 56.
- `row_name`, line 61: "old → new" when basenames differ, otherwise the name.
- `Mode` enum, line 71: Unchanged, Executable, Regular.
- `Summary`, line 78: kind, transfer, mode, old and new `PathLabel`, raw header text, expanded flag.
- `PathLabel`, line 90: display (shortened to "…/" plus differing tail when long) and full path. `new` 96, `pair` 105.
- `empty_blob`, line 127: checks the abbreviated blob id against the git empty blob hashes (SHA-1 and SHA-256).
- `Summary::parse`, line 138-229: parses the header up to 16 KiB (`HEADER_LIMIT`, line 139). Requires `diff --git`, then mode lines, rename or copy lines with the expected score, or empty-file index lines. Returns the summary and the body. Any mismatch returns `None`, so the normal diff is shown.
- `PatchData::parse_commit`, line 232-241: summary first, then the body parsed as a patch. The summary is attached in a box.
- `Summary::title` 244, `detail` 264 (label and elided mono path with tooltip), `pending` 293 (summary built from the file list before the patch arrives), `toggle` 307-354 (show or hide raw header), `render` 356-533 (icon, title, similarity, old and new path rows, mode row, "content same" tick, loading text, raw header box with copy button).
- `ParsedPatch::with_file_summary`, line 537-555: stacks the summary above the code when present.
- Tests, lines 558-709.

Callers (grep): `Summary::pending` and `PatchData::parse_commit` are used by the commit diff loader (outside this pass); `row_name` and `Transfer::badge` are used by the file list (outside this pass).

### client/src/ui/history/snapshot.rs (758 lines)
Purpose: "Snapshot" mode. Shows the full file tree of a single selected commit, lazily, as a second scope next to the changed-files list. Folders expand on demand. Frames for recent commits are kept so going back is instant. Reads run on the background executor.

Constants (lines 11-15): `MAX_FRAMES` 3, `MAX_FOLDERS` 96, `MAX_MEMORY` 16 MiB (per tree), `MAX_DEPTH` 48, `MAX_READS` 3.

Main items:
- `Folder`, line 17: `dir` (`commit_tree::Directory`) and `expanded` map (index to path).
- `Run`, line 24: a block of adjacent visible rows from one folder.
- `Tree`, line 32: `folders`, `runs`, `bytes`. `len` 39, `reindex` 43, `append` 48-73 (rebuilds runs for expanded folders only), `row` 75-84 (binary search over runs), `install` 86-118 (adds a folder; evicts folders not on screen when over limit; returns `Failure::Limit` if still over).
- `Request`, line 121: path, expanded index (None for root), commit oid.
- `Read`, line 128: in-flight read with a `live` flag. `Drop` (134-138) clears the flag, which cancels the background read.
- `Frame`, line 140: oid, tree, scroll handle, scrollbar, selected path.
- `Snapshot`, line 149: `enabled`, `target` (worktree), `requested` oid, `frames` (front is current), `reads`, `error`. `cancel` 159, `ready` 165, `restore` 169 (move a cached frame to the front).
- `DesktopView` methods: `accepts_snapshot` 181 (single selected commit, not holding, same worktree), `toggle_snapshot` 191, `sync_snapshot` 203-244 (reset on worktree change, cancel on change of commit, restore cached frame or start a root read), `read_snapshot` 246-354 (depth and path limits, duplicate check, 3-read cap; spawns a 160 ms "slow" timer and the read itself with a 55 ms debounce for root reads; background call to `commit_tree::read_directory`; result installed only if still current), `snapshot_entry` 356-401 (a click on a file opens a version tab; a click on a folder expands or collapses it, or starts a read).
- `show_snapshot` 405, `file_scope_header` 411-494 (two tabs "changes" and "tree" plus commit id and count), `snapshot_tree` 496-618 (error banner with retry, placeholder rows, empty text, uniform list, scrollbar, overlay while stale, "loading" pill), `snapshot_row` 620-707 (one row: indent, chevron or icon, name, changed badge, note for submodule, link or executable, loading).
- Tests, lines 710-758.

Callers (grep): `snapshot_tree` and `file_scope_header` are called from the history file pane (`history.rs`, outside this manifest); `sync_snapshot` is `pub(in crate::ui)` and called from `ui.rs` (outside this manifest).

Features (see section 3 for IDs) include: switch between changed files and the full tree; expand and collapse folders; open a file's version from the tree; retry after an error; a stale-view overlay while a new commit loads.

### client/src/ui/rebase.rs (1154 lines)
Purpose: rebase UI. Three parts: a banner for an active rebase (in the log and in the commit panel), a plain rebase confirmation dialog with a preview, and an interactive rebase editor (reorder, pick, reword, squash, fixup, drop). Also an abort confirmation.

Main items:
- `RebaseDialog`, line 21: target worktree, `onto_ref`, `autostash`.
- `InteractiveRowKind`, line 28: Pick, Reword, Squash, Fixup, Drop. `label` 37-45 (plain English text, not through `tr!`). `colors` 47-58.
- `InteractiveRow`, line 61: oid, original subject, kind, optional message `TextField` entity.
- `InteractiveRebaseDialog`, line 68: target, `from_oid`, `loaded_preview_id`, `rows`, `list` (gpui ListState), `autostash`, `error`.
- `DesktopView` methods:
  - `active_rebase` 79-85: status only when it belongs to the active worktree.
  - `sync_rebase_dialog` 87-115: copies commits from the preview into the form once per preview id, then resets the list.
  - `open_rebase_dialog` 117-139: needs `can_start_repo_op`; opens a confirmation, dispatches `PrepareRebase`.
  - `open_interactive_rebase_dialog` 141-170: same, dispatches `PrepareInteractiveRebase` from a commit.
  - `rebase_banner` 172-400: full banner. Pill shows "conflict" or "ready" with progress "cur/total" (179-206). Buttons: view conflicts (276-287, opens the commit panel), reload state (289-303), continue (enabled only without conflicts and when writable, 304-326), skip (327-349), abort (350-372, opens the AbortRebase confirmation). Conflict rows with a mark-resolved action (381-397). Line 186 "Rebase" is not translated.
  - `commit_panel_rebase_banner` 402-511: compact version for the commit panel (continue, skip, abort).
  - `rebase_dialog` 513-711: preview body (current branch, new base, commit list capped at 25 percent of viewport, 80-190 px, autostash checkbox), loading or error text, Cancel, and Start rebase (enabled when the preview matches and writes are allowed, 691-709). Start dispatches `ExecuteRebase` then dismisses.
  - `interactive_todo_row` 713-857: row with up and down buttons (748-785), oid, subject, five kind buttons (800-852). Choosing Reword or Squash creates a message field pre-filled with the subject (832-842); other kinds remove it.
  - `interactive_rebase_dialog` 859-1006: list of rows (height 134-400 px, and at most 70 px per row, 902-905), autostash checkbox, error line, Cancel, and a danger Start button that calls `submit_interactive_rebase`.
  - `submit_interactive_rebase` 1008-1096: checks, in order: each Reword message is not empty (1024-1036); not every commit is dropped (1038-1044); the first kept commit is not squash or fixup (1045-1050). Builds `RebaseTodoItem` list and dispatches `ExecuteInteractiveRebase` with `loaded_preview_id`.
  - `abort_rebase_dialog` 1098-1149: confirmation with repository, original branch and warning; Abort dispatches `AbortRebase` after closing.
- `short_oid` (local), line 1152: first 8 characters.

Callers (grep): `active_rebase`, `rebase_banner`, `commit_panel_rebase_banner` are used by `repo_ops.rs` and `history.rs` (outside this manifest); `open_rebase_dialog` and `open_interactive_rebase_dialog` are used from `overlay.rs` and `history.rs` (outside this manifest); `overlay.rs:50` imports `RebaseDialog` and `InteractiveRebaseDialog` (overlay dispatch to `rebase_dialog` and `interactive_rebase_dialog` is in `overlay.rs`, outside this manifest; line not read).

Features: see section 3 (IDs 02-rb-*).

### client/src/ui/cherry_pick.rs (1726 lines)
Purpose: cherry-pick, batch cherry-pick, batch revert, cherry-pick conflict banners (in the log and the commit panel), a preview-and-confirm dialog, an abort dialog, and the commit context menus (single commit and multi-commit selection). Git work is not here; it dispatches `CherryPickAction` and `RepoOpAction` to the workspace (outside this manifest).

Main items:
- Dialog structs: `CherryPickDialog` line 20 (oid, append_source, mainline index); `BatchCherryPickDialog` line 27 (oldest first); `BatchRevertDialog` line 34 (newest first); `CherryPickAbortDialog` line 40.
- `dispatch_cherry_pick` 45 (wraps `Action::CherryPick`), `active_cherry_pick` 53 (only for the active worktree), `can_start_cherry_pick` 61 (delegates to `can_start_repo_op`), `cherry_pick_button_state` 65.
- `open_cherry_pick_dialog` 74-97: opens a confirmation and dispatches `Prepare` (the preview).
- `open_abort_cherry_pick` 99-113: needs writes and the active worktree.
- `confirm_cherry_pick` 115-146: needs writes, the active worktree and a preview whose commit matches; sends `Execute` with `append_source` and `mainline` (only for merge commits, 135), then dismisses.
- `confirm_abort_cherry_pick` 148-158: closes the overlay and dispatches `Abort`.
- `commit_menu_items` 160-414: context menu for one commit. Items when the repository can start a pick: cherry-pick (open dialog), revert (`open_revert_dialog`, 200-210), reset (`open_reset_dialog`, 211-221), interactive rebase here (222-232), undo commit when HEAD and not a root commit (233-251), push up to here (`prepare_push_up_to`, 276-285), new branch here (295-302), new tag (303-313), push and delete for each tag on the commit (314-350), set compare base and compare with base (353-390), copy full hash (391-401), copy subject (402-412). When picking is blocked, a disabled line shows the reason (252-271). Line 267 hard-codes "Cherry-pick / Revert / Reset".
- `open_batch_cherry_pick_dialog` 416-443: one commit delegates to the single dialog; more reverses to oldest first and opens the batch dialog.
- `open_batch_revert_dialog` 445-469: same pattern for revert (newest first).
- `multi_commit_menu_items` 471-646: menu for a multi-commit selection: compare two (count 2), batch cherry-pick, batch revert, copy all hashes, copy short hashes, copy summaries (each sets a notice), and clear selection (627-644).
- `batch_cherry_pick_dialog` 648-828: list of commits oldest first with a "Merge" pill (753). Merges block Confirm (661). Checkbox "append source" (762-790). Confirm dispatches `ExecuteBatch`.
- `batch_revert_dialog` 830-967: same list for revert, no append option. Confirm dispatches `RepoOpAction::ExecuteRevertBatch` (956).
- `cherry_pick_banner` 969-1260: banner for an active pick. States: conflicts (count), empty commit (warning), ready (success). Buttons: view conflicts (1092-1099), reload state (1103-1116), continue (1117-1138, hidden for an empty commit), abort (1139-1158). Conflict list shows six files and "more" text (1169-1170, 1244-1254); each has Resolve (opens resolve dialog, 1199-1218) and Mark resolved (1220-1242).
- `commit_panel_cherry_pick_banner` 1262-1355: compact banner in the commit panel with summary, subject, continue (not for empty commit), and abort.
- `cherry_pick_dialog` 1357-1420: confirm dialog. Body is the preview or a message (wrong repository, loading, error, or "select commit again"). Ready when the preview matches and writes are allowed. Buttons from `review_buttons` (outside this manifest).
- `cherry_pick_preview_body` 1422-1649: target branch and HEAD, commit (short hash, subject, author, date), warning if already on HEAD (1496-1511), merge mainline parent buttons (1512-1555), changed files list with status colours and "from → to" labels (1556-1617, height 80-180 px), and append-source checkbox (1619-1648).
- `abort_cherry_pick_dialog` 1651-1707: confirmation with repository, branch, progress; Abort enabled when writable and on the same worktree.
- `short_branch_label` 1710-1722: strips `refs/heads/`, or shows detached head with short oid.
- `short_oid` 1724: first 8 characters.

Callers (grep): `open_cherry_pick_dialog`, `open_batch_cherry_pick_dialog`, `commit_menu_items`, `multi_commit_menu_items`, `cherry_pick_banner`, `commit_panel_cherry_pick_banner` are called from `history.rs` (lines 1672, 1743, 2398, 2608 use `cherry_pick_button_state` or open dialogs), `repo_ops.rs:140-156, 380, 387`, and `overlay.rs:1186-1189, 2573-2591` (dialog dispatch). `dispatch_cherry_pick` is called from `overlay.rs:1189` and `workspace.rs:1119` (`Action::CherryPick`).

Suspicions and unverified notes are in section 7.

### client/src/ui/cross_search.rs (1521 lines)
Purpose: a modal, read-only history browser across all open repositories (or a chosen group). It runs a background search over the chosen repositories, lists hits, previews the first changed file or a chosen file's patch, and can jump to a hit in its repository. Results keep their own repository identity; the preview never uses the active workspace's writable paths.

Main items:
- Cancellation tokens, lines 19-32: `Read` guard sets its flag on drop. `begin` creates a new token and replaces the slot; `live` checks identity. A new search or selection drops the old token, which cancels it.
- `Flyout`, line 34: None, Scope, Dates, Failures. `Entry`, line 41 (scope row: label, repo ids, group flag, depth, selected count). `Preview`, line 49 (shown hit, requested file, files, selected file, lines, error, read token, two scroll handles). `ready_file` 85.
- `CrossSearch`, line 60: four text fields (term, start, end, repo filter), scope sets (scope, applied, draft), scope rows, flyout, saved dates, run token, applied `Query`, dirty flag, warning, `results` (Arc), selected index, `limit` (starts 100), repos hit count, preview, origin, two scroll handles.
- `CrossSearch::new` 100-141: text fields with the search style; subscriptions mark the query dirty on change (105-111) and rebuild scope rows on filter change (112-116).
- `count_scope` 142, `mark_dirty` 151 (cancels run and preview reads), `holds_previous` 158, `ready_file` 165, `usable` 171 (not dirty, no run, applied), `hit` 174, `dismiss` 177, `dates` 183 (writes dates into fields).
- `DesktopView` methods:
  - `cross_group` 192 (group members plus nested children, de-duplicated).
  - `cross_from_group` 209 and `open_cross` 220-248 (first open takes all open repositories; carries the search text over when the origin changes; runs the search).
  - `reopen_cross` 249 (opens the dialog; re-selects the hit if the preview is empty).
  - `dismiss_cross_flyout` 260 (restores date fields if the dates flyout is cancelled).
  - `cross_scope_rows` 286-321 (builds group and repository rows matching the filter; a group with no matching child is dropped).
  - `open_scope` 322, `start_cross` 330-431 (parses the query, targets, limit (100, doubled for more, up to `MAX_HITS`), retry of failed repositories only, background search, applies results only when the token is still live, keeps the selected hit when possible).
  - `select_hit` 432-500 (refuses when unusable; drops preview when the repository target changed; warns "stale" if the repository is no longer in the workspace; 40 ms debounce then loads the file list and the first file's patch).
  - `cross_patch` 501-542 (32 ms debounce; loads one file's patch).
  - `locate_hit` 543, `locate_cross_result` 546-581 (revalidates the repository, closes the dialog, opens a repository tab at that commit, optionally on the file; unsaved-editor guard stays in the tab path).
  - `step_hit` 582-593 (keyboard selection).
- `cross_dialog` 597-829: title bar with read-only pill (665) and close; query row (scope button, term field, date button, Search or Stop button); footer with status text, Revert, Failures, More, Locate, Locate file; body with empty state or list and details.
- `confirm_cross` 830-857 (Enter: apply scope, locate file, or run search, depending on flyout and focus; ignored during IME composition).
- `apply_scope` 858-867.
- `cross_list` 868-1020 (uniform list of hits: repository name, subject with highlights, short oid, author, time; click selects, double click locates).
- `cross_details` 1021-1212 (commit header, files list, diff lines, loading, error with Retry, empty state).
- `cross_flyout` 1216-1441 (scope popup, dates popup, failures popup, backdrop).
- `highlight_subject` 1443-1465 (up to 16 case-insensitive ASCII matches).
- Tests 1467-1521.

Callers (grep): `open_cross` and `cross_from_group` are used from the workspace/group menus (outside this manifest); `cross_dialog` from `overlay.rs` (outside); `CrossSearch::new` from `ui.rs:848`; the field is at `ui.rs:404`; `dismiss` is used on close (outside this manifest). `request_tab` is defined outside this slice.

## 3. Features

Legend: each line is one behaviour. IDs are `02-NNN`. Line references are the start of the relevant code.

### Commit graph (graph.rs)
- [x] 02-001 Each commit row draws its lane, with colours cycling through 8 palette entries (graph.rs:19, 38-98)
- [x] 02-002 Lines from a commit to each parent curve into the parent's lane (graph.rs:164-210, 345-360)
- [x] 02-003 Lanes that pass through a row are drawn full height (graph.rs:345-347)
- [x] 02-004 Head commit drawn with a larger ring (graph.rs:361-364)
- [x] 02-005 Branch curves are rasterised as cached SVG sprites, with a path fallback when the sprite budget is used up (graph.rs:229-244, 290-317)
- [ ] 02-006 Strokes snap to device pixels at any scale factor (graph.rs:108-132)
- [x] 02-007 Graph width grows with lane count, within the column limit (graph.rs:96, columns.rs:30-34)
- [x] 02-008 Graph is built once per commit list and cached (history.rs:672-681, outside this manifest)

### Right dock sizing (dock.rs)
- [ ] 02-010 Drag the 6 px sash on the dock's left edge to resize (dock.rs:118-151, 85-97)
- [ ] 02-011 Double-click the sash to reset that dock's width to automatic and save (dock.rs:140-143)
- [ ] 02-012 Details and Preview keep separate saved widths (dock.rs:42-71)
- [ ] 02-013 Automatic width is 33 percent of available space, between 240 and 368 px (dock.rs:6, 48)
- [ ] 02-014 Dock never grows so far that the log loses 360 px times scale (dock.rs:49)
- [ ] 02-015 A narrow window shows a smaller dock but keeps the saved preference (dock.rs:50-58)
- [ ] 02-016 A plain click on the sash, or a drag back to the same width, saves nothing (dock.rs:99-109)
- [ ] 02-017 Sash hover hint text depends on the dock content (dock.rs:123-133)
- [ ] 02-018 Finishing a drag saves preferences (ui.rs:3656-3657, outside this manifest)

### Main tab strip (tabs.rs, file_tabs.rs)
- [ ] 02-020 The selected tab is scrolled into view when selection changes (tabs.rs:79-98)
- [ ] 02-021 A manual wheel pan is kept on later frames, including when a file finishes loading (tabs.rs:79-98, test 207-221)
- [ ] 02-022 Reopening the same tab reveals it again even after a manual pan (tabs.rs:53-55)
- [ ] 02-023 Tab shows a warning-coloured "●" when the file is unsaved (file_tabs.rs:59-61, 111-117)
- [ ] 02-024 Single click on a preview tab previews the file; double click or keyboard pins it (file_tabs.rs:138-149)
- [ ] 02-025 Preview tabs are italic and show a "preview" tooltip line (file_tabs.rs:71-75, 108)
- [ ] 02-026 Close button "×" on each file tab asks the workspace to close it (file_tabs.rs:119-137)
- [ ] 02-027 Long file names are elided in the middle, max 150 px (file_tabs.rs:106-109)
- [ ] 02-028 Empty state "no open files" when the Files panel has no tab (file_tabs.rs:6-10)
- [ ] 02-029 Tabs are keyboard reachable (tab_index 0, role Tab) (file_tabs.rs:68-77)

### Dock commit and file preview (preview.rs)
- [ ] 02-030 Commit summary header toggles between collapsed and expanded details (preview.rs:152-156)
- [ ] 02-031 Header title is the commit subject, the count of selected commits, or "commit details" (preview.rs:90-99)
- [ ] 02-032 Header animates its height over 150 ms; reduced motion skips it (preview.rs:168-172)
- [ ] 02-033 Changed-files list toggles open and closed (preview.rs:255-260)
- [ ] 02-034 Changed-files list opens automatically when the dock is at least 600 px times scale tall (preview.rs:54-56)
- [x] 02-035 Previous and next changed-file buttons; disabled at either end (preview.rs:269-297)
- [x] 02-036 "n / count" position label (preview.rs:263-268)
- [ ] 02-037 The file tree scrolls to the selected file (preview.rs:20-43)
- [ ] 02-038 The file tree reserves height only for useful rows, up to 5 (preview.rs:59-62)

### Ref overflow "+N" (ref_overflow.rs)
- [ ] 02-040 Hover the "+N" pill for 280 ms to see the first 5 hidden refs (ref_overflow.rs:82-83, 160-195)
- [ ] 02-041 Click the pill to open a popup of all hidden refs anchored to the cursor (ref_overflow.rs:85-101, 210-338)
- [ ] 02-042 Click a ref row to copy its full name and close (ref_overflow.rs:265-268, 357-370)
- [ ] 02-043 Up and down arrows move the highlight; Enter copies it (ref_overflow.rs:323-333, 342-355)
- [ ] 02-044 Names over 1024 bytes are shortened for display only; copy uses the full name (ref_overflow.rs:108-115)
- [x] 02-045 Each ref shows an icon and kind label: current branch, local branch, remote branch, tag (ref_overflow.rs:117-145)
- [ ] 02-046 Popup ignores clicks when another overlay is open or when the refs are stale (ref_overflow.rs:88)
- [ ] 02-047 Close button in the popup header (ref_overflow.rs:301-303)

### Log columns and display options (columns.rs)
- [ ] 02-050 Hash, time and author columns hide automatically when the subject would be too narrow (columns.rs:24-63)
- [ ] 02-051 Avatars make the author column wider (columns.rs:48-52)
- [ ] 02-052 Inline ref count depends on subject room and compact setting (columns.rs:65-72)
- [ ] 02-053 Eye button with chevron opens the display options popup (columns.rs:119-163)
- [ ] 02-054 Six toggles: hash, author, time, avatars, compact refs, merges; each shows a live sample (columns.rs:76-116, 201-262)
- [ ] 02-055 Reset button restores default display options and saves (columns.rs:190-200)
- [ ] 02-056 A double click on a toggle does nothing (columns.rs:254-256)
- [ ] 02-057 Popup sits at the top right, 17 rem wide, snapped inside the window (columns.rs:270-271, 316-321)
- [ ] 02-058 Click a hash to copy the full hash; Shift-click copies the short hash (columns.rs:461-468, 340-342)
- [ ] 02-059 Right-click a hash for a menu: full hash, short hash, summary (columns.rs:452-460, 373-394)
- [ ] 02-060 Hover a hash shows the full hash in the hint bar (columns.rs:442-450)
- [ ] 02-061 Copy feedback message shows for 1.4 s without touching errors or reloading (columns.rs:472-491)
- [ ] 02-062 Copy selected commits: one hash, or several joined by spaces (short) or lines (full); hidden commits are skipped (columns.rs:493-537)

### File change summary (file_change.rs)
- [ ] 02-065 Rename, move and copy header shows a path pair and similarity percentage (file_change.rs:35-58, 356-423)
- [ ] 02-066 Mode change summary: executable or not executable (file_change.rs:71-76, 257-259)
- [ ] 02-067 Empty file added or deleted summary, only when the blob is the Git empty blob (file_change.rs:127-133, 180-205)
- [ ] 02-068 Mixed changes show a Show header / Hide header toggle (file_change.rs:307-354)
- [ ] 02-069 Show raw / Hide raw toggle for pure metadata changes (file_change.rs:307-354)
- [ ] 02-070 Raw header box with a Copy button (file_change.rs:498-530)
- [ ] 02-071 Long move paths show the differing folders with a leading "…/" (file_change.rs:90-125)
- [ ] 02-072 "Content same" tick when a rename has no body change (file_change.rs:463-479)
- [ ] 02-073 Summary is skipped when the header is incomplete, unknown, binary or oversize (file_change.rs:136-148, 232-241)

### Snapshot tree (snapshot.rs)
- [ ] 02-075 Two scope tabs: changed files, and tree (snapshot.rs:441-478)
- [ ] 02-076 Tree shows the full tree of one commit, read lazily; folders expand and collapse (snapshot.rs:356-401, 620-707)
- [ ] 02-077 Click a file in the tree to open its version in a tab (snapshot.rs:371-378)
- [ ] 02-078 Changed files in the tree show a change badge (snapshot.rs:643-651, 687)
- [ ] 02-079 Submodule, link and executable rows show a short note (snapshot.rs:636-642)
- [ ] 02-080 Error banner with Retry for limit, busy, timeout, invalid and unavailable (snapshot.rs:505-549)
- [ ] 02-081 Loading pill appears only after a 160 ms slow read (snapshot.rs:270-290, 602-616)
- [ ] 02-082 A stale tree is dimmed and blocks clicks while the new commit loads (snapshot.rs:597-601)
- [ ] 02-083 The last three commit trees are kept, so returning is instant (snapshot.rs:169-177, 332-339)
- [ ] 02-084 Snapshot state resets when the worktree changes (snapshot.rs:203-207)
- [ ] 02-085 Snapshot works only for exactly one selected commit with no file selected (snapshot.rs:191-194, 211-215, 405-409)
- [ ] 02-086 Placeholder rows while loading and an empty-tree message (snapshot.rs:550-558)
- [ ] 02-087 Expanding a folder waits for a background read; a second click collapses it (snapshot.rs:381-400)

### Cherry-pick (cherry_pick.rs)
- [ ] 02-090 Cherry-pick one commit onto the current branch: preview, then confirm (cherry_pick.rs:74-146)
- [ ] 02-091 Preview shows target branch, HEAD, commit hash, subject, author, date and changed files (cherry_pick.rs:1422-1495, 1556-1617)
- [ ] 02-092 Merge commits need a mainline parent choice (cherry_pick.rs:1512-1555, 135)
- [ ] 02-093 "Append source commit reference" option (cherry_pick.rs:1619-1648, 134)
- [ ] 02-094 Warning when the commit is already on HEAD (cherry_pick.rs:1496-1511)
- [ ] 02-095 Batch cherry-pick: selected commits oldest first, merges block Confirm (cherry_pick.rs:416-443, 648-828)
- [ ] 02-096 Batch revert: newest first, merges block Confirm (cherry_pick.rs:445-469, 830-967)
- [ ] 02-097 Revert one commit from the menu (cherry_pick.rs:200-210)
- [ ] 02-098 Reset current branch here from the menu (cherry_pick.rs:211-221)
- [ ] 02-099 Interactive rebase here from the menu (cherry_pick.rs:222-232)
- [ ] 02-100 Undo commit (soft reset to parent) shown only for HEAD and non-root commits (cherry_pick.rs:233-251)
- [ ] 02-101 Push up to here, new branch here, new tag here (cherry_pick.rs:276-313)
- [ ] 02-102 Push or delete each tag on a commit (cherry_pick.rs:314-350)
- [ ] 02-103 Set a compare base, then compare with it (cherry_pick.rs:353-390)
- [ ] 02-104 Compare two selected commits (cherry_pick.rs:508-531)
- [ ] 02-105 Copy full hash and copy subject from the menu (cherry_pick.rs:391-412)
- [ ] 02-106 Multi-selection: copy all hashes, short hashes, or summaries, with a notice (cherry_pick.rs:579-626)
- [ ] 02-107 Clear multi-selection item (cherry_pick.rs:627-644)
- [ ] 02-108 Disabled menu line shows why picking is blocked (busy or in progress) (cherry_pick.rs:252-271, 559-576)
- [ ] 02-109 Pick banner: conflicts, empty commit or ready state, with view-conflicts, reload, continue and abort (cherry_pick.rs:969-1160)
- [ ] 02-110 Conflict list shows six files and a "more" count (cherry_pick.rs:1169-1170, 1244-1254)
- [ ] 02-111 Resolve a conflict (opens its resolve dialog) or mark it resolved (cherry_pick.rs:1199-1242)
- [ ] 02-112 Empty commit hides Continue; Abort stays available (cherry_pick.rs:973-975, 1117-1118, 1271-1274)
- [ ] 02-113 Compact pick banner in the commit panel (cherry_pick.rs:1262-1355)
- [ ] 02-114 Abort confirmation with repository, branch, progress (cherry_pick.rs:99-113, 148-158, 1651-1707)
- [ ] 02-115 Confirm stays disabled until the preview matches the selected commit and writes are allowed (cherry_pick.rs:119-132, 1368)
- [ ] 02-116 Append-source checkbox also in the batch dialog (cherry_pick.rs:762-790)

### Rebase (rebase.rs)
- [ ] 02-120 Rebase the current branch onto a ref, with a confirmation (rebase.rs:117-139, 513-711)
- [ ] 02-121 Autostash checkbox in both rebase dialogs (rebase.rs:613-641, 907-935)
- [ ] 02-122 Rebase preview shows current branch, new base, commit count and replay list (rebase.rs:535-612)
- [ ] 02-123 Interactive rebase: move each row up or down (rebase.rs:748-785)
- [ ] 02-124 Interactive rebase: choose Pick, Reword, Squash, Fixup or Drop per row (rebase.rs:800-852)
- [ ] 02-125 Reword and Squash open a message field pre-filled with the subject (rebase.rs:832-842)
- [ ] 02-126 Validation: empty reword message, every commit dropped, first kept commit squash or fixup (rebase.rs:1024-1050)
- [ ] 02-127 Rebase banner with conflict or ready pill and step progress (rebase.rs:172-206)
- [ ] 02-128 Continue disabled while conflicts remain; Skip; Abort with confirmation (rebase.rs:304-372)
- [ ] 02-129 Refresh rebase state button (rebase.rs:289-303)
- [ ] 02-130 Compact rebase banner in the commit panel (rebase.rs:402-511)
- [ ] 02-131 Mark a conflicted file resolved from the banner (rebase.rs:381-397)
- [ ] 02-132 Abort rebase confirmation (rebase.rs:1098-1149)
- [ ] 02-133 Replay list height is capped at 25 percent of viewport, 80-190 px (rebase.rs:579)
- [ ] 02-134 Interactive list height 134-400 px, and at most 70 px per row (rebase.rs:902-905)

### Cross-repository search (cross_search.rs)
- [ ] 02-140 Open a read-only history search across open repositories (cross_search.rs:220-251)
- [ ] 02-141 Open the search for one repository group (cross_search.rs:209-219)
- [ ] 02-142 Fields: term, start date, end date, repository filter (cross_search.rs:101-104, 597-650)
- [ ] 02-143 Search button runs the search; while running it reads Stop and stopping warns (cross_search.rs:610-628)
- [ ] 02-144 Enter runs the search, applies the scope, or locates the file, depending on focus (cross_search.rs:830-857)
- [ ] 02-145 Repository scope popup with filter, All, Opened and Clear shortcuts, Apply (cross_search.rs:1216-1290)
- [ ] 02-146 Group row toggles all its repositories; a count shows how many are chosen (cross_search.rs:1317-1330)
- [ ] 02-147 Date presets: Today, Week, Month, and a custom start and end popup (cross_search.rs:1355-1388, 632-650)
- [ ] 02-148 Date button label shows the range, or "custom" (cross_search.rs:632-638)
- [ ] 02-149 Revert unsaved edits to the last applied query (cross_search.rs:731-747)
- [ ] 02-150 Failures popup lists up to 100 failed repositories with errors, and Retry failed (cross_search.rs:748-758, 1389-1415)
- [ ] 02-151 Load more doubles the result limit up to the maximum (cross_search.rs:357-358, 759-764)
- [ ] 02-152 Status line: running, warning, edited query, limit reached, count of results and repositories (cross_search.rs:709-730)
- [ ] 02-153 Result rows show repository name, subject with highlights, short hash, author, time (cross_search.rs:868-1020)
- [ ] 02-154 Click a result to select; double-click to locate it (cross_search.rs:989-1001)
- [ ] 02-155 Up and down keys move the selection (cross_search.rs:582-593, 820-821)
- [ ] 02-156 Locate opens the repository at the commit; Locate file also opens the file (cross_search.rs:543-581, 775-783)
- [ ] 02-157 Preview lists changed files; the first file's patch loads after 40 ms, others after 32 ms (cross_search.rs:437-542)
- [ ] 02-158 Patch lines are coloured by added, removed and hunk prefix (cross_search.rs:1148-1176)
- [ ] 02-159 Preview error with Retry (cross_search.rs:1193-1205)
- [ ] 02-160 Stale repository (path changed or removed) shows a warning and blocks locate (cross_search.rs:449-458, 553-561)
- [ ] 02-161 Starting a search cancels the previous one through its token (cross_search.rs:19-32, 330-431)
- [ ] 02-162 When scope changes but the same commit survives, the preview is kept (cross_search.rs:416-425)
- [ ] 02-163 Empty states: searching, failures only, no results, widen the search (cross_search.rs:794-804, 872-886)
- [ ] 02-164 Enter is ignored while an input is composing text (cross_search.rs:831-841)
- [ ] 02-165 Repository scope rows are filtered by name and path (cross_search.rs:286-321)
- [ ] 02-166 Up to 16 term matches are highlighted in each subject (cross_search.rs:1443-1465)
- [ ] 02-167 Dialog layout shrinks and wraps the query row on narrow windows (cross_search.rs:601-604, 678-697)
- [ ] 02-168 Dialog and flyouts dismiss on backdrop click (cross_search.rs:1431-1437)

## 4. UI

Shared styling: row heights and paddings are in rem or px scaled by the app's UI scale (ui_scale / 100). Overlays (popups, dialogs) are opened and closed through `Overlay` in `overlay.rs` (outside this manifest). Escape and outside-click closing are handled there and were not read.

- **Display options popup** (columns.rs:165-322). Opened from the eye button (119-150) into `Overlay::HistoryDisplay(anchor)`. Anchored top right, 8 px inside the window; 17 rem wide; max height viewport minus 18 px; padding 6 px; radius 9 px. Header row: "Columns" heading and Reset. Six checkbox rows (height 1.9 rem). Section heading "Style". Footer hint text. Toggle click saves preferences.
- **Hash cell** (columns.rs:397-469). Right-aligned mono text, height 1.45 rem, copy icon appears on hover. Hover shows full hash in the hint bar. Right-click opens the hash menu (`MenuKind::HistoryHash`).
- **Ref popup** (ref_overflow.rs:197-338). Hover card: width 19 rem, up to 5 rows at 1.55 rem, "more" line. Click popup: width 23 rem, up to 9 rows of 1.875 rem, title row 1.75 rem with close button, scrollbar 12 px when needed. Anchored at click position.
- **Right dock** (dock.rs:117-151). Sash: 6 px wide, full height, absolute on the dock's left edge. Width clamp 240 px to max. Hint text on hover.
- **Project file tab strip** (file_tabs.rs:6-44). Row 2.1875 rem high, padding 8 px, sidebar background. Tabs 1.5625 rem high, radius 5 px, 1 px border, active tab uses panel colour and a stronger border. Close × is 16 px.
- **Preview dock** (preview.rs:71-202). Summary header 2.125 rem (animates to 2.125 rem plus 2.5 rem at rest collapse, 150 ms). Files header 1.875 rem with a toggle, "n / count", two 22 px arrow buttons. Files list height 8 px plus up to 5 rows of 26 px times scale, capped at 25 percent of dock height. Patch fills the rest.
- **Snapshot** (snapshot.rs:411-618). Scope header 1.9375 rem high with two tab buttons (1.45 rem), commit id on the right. Tree is a uniform list with 4 px padding and a 10 px scrollbar. Error banner: warn background, message, Retry. Stale overlay covers the list with an occlude layer. Slow pill bottom right, 0.72 rem text.
- **Cherry-pick banner** (cherry_pick.rs:969-1260). Card with 3 px accent bar on the left, margin 8/8/4 px, radius 7 px, shadow. Row: pill, short hash, subject, arrow, branch pill, buttons. Conflict rows 23 px buttons. Rows for up to six conflicts.
- **Commit-panel pick and rebase banners** (cherry_pick.rs:1262-1355; rebase.rs:402-511). Card with radius 6 px, border coloured by state, 24 px buttons.
- **Cherry-pick confirm dialog** (cherry_pick.rs:1357-1420). Heading, scrollable review body (max height viewport minus 146 px), review buttons at the bottom.
- **Batch dialogs** (cherry_pick.rs:648-967). Commit list max height 140-280 px (42 percent of viewport), scrollable, with a numbered row, hash, subject and optional Merge pill. Checkbox row for append-source (batch pick only). Cancel and Confirm buttons on the right.
- **Abort dialogs** (cherry_pick.rs:1651-1707; rebase.rs:1098-1149). Heading, two or three review rows, warning text, Cancel and a danger button.
- **Rebase dialog** (rebase.rs:513-711). Review rows for repository, branch and new base. Replay list max height 80-190 px. Autostash checkbox. Cancel and Start rebase.
- **Interactive rebase dialog** (rebase.rs:859-1006). Heading, target line, editable list of rows (each row: 22 px up and down buttons, hash, subject, five 23 px kind buttons; optional message field). Error line in error colour. Cancel and danger Start button.
- **Cross-repository search dialog** (cross_search.rs:597-829). Overlay dialog, width min(viewport minus 28 px, 1170 px times scale), height min(viewport minus 38 px, 715 px times scale). Compact layout below 930 px times scale. Query row splits into two rows below 635 px times scale. Title row 2.7 rem with a read-only pill and close. Footer 2.85 rem with status, actions and Locate buttons. Body: results list (39 percent of width for details, clamped 220-465 px) and details pane.
- **Cross results list** (cross_search.rs:868-1020). Rows 3.65 rem high. Two lines: repository name, subject; then repository (small layout only), short hash, author, time. Selected row has a brand background and selection bar. Tooltip shows path, hash, subject and body.
- **Cross details** (cross_search.rs:1021-1212). Header with loading or details label, repository title, subject, body (hidden when compact), hash, author and time. Files header and list (height 20 percent of dialog, at most 6 rows of 26.4 rem times scale). Diff list with per-line colours.
- **Scope flyout** (cross_search.rs:1239-1354). Popup width min(352 px times scale, dialog width minus 28 px). Filter field, All / Opened / Clear row, scrollable scope list (height 72-310 px), count line, Cancel and Apply.
- **Dates flyout** (cross_search.rs:1355-1388). Preset buttons (Today, Week, Month), Start and End fields, Cancel and Search.
- **Failures flyout** (cross_search.rs:1389-1415). Scrollable list of up to 100 failed repositories with errors (max height 55 percent of dialog), Cancel and Retry failed.

## 5. Child processes and network

Grep of the 12 manifest files found no `Command::new`, `std::process`, `http` or network call in this slice. Background work goes through GPUI executors and the githalo layer:

| Where | What | Args / timeout / cap | Cancel | Untrusted input guard |
|---|---|---|---|---|
| snapshot.rs:291-308 | `commit_tree::read_directory(&target.root, &oid, cancel)` on the background executor | Root path of the worktree and the commit id. Timeout: grep-seen `commit_tree.rs:13` (5 s), not read | Live flag set false on Drop (snapshot.rs:134-138, 297, 305) | Path depth limit 48 and path length 4096 (snapshot.rs:251) |
| snapshot.rs:272-290 | Slow-read timer | 160 ms | Token weak check (276) | n/a |
| snapshot.rs:291-294 | Debounce for root reads | 55 ms | Live check (297) | n/a |
| cross_search.rs:371-395 | `base.search(targets, query, limit, &token)` on background | targets are repository targets from scope; limit 100 default, doubled for more, up to `MAX_HITS` (cross_search.rs:357-363) | Token (19-32, 370) | Query parsed by `Query::parse` before use (333-344) |
| cross_search.rs:462-472 | `cross_history::files` and `cross_history::patch` for the first file | 40 ms debounce (462) | Token (461) | Repository revalidated before run (449-458) |
| cross_search.rs:516-519 | `cross_history::patch` for one file | 32 ms debounce (516) | Token (515) | Same |
| cross_search.rs:1396 | Failure list shows the first 100 errors | cap 100 | n/a | n/a |
| graph.rs:279-287 | SVG rasterisation for branch sprites on the async asset path | at most 8 in flight (graph.rs:310) and 192 cached sprites (graph.rs:308) | none | Sprite size limits: span 160, height 1 to 96, stroke 1 to 8 (graph.rs:231-233) |
| columns.rs:477-487 | 1.4 s copy feedback timer | 1400 ms | Replaced task dropped | n/a |
| file_change.rs:139-148 | Header parse | 16 KiB header limit | n/a | Only complete recognised headers are summarised; others fall back to the raw diff |
| rebase.rs:1024-1029, 1066-1075 | Message text | trimmed; empty reword rejected | n/a | n/a |

Grep-seen but not read (githalo, outside manifest): `cross_history.rs:129,161` 12 s deadline and cancel polling every 6 ms (155, 166); `cross_history.rs:170` builds an `Output`; `commit_tree.rs:13` 5 s timeout, `commit_tree.rs:82` `read_directory`.

## 6. State, threads, caches and files on disk

No file on disk is written by this slice. Preferences are saved through `save_preferences` (ui.rs; not read). Persisted values in this slice:
- `HistoryDock.details_width`, `preview_width` (`Option<u16>`), read and written in ui.rs:1113-1114 and dock.rs:108-113.
- `HistoryDisplay` (six booleans) through `save_preferences` (columns.rs:173, 196-197, 259).

In-memory state and owners:
| State | Owner | Cap / lifetime |
|---|---|---|
| `Graph` (rows with lanes) | cached in history (history.rs:672-681, outside) | one per commit list |
| `BranchSpriteBudget` global (graph.rs:290-297) | GPUI global | 192 admitted sprites, 512 K device pixels, 8 in flight; never reset in the session |
| `BranchSprite` images | GPUI asset cache | per admitted sprite |
| `MainTabs` scroll handle and state (tabs.rs:45-49) | DesktopView | session |
| `PreviewState` (preview.rs:11-17) | `history_details.preview` | session |
| `RefPopup` (ref_overflow.rs:197-203) | overlay | while open |
| `HashTarget`, `Fold` weak page pointers (columns.rs:326-330, ref_overflow.rs:25-29) | created per frame | dead when page replaced |
| `Snapshot` (snapshot.rs:148-156) | DesktopView.snapshot | up to 3 frames (`MAX_FRAMES`); each `Tree` up to 96 folders and 16 MiB (`MAX_MEMORY`) by its own count; up to 3 reads |
| `Frame` scroll and selection (snapshot.rs:140-146) | snapshot frames | with frames |
| `CrossSearch` (cross_search.rs:60-83) | DesktopView.cross (ui.rs:404, 848) | `Results` as Arc; limit up to `MAX_HITS`; preview files and lines unbounded by this slice |
| `Read` tokens (cross_search.rs:19-32; snapshot.rs:128-138) | owner of the slot | cancelled on drop |
| `InteractiveRebaseDialog` rows and `ListState` (rebase.rs:68-76) | Overlay | while dialog open; message fields created on demand |
| `compare_base` (cherry_pick.rs:362, 366) | DesktopView | in memory; not persisted in this slice |
| `CherryPickState`, `RepoOpState` | workspace (workspace.rs:479, outside) | owned by workspace |

Threads: all background work uses `cx.background_spawn` or `background_executor().timer`. Foreground updates use `weak.update` and check identity before writing.

## 7. Suspicions (unverified)

Each item is a guess from reading. Verify before acting.

1. Sprite budget never resets (graph.rs:300-317, 290-297). Once 192 sprites or 512 K pixels are admitted, every new branch curve in the session uses the path fallback. Possible slow path on long sessions. Unverified.
2. In-flight counter drift (graph.rs:280-286). `fetch_sub` is skipped if the rasterise future panics; the counter would then stay high and block new sprites (limit 8). Low likelihood. Unverified.
3. Graph memory (graph.rs:38-98). Each row stores a `through` vector of all active lanes and `parents` vectors for the whole history. Memory grows with commits times lanes. Unverified for very large histories.
4. Lane search cost (graph.rs:46-48, 63-68). Each commit scans all lanes, and each parent scans them again. Time grows with commits times lanes. Usually small. Unverified.
5. Dirty check per tab per frame (file_tabs.rs:59). `file_viewer_ui.is_dirty` is called for each tab on every render; its cost was not read. Unverified.
6. Per-frame allocations (file_tabs.rs:62; snapshot.rs:626-653; cross_search.rs:1148-1176). Path strings, tooltips and clones of each visible diff line are rebuilt every frame. Perf only. Unverified.
7. Element ids from pointers (ref_overflow.rs:66; columns.rs:413). Ids use the page pointer address. If the page is freed and another allocated at the same address, hover and tooltip state may carry over. Unverified; comments say the timer is scoped to the page.
8. Linear lookups in menus and dialogs (cherry_pick.rs:160-170, 476-484, 658, 840). Each `find` scans all commits per selected oid, and the single-commit menu clones a whole `Commit`. Slow with many commits and many selected rows. Unverified.
9. Copy selection cost (columns.rs:499-510). Each selected oid calls `commit_position` and a binary search on `visible`. If `commit_position` scans linearly, cost is selected times commits. Unverified (defined outside the slice).
10. Snapshot silent drop (snapshot.rs:340-344). If a subfolder read finishes while the root frame is not `ready()`, the result is discarded with `Ok(())`, so the expand click appears to do nothing. Unverified UX bug.
11. Snapshot memory total (snapshot.rs:12-13, 87-99, 333-339). Limits are per tree. Three frames can each hold 16 MiB, so the total can reach about 48 MiB plus scroll state. Unverified.
12. Snapshot reindex cost (snapshot.rs:43-73, 116, 396). Every install or expand clones a folder's expanded map and rebuilds all runs. Fine for small expansions; unverified for many expanded folders.
13. Retry clone cost (cross_search.rs:364, 372-378). A retry or load-more clones the full previous `hits` and `failures` on the background thread. Cost grows with result size. The type of `hits` was not read.
14. Hash slices (cross_search.rs:983, 1085). `hit.oid[..8]` and `&h.oid[..8]` assume an oid of at least 8 bytes without a check. Safe for Git oids; unverified where `Hit.oid` is built.
15. Scope "All" source (cross_search.rs:1252). "All" selects `workspace.repos`, while scope rows come from groups. Repositories outside the group list could be selected silently. Unverified.
16. Failure list truncation (cross_search.rs:1396). Failures beyond 100 are silently hidden. Known-limit UX; unverified whether the footer says so.
17. Rebase submit stamp (rebase.rs:1054, 1089-1092). `ExecuteInteractiveRebase` uses `loaded_preview_id` stored in the form, not the current `state.preview_id`. Stale protection then depends on githalo. Unverified.
18. Rebase banner actions (rebase.rs:208-211, 407-409). Continue, skip and abort use the `status` captured at render. A newer status is not re-read at click time. Backend must verify. Unverified.
19. Cherry-pick confirm stamp (cherry_pick.rs:137). `preview_id` is read at click time, while the body shown was rendered earlier. A preview replaced in between is confirmed without the user seeing it. Unverified; the commit oid is re-checked (128).
20. Hard-coded English (cherry_pick.rs:267, 753, 924, 1459; rebase.rs:39-43, 186). Bypasses the i18n layer. Not a security issue.
21. Parenthesis-free precedence (cross_search.rs:229). `first || !local.is_empty() && …` parses as intended, but is hard to read. Low.
22. Unbounded preview lines (cross_search.rs:534, 1146-1147). The patch line vector is not capped in this slice. Depends on `cross_history::patch`, which was not read.
23. Clone per render (cherry_pick.rs:1513). `commit.parents.clone()` runs on every render of a merge preview. Minor.

## 8. Unclear

- `githalo::history::format_commit_short_datetime` (cherry_pick.rs:1492): not read.
- Definitions outside the slice, used but not read: `visible_commit_indices`, `commit_position`, `request_tab`, `open_version_tab`, `review_buttons`, `open_resolve_conflict_dialog`, `open_revert_dialog`, `open_reset_dialog`, `open_undo_commit_dialog`, `prepare_push_up_to`, `open_create_branch_at_dialog`, `open_create_tag_dialog`, `open_tags_dialog`, `open_delete_tag_dialog`, `open_compare_revisions_dialog`, `dismiss_overlay_after_submit`, `save_preferences`, `can_start_repo_op`, `daily_can_write`, `active_worktree`, `repo_tabs`, `workspace.repo`, `file_viewer_ui.is_dirty`, `request_close_project_file`, `navigate_commit_file`, `changed_files_with_scroll`, `patch`, `commit_summary`, `multi_commit_header`, `resolve_selected_commits`, `commit_file_order`, `ChangeTree::file_order`, `change_badge`, `file_row`, `folder_type_icon`, `file_type_icon`, `pending_rows`, `empty`, `workspace_empty`, `selection_bar`, `highlight_subject` callers in other files.
- `githalo::cross_history` (`Hit`, `Query`, `Results`, `MAX_HITS`, `search`, `files`, `patch`): not read. Whether `Results.hits` is a Vec or Arc is unknown.
- `githalo::commit_tree` (`read_directory`, `Directory`, `Failure`, `Kind`): not read. Whether it spawns git is unknown; grep shows a 5 s constant at commit_tree.rs:13.
- Whether `cancel` closures are polled inside `read_directory` and `search`: grep shows cross_history polls (129, 161); commit_tree not read.
- `Overlay` close behaviours (Escape, outside click) live in overlay.rs, not read.
- The cross-search `Read` token convention (set true on drop meaning cancelled): inferred from `cross_history.rs` polling `cancel.load` (grep), not confirmed by reading.
- Whether `view.dispatch(Action::SelectCommit)` and other actions are validated downstream: not read.
- Chinese comment text was translated where it affected behaviour (ref_overflow.rs and proxy text are outside this slice).

## 9. Coverage

| File | Lines | Last line read | Read in full |
|---|---|---|---|
| client/src/ui/cherry_pick.rs | 1726 | 1726 (chunks 1-560, 561-1120, 1121-1726) | yes |
| client/src/ui/cross_search.rs | 1521 | 1521 (chunks 1-520, 521-1040, 1041-1521) | yes |
| client/src/ui/graph.rs | 466 | 466 | yes |
| client/src/ui/history/columns.rs | 632 | 632 | yes |
| client/src/ui/history/dock.rs | 210 | 210 | yes |
| client/src/ui/history/file_change.rs | 709 | 709 | yes |
| client/src/ui/history/file_tabs.rs | 153 | 153 | yes |
| client/src/ui/history/preview.rs | 358 | 358 | yes |
| client/src/ui/history/ref_overflow.rs | 440 | 440 | yes |
| client/src/ui/history/snapshot.rs | 758 | 758 | yes |
| client/src/ui/history/tabs.rs | 246 | 246 | yes |
| client/src/ui/rebase.rs | 1154 | 1154 | yes |

Total manifest lines: 8373. Every file ticked.

Caller greps were run over `client/src` for the main entry points. Callers outside the manifest are listed as "outside this manifest" and were not read.
