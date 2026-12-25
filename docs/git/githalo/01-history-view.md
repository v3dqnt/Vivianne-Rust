# 01 History view (commit history screen)

Source: `client/src/ui/history.rs` in the GitHalo repo (`C:/Users/v3dqn/Work/0901/githalo`), 10,425 lines.
Every line was read. Line numbers below are from that file unless another path is given.

## 1. What this slice does

This file is the commit history screen of GitHalo. It draws:

- a main tab strip (Log, Commit diff, task tabs, project file tabs, custom tabs);
- a toolbar with a branch scope menu, a search box with filter tokens, and a cross-history button;
- a virtualized commit log with a graph column, a subject, author, time and hash;
- a commit details area (right dock, bottom dock, or compact full-width), with a commit summary, a multi-commit list, and a changed-files tree;
- a patch viewer (unified or side-by-side) with text selection, block action buttons, syntax colours, and an overview ruler;
- a fullscreen diff path that reuses the same patch data.

It also parses unified diffs into rows, blocks and syntax jobs. It does not run git itself. Data arrives through `Workspace` (see the `githalo::workspace` crate, not in this slice). Actions go back out through `self.dispatch(Action::...)`.

Entry points: `DesktopView::history` (line 106) is called from `ui/navigation.rs:517`. `history_filters` (line 861) is called from `ui/sidebar.rs:1342`. `update_async` (line 4689) is called from `ui.rs:2608` inside `sync_history_view` (`ui.rs:2604`).

```mermaid
flowchart TD
  A[history 106] --> B[Tab strip 187-357]
  A --> C[Toolbar buttons 358-482]
  A --> D{Body 484-556}
  D -->|working / stash / shelf| T[Task workspace, other slices]
  D -->|custom tab| T2[Custom tab, other slices]
  D -->|commit diff| E[expanded_commit_patch 3272]
  D -->|project file| P[project_file_viewer, other slices]
  D -->|log view| L[log 992 + branches column]
  L --> L1[Commit list uniform_list 1115]
  L --> L2[details 1351 / details_bottom 1489 / compact]
  L2 --> S1[commit_summary 2377]
  L2 --> S2[multi_commit_header 1667 + multi_commit_list 1770]
  L2 --> S3[changed_files 2023 tree 2081]
  L2 --> S4[patch 3289 -> render_commit_patch_body 3104]
  S4 --> R1[render_patch_view_with_options 7782 split]
  S4 --> R2[render_unified_patch 7899]
  R1 --> SEL[DiffSelection 5617, attach_diff_selection_handlers 7625]
  R2 --> SEL
  W[HistoryDetails 4450 / ChangeTree 4967 / ParsedPatch 6204] -.data.-> L
  W -.data.-> S3
  W -.data.-> S4
```

## 2. Files

### client/src/ui/history.rs

Purpose: the whole history screen, its state, diff parsing, and diff rendering. Several sibling modules hold parts of it: `history/columns.rs`, `history/dock.rs`, `history/file_change.rs`, `history/file_tabs.rs`, `history/preview.rs`, `history/ref_overflow.rs`, `history/snapshot.rs`, `history/tabs.rs`. Those are other slices and are not described here. They are referenced by name only.

Main types (line, one line each):

- `SummaryMode` (59): Compact, Right with optional split, Preview, Fill. Chooses the commit summary layout.
- `CommitDetailsSplitGeometry` (70) and `CommitDetailsSplitDrag` (75): geometry and drag state for the right-dock splitter. `split_at` (82) turns a mouse Y into a ratio.
- `DiffPlace` (3757): Inline, Expanded, Fullscreen. Where a commit diff toolbar is drawn.
- `CommitTools` (3764): which toolbar groups fit at a given width. `for_width` (3773) is the rule.
- `ChangeRow` (4942): Directory, File, ParentHeader, ParentFile. One row of the changed-files tree.
- `ChangeTree` (4967): folder tree of changed files, collapsed sets, visible rows, and file order.
- `FileOrder` (4980): file order for previous/next navigation and "row of this file".
- `ChangeDirectory` (5147): BTreeMap-based folder node.
- `LogViewCache` (4272): cached visible indices, graph, query, and multi-selection rows for the log.
- `ContainingRefLayout` (4281): async wrapped layout for the branch and tag badges.
- `DetailFrame` (4368): snapshot of what the details pane shows (primary commit, files, parent groups, bodies, refs).
- `LoadingDelay` (4400): shows loading text only after 160 ms (`update` at 4407).
- `HistoryDetails` (4450): the state bag for all of the above, owned by `DesktopView`.
- `DetailSelection` (4481): what the last frame was built from. Used to decide what to reset.
- `HistoryScrollReset` (4494): flags telling the caller which scroll positions to reset.
- `DiffBlockKind`, `DiffBlockMark`, `SplitRowMeta` (5187, 5351, 5194): block kinds and per-row block meta.
- `SplitActionColumns`, `DiffBlockActions`, `DiffActionTone` (5210, 5251, 5241): optional stage/revert buttons in the diff gutter.
- `SplitHScrollState` (5358) and `SplitHScroll` (5368): horizontal scroll shared by the two split panes.
- `DiffRulerMode` (5483), `DiffSelectionSide` (5491), `DiffTextPos` (5499), `DiffDragMode` (5517): selection model types.
- `VisibleDiffTextRow` (5524), `DiffSelectionState` (5604), `DiffSelection` (5617): per-frame visible rows and the selection itself.
- `DiffSelectionHost` (5539): callbacks from the diff into the view (activate, context menu).
- `PatchSyntax` (5926), `DiffSyntaxTemplate` (5951), `DiffSyntaxJob` (5959), `DiffSyntaxBatch` (5965): syntax highlighting, built on the UI thread and run in the background.
- `PatchData` (6035): result of parsing a diff off-thread or on-thread, before `finish`.
- `PatchLoader` (6118): background parse with a pending state. `prepare_with` (6155).
- `ParsedPatch` (6204): the parsed diff used for rendering. Has lines, split rows, block marks, indexes, scroll and selection.
- `PatchLineIndex` (6237), `LineIndex` (6241): prefix-maximum index used for "row for new line" lookups.
- `DiffLineTone` (6553), `DiffLine` (6576), `SplitCellKind` (6586), `SplitCell` (6594), `SplitDiffRow` (6993): row model.
- `UnifiedGutter` (7883): Both (old and new numbers) or Compact.
- `SplitSyntaxRowMeta` (8501): private helper used while building syntax batches.

Main functions (line, one line each):

- `history` (106): builds the whole screen. Returns early for Project files (112).
- `locate_file_commit` (561), `reveal_file_commit` (587): jump to a commit, optionally to a file. Used by `ui/admin.rs:1535, 2300, 2456`, `ui/file_viewer.rs:2707`, `ui.rs:2607`.
- `visible_commit_indices` (621): filters commits by the search tokens. Cached by query.
- `cached_commit_graph` (672): builds the graph once per commit page.
- `handle_commit_click` (686): click, Ctrl/Cmd toggle, Shift range.
- `move_commit_selection` (768): arrow navigation, with extend.
- `select_all_visible_commits` (832).
- `history_filters` (861): scope menu, search, cross-history button. Called from `ui/sidebar.rs:1342`.
- `log_meta` (915): count line and "load earlier" and "clear multi-selection" buttons.
- `log` (992): the commit list, header row, empty states, and key actions.
- `resolve_selected_commits` (1279), `build_changes_header` (1294).
- `details` (1351): right-dock details. `commit_details_splitter` (1424). `move_commit_details_split` (1459) and `finish_commit_details_split` (1476) are called from `ui.rs:4184` and `ui.rs:3655`.
- `details_bottom` (1489): bottom dock. Narrow and wide variants.
- `multi_commit_header` (1667), `multi_commit_list` (1770), `multi_commit_scroll_list` (1875).
- `changed_files` (2023), `changed_files_with_scroll` (2030), `change_items` (2081): virtualized tree rows.
- `active_selected_commit_oids` (2132), `change_parent_header` (2140), `change_directory` (2187), `change_file` (2255).
- `commit_summary` (2377): subject, body, metadata, actions. Same function for all three modes.
- `expand_commit_diff` (2664), `close_diff` (2674): switch between log and commit diff. `close_diff` is called from `ui.rs:4034, 4072`.
- `containing_refs_row` (2679), `containing_ref_badges` (2773), `containing_ref_rows` (2843), `containing_ref_pill` (2921).
- `commit_diff_column_labels` (3006): left and right column labels for the split view.
- `jump_commit_diff_block` (3062), `navigate_commit_file` (3206).
- `render_commit_patch_body` (3104): the one place that chooses between image, loading, empty, unified and split.
- `render_fullscreen_commit_diff` (3238): called from `ui.rs:2165`.
- `expanded_commit_patch` (3272), `patch` (3289).
- `compare_current_commit_file` (3313), `inspect_current_commit_file` (3349).
- `commit_diff_toolbar` (3360): the diff toolbar in all three places.
- `commit_diff_options` (3700): menu content, called from `ui/overlay.rs:1558`.
- `narrow_preview` (3791), `is_file_double_click` (3795), `pane_heading` (3803), `log_entry` (3822), `commit_time_toggle` (3833), `commit_columns` (3849), `render_styled_subject` (3932), `author_avatar` (3971), `extract_initials` (3993).
- `middle_truncate_branch` (4021): keeps the last path segment of a long ref name.
- `ref_pill_compact` (4060), `containing_refs_summary` (4098), `full_ref_label` (4110), `ref_pill_full` (4120), `measure_containing_refs` (4136), `wrap_containing_refs` (4186).
- `subject` (4209), `short_oid` (4217), `short` (4221), `file_name` (4225), `change_badge` (4232), `file_row` (4258).
- `pending_rows` (4314): skeleton rows drawn with one canvas.
- `DetailFrame::current` (4383), `LoadingDelay::update` (4407).
- `schedule_patch_highlight` (4505): called from `ui/change_menu.rs`, `ui/daily.rs`, `ui/shelf.rs`, `ui/stash.rs`.
- `rehighlight_patch` (4534), `patch_ref` (4540), `patch_rc` (4544): `patch_rc` is used from `ui.rs:2221-2289`.
- `sync_log` (4550): resets the log cache when the commit page changes. Called from `ui.rs:2606`.
- `request_file_reveal` (4577), `cancel_file_location` (4585): called from `ui/repo_tabs.rs:475, 674` and `ui.rs:667, 2456`.
- `prepare_change_tree` (4592): builds the tree in the background for large commits.
- `resolve_change_location` (4654), `selected_change` (4678).
- `update_async` (4689): the main per-frame refresh. Called from `ui.rs:2608`.
- `update_details` (4844, test only), `update_details_inner` (4854).
- `ChangeTree::replace_files` (5021), `hidden` (5064), `reveal` (5077), `toggle` (5086), `toggle_parent` (5093), `rebuild_rows` (5100), `ChangeDirectory::append_rows` (5160).
- `diff_block_action_button` (5276): stage, revert, or apply buttons in the gutter.
- `SplitHScroll` methods (5370-5478): offsets, drag, metrics.
- `diff_word_bounds_at` (5554), `clamp_char_boundary` (5545): word bounds for double-click.
- `DiffSelection` methods (5619-5922): begin paint, hit test, mouse down, mouse drag, copy ranges.
- `DiffSyntaxJob::run` (5974): highlights all batches with syntect (`githalo::syntax`).
- `PatchData::finish` (6062), `large_patch` (6113), `PatchLoader::prepare`/`prepare_with` (6135, 6155).
- `ParsedPatch::row_for_new_line` (6274): row for a new-file line number. Used from `ui/change_menu.rs:1398`, `ui/daily.rs:1202`, `ui/shelf.rs:132`, `ui/stash.rs:170`, `ui.rs:2137`.
- `change_line_at` (6303): used from `ui/daily.rs:1168`.
- `text_for_row` (6320), `code_line_at` (6348), `selected_text` (6360), `select_all_for_side` (6481): used from `ui/overlay.rs:3036-3107` and `ui.rs:2270-2317`.
- `DiffLineTone::colors` (6563), `SplitCell::render_code_pane` (6659), `SplitCell::gutter_colors` (6833).
- `empty_hatch_overlay` (6850), `s_curve_x` (6880), `center_connector_canvas` (6885): drawn shapes for the centre column.
- `SplitDiffRow::render_modern_full` (7045) and wrappers `render_modern` (7011), `render_modern_with_actions` (7022). The wrapper is used from `ui/daily.rs:4832`.
- `split_column_header_with_center` (7350), `split_horizontal_scrollbar_with_center` (7425), `attach_split_hscroll_handlers` (7501): called from `ui/daily.rs:4860-4890`.
- `diff_overview_ruler` (7556): right-edge ruler, used from `ui/daily.rs:4879, 4959`.
- `attach_diff_selection_handlers` (7625): mouse selection and right-click, used from `ui/daily.rs:4872, 4952`.
- `render_patch_view_with_options` (7782): split or unified. Used from `ui/change_menu.rs:2999`, `ui/shelf.rs:595, 915`, `ui/stash.rs:1128`.
- `render_unified_patch` (7899), `mono_font` (7964), `code_font` (7969).
- `paint_tab_arrow` (7973), `paint_whitespace_markers` (7999): used from `ui/code_editor.rs:2802`.
- `DiffLine::row_with_options` (8185): one unified row.
- `format_diff_display_line` (8441): tab expansion and 4 KiB cap.
- `ParsedPatch::for_path_async_with_tab_size` (8540), `PatchData::parse` (8550): the diff parser. Used from `ui/change_menu.rs:1489, 1687, 1917`.
- `compute_unified_block_starts` (8891), `compute_split_diff_meta` (8942), `build_diff_syntax_template` (9132).
- `merge_diff_highlights` (9199): merges syntax, changed word, and selection into highlight runs.
- `inline_diff_spans` (9312): common prefix and suffix for a changed pair.
- `hunk_range` (9375), `extract_diff_header_path` (9087), `strip_diff_prefix` (9287), `strip_diff_prefix_with_tabs` (9293).
- Tests: lines 9387-10425 (about 25 tests). They are the best written spec of the parser and selection rules.

Tests in this file that act as spec: time toggle (9392), commit drag split (9402), containing-refs summary and wrap (9419, 9442), file navigation (9481), double-click rule (9515), toolbar overflow rule (9537), change tree order and collapse (9563, 9611, 9633), detail cache (9669), dense patch limits (9724), parser line numbers (9733, 9760), many hunks timing (9854, under 2 s), syntax async (9893), huge line truncation (9921), branch truncation (9936), diff block parity with `githalo::diff_apply` (9957), fullscreen line lookup (10012, 10048, 10062), unified block kinds (10137), selection and copy (10180), tab sizes (10376).

## 3. Features

Each line is one behaviour a user can see. IDs are prefixed `01-`.

Tab strip and toolbar
- [ ] 01-001 Click the History tab to return to the log; this also closes any open stash, shelf, or working diff (tab at 218-250, handler 230-248).
- [ ] 01-002 Click the Commit diff tab to re-open the expanded commit diff (262-318, handler 290-304).
- [ ] 01-003 Close the Commit diff tab with its × button (307-316, 313-314).
- [ ] 01-004 Click the Changes, Stash, or Shelf task tab to show that workspace and preview its first file (320-353, handler 345-349).
- [ ] 01-005 Project file tabs and custom tabs appear in the same strip (252-254, 354).
- [ ] 01-006 Tab titles are shortened in the middle when long (285-287, 228).
- [ ] 01-007 Toggle commit details on or off with the Details button; in compact mode the label reads "Back to history" (363-397, 372-373).
- [ ] 01-008 Pick the commit details dock position: Right or Bottom (399-480, buttons 430-476, handler 470-476).
- [ ] 01-009 Dock position buttons show tooltips and selected state, and take keyboard focus (432-461).
- [ ] 01-010 Double-click on a file row in the log, or the first-click area, expands the commit diff (capture 175-186, handler 2346-2347, test 9515).
- [x] 01-011 Scope menu button opens a menu: all branches, current branch, or a chosen branch (895-900; label logic 862-876).
- [x] 01-012 Search box: plain text matches subject, author, short or full hash, and ref names; all words must match (621-670).
- [x] 01-013 Search tokens: `author:`, `branch:`, `after:`, `before:` (647-654).
- [ ] 01-014 Search help tooltip explains the filters (907-910).
- [ ] 01-015 Cross-history search button; icon only when the toolbar is narrow (877-886).
- [ ] 01-016 Commit count line: "loading", "N selected of M", "N matches of M", or "M commits loaded" (915-935).
- [ ] 01-017 "Locating commit" text with the short hash while a jump is pending, after 160 ms (954-965).
- [x] 01-018 "Load earlier" button appears when the loaded page is full (966-976).
- [ ] 01-019 "Clear multi-selection" button when more than one commit is selected (977-990).
- [ ] 01-020 Reveal a commit from another screen; if the current search hides it, the search is cleared (561-585, 603-612).

Commit list
- [x] 01-021 Virtualized commit list with fixed 2.125 rem rows (1115-1243, 3822-3831).
- [x] 01-022 Graph column drawn from a cached graph; not drawn while a search filter is active (997-1001, 1161).
- [x] 01-023 Click a commit to select it (handler 1188-1197, `handle_commit_click` 686-694).
- [ ] 01-024 Ctrl (Cmd on macOS) click toggles a commit in or out of the multi-selection (726-762).
- [ ] 01-025 Shift click selects the range from the anchor to the clicked row, in visible order (695-725).
- [ ] 01-026 Up and Down arrows move the selection; Shift with arrows extends it (768-830, actions 1248-1259).
- [ ] 01-027 Select all visible commits with the select-all action (832-859, 1260-1262).
- [ ] 01-028 Copy the full hashes or short hashes of the selection (1263-1268; implementation in `history/columns.rs:493`).
- [ ] 01-029 Right-click a commit: single-commit menu, or the multi-commit menu if it is part of the selection (1198-1233).
- [ ] 01-030 Right-click the column header to open the history display options (1015-1021; in `history/columns.rs:152`).
- [ ] 01-031 Click the clock icon in the When header to switch between relative and absolute time (1043-1064, 3833-3847, setter `ui.rs:1252`).
- [x] 01-032 Columns (Graph, Subject, Author, When, Hash) hide as the window narrows (1001-1002, 1012-1075).
- [ ] 01-033 Merge commits show a merge icon with the tooltip "merge commit" (3873-3881).
- [x] 01-034 Ref pills next to the subject; extra refs collapse into an overflow button (3883-3893, 1170-1177).
- [ ] 01-035 Subject styling: a short `type(scope):` prefix is shown muted and the rest in normal text (3932-3969).
- [ ] 01-036 Author avatar: colour from a hash of the name, initials from the name (3971-4017).
- [ ] 01-037 Hover on the hash cell puts the hash in the hint bar (1005-1009, 2298, handled in `ui.rs:1043`).
- [ ] 01-038 Ongoing repository operation banner above the list (1274; `repo_ops.rs:379`).
- [ ] 01-039 Skeleton rows while the first page loads (1079-1080, 4314-4363).
- [x] 01-040 Failed load shows "cannot display commits" with a Retry button (1081-1090).
- [x] 01-041 Empty state text depends on state: opening workspace, add or select a repository, no matches, or no commits yet (1092-1111).
- [x] 01-042 Empty search result shows the count searched and a hint to clear the search (1102-1108).

Commit details (right dock, bottom dock, compact)
- [ ] 01-043 Right dock layout: commit summary above, a splitter, then the changed-files tree (1351-1421).
- [ ] 01-044 Right dock splitter: drag to resize; double-click resets to the default split (1424-1457, 1439-1443).
- [ ] 01-045 Right dock splitter keeps a minimum for the summary (5.5 rem) and for the file tree (6 rem) (82-95).
- [ ] 01-046 Bottom dock: a file tree on the left (34% of width, clamped to 250-420 px) and the patch or summary on the right (1551-1665).
- [ ] 01-047 Bottom dock becomes a single column when narrower than 560 px times UI scale (1510-1549).
- [ ] 01-048 Bottom dock height is resizable with a handle; double-click resets the height (504-533).
- [ ] 01-049 Details switch to the bottom dock automatically when the log plus details is narrower than 804 px times UI scale (138-139).
- [ ] 01-050 Compact mode: the details replace the log when the window is too narrow for side by side (140-141, 501-502).
- [ ] 01-051 Selecting a file in compact mode shows the file preview in place (144-152).
- [x] 01-052 Commit summary: subject, optional body, author, date, full commit id, parents (2466-2589).
- [ ] 01-053 Commit body: collapsed to two lines when long (over 32 characters or multi-line), with an expand chevron (2473-2528).
- [x] 01-054 Copy the full commit hash from the summary; a notice confirms the copy (2562-2581).
- [ ] 01-055 Date line tooltip shows the exact time (2550-2556).
- [x] 01-056 Parents line shows the short hashes of the parents (2584-2589).
- [ ] 01-057 Cherry-pick button in the summary; opens the cherry-pick dialog when allowed (2598-2611). Label is not translated (see Suspicions S14).
- [ ] 01-058 New branch button at this commit; only when the repository is writable (2613-2633, 2620-2631).
- [ ] 01-059 More commit actions menu in the summary (2634-2656).
- [x] 01-060 Containing branches and tags row: a summary such as "In 2 branches · 1 tag", expandable (2679-2771, summary 4098-4108).
- [ ] 01-061 "Checking containing branches" text while the lookup runs; "Not any branch or tag" when none (2687-2713).
- [ ] 01-062 Expanded ref badges; over 8 refs they move into a virtualized viewport (2773-2819).
- [x] 01-063 Ref badge click sets the branch filter to that ref; click again to clear it (2984-2998).
- [ ] 01-064 Remote tag badge click locates that tag (2988-2990).
- [ ] 01-065 Tag markers on tag badges, with an accessible name (2937-2944, 3000).
- [ ] 01-066 Ref wrapping is measured in the background and reflows when the width changes (2843-2919, 4186-4207).
- [ ] 01-067 Multi-commit header: "N commits selected" pill and a Net diff or Combined badge (1667-1706).
- [ ] 01-068 Compare two selected commits: opens the compare-revisions dialog (1708-1729, 1721-1727).
- [ ] 01-069 Batch cherry-pick button for the selection, enabled by the cherry-pick state (1731-1746).
- [ ] 01-070 More batch actions menu for the selection (1747-1767).
- [ ] 01-071 Selected commits list: collapsible card list with Show and Hide (1770-1839).
- [ ] 01-072 Each selected card: refs (first two), subject, author, time, copy short hash, and "Only" to focus that one commit (1875-2020).
- [ ] 01-073 Card list height is resizable; double-click resets it to 220 px (1841-1862, 1852-1854).

Changed files tree
- [ ] 01-074 Changed files as a folder tree, folders first; deep paths are capped at 64 components (5021-5042, 5028).
- [ ] 01-075 Click a folder to collapse or expand it (single click only) (2218-2223, 5086-5091).
- [ ] 01-076 Right-click a folder opens the folder menu for files under it (2224-2249).
- [x] 01-077 Click a file to select it and show its patch (2321-2345, handlers 2336-2344).
- [ ] 01-078 Double-click a file to expand the commit diff (2346-2347, 175-186).
- [ ] 01-079 Right-click a file opens the file menu for that commit (2355-2371).
- [ ] 01-080 Hovering a file shows its full location in the hint bar; renames show "old → new" (2269-2277, 2297-2299).
- [x] 01-081 Badge per file: status letter, or similarity for renames and copies (2232-2256 area; `change_badge` 4232-4255).
- [x] 01-082 Tooltip for renames and copies with the full path (2293-2295).
- [ ] 01-083 Merge commits: one header per parent with parent number, short hash, and count; click to collapse (2140-2185, 2178-2183).
- [ ] 01-084 Changed-files header: "Changed files" or "Combined changes", the file count, and a hint to click or double-click (1294-1349).
- [ ] 01-085 Hint text is hidden when the header is narrow (1335-1348, width 310 px or 260 px in Chinese).
- [ ] 01-086 Empty states for the tree: loading, failed, no net changes across commits, no changes in commit (2036-2056).
- [ ] 01-087 Very large trees (over 512 files) are built on a background thread and then swapped in (4612-4650, 5021).
- [ ] 01-088 Reveal a file in the tree: its folders expand and the row scrolls into view (4654-4676, 5077-5084).
- [ ] 01-089 Previous and next changed file, keyboard or buttons, scroll the tree to the file (3206-3236, 3424-3458).

Patch viewer and toolbar
- [x] 01-090 Commit patch shown inline with its own toolbar (3289-3311, 3360-3698).
- [x] 01-091 Unified or split view toggle; a separate setting is kept for the narrow preview (3562-3599, 3566-3570).
- [x] 01-092 Full-context toggle; disabled for combined non-contiguous multi-commit diffs (3551-3562, 3378-3382).
- [ ] 01-093 Whitespace controls: ignore whitespace and show whitespace, when there is room (3548-3550, 3731-3734).
- [ ] 01-094 Previous and next difference block buttons (↑ and ↓), wrapping around (3403-3423, 3062-3102).
- [x] 01-095 Previous and next changed file buttons with a "N / count" label (3424-3459).
- [ ] 01-096 Expand the inline diff into the full commit diff view (3528-3546, 3647-3660 for the way back).
- [ ] 01-097 Fullscreen full-file diff button (3661-3679).
- [ ] 01-098 Close the diff button; in the right dock it reads "Back to changed files" (3680-3695, label 3684-3688).
- [ ] 01-099 Compare with local working copy: opens a local compare tab (3601-3611, 3313-3347).
- [ ] 01-100 File history and blame button (3613-3620, 3349-3358).
- [ ] 01-101 Options menu for diff actions: compare local, file history, whitespace, show full file (3622-3645, 3700-3753).
- [ ] 01-102 Diff header: file status pill, commit count pill (net or combined), path, and block count or "Loading" (3472-3527).
- [ ] 01-103 Image files: an image preview is shown when the commits are contiguous; otherwise a message (3112-3117, 3367-3368).
- [x] 01-104 Loading state: the pending transfer summary, or "Loading diff" (3119-3125, 3193-3194).
- [x] 01-105 "No text diff for this file" state (3197-3198).
- [x] 01-106 Empty state when the diff is empty because whitespace is ignored (3195-3196).
- [ ] 01-107 Omitted-lines pill in the hunk header: "unchanged lines omitted"; click opens the fullscreen view at that line (7091-7122, 8258-8287, labels 9018-9039).
- [x] 01-108 Syntax colours from syntect, computed in the background; re-highlighted when the theme changes (4505-4538, 5974-6032).
- [x] 01-109 Changed words inside a changed line are highlighted (8585, 9312-9373).
- [ ] 01-110 Split view column headers show the left and right labels (3006-3060, 7350-7423).
- [ ] 01-111 Split view scrolls horizontally with Shift and wheel, trackpad sideways swipe, or the scrollbar thumb (7501-7554, 7425-7499, 5435-5474).
- [ ] 01-112 Overview ruler at the right edge shows changed blocks; click jumps to the nearest block (7556-7622).
- [ ] 01-113 Drag to select text in a pane (7727-7766, 5825-5922); the selection stays on one side in split view.
- [ ] 01-114 Double-click selects a word; triple-click selects a line (5842-5866).
- [ ] 01-115 Shift click extends the selection (5834-5839).
- [ ] 01-116 Drag near the top or bottom edge auto-scrolls the list (7736-7754).
- [ ] 01-117 Ctrl or Cmd plus A selects all code on the active side (6481-6511; used via `ui.rs:2311-2317`).
- [ ] 01-118 Right-click inside the diff opens a context menu with the selection; right-click outside clears the selection (7688-7719).
- [ ] 01-119 Copy the selection: removes the +, -, and space markers, and expands tabs to spaces (6360-6478; test 10410-10414).
- [ ] 01-120 Show-whitespace overlay: dots for spaces, arrows for tabs, and a tint on trailing whitespace (7999-8160).
- [ ] 01-121 Empty alignment cells have a diagonal hatch; each block's first row shows a coloured bar (6849-6876, 6674-6684).
- [ ] 01-122 Block action buttons in the gutter: left button for apply, revert, or unstage; right button for stage (5276-5348, 7184-7247). Callbacks come from other modules (see Unclear U8).
- [ ] 01-123 Alt click (Ctrl click on non-macOS) on a block action appends instead of replacing (5343-5345).
- [ ] 01-124 Lines longer than 4,096 bytes are cut for display and end with " …" (8437, 8488-8498).
- [ ] 01-125 Word highlight is skipped for lines longer than 2,048 bytes (8439, 9313-9318).
- [ ] 01-126 Diffs over 120,000 lines and 120,000 bytes are replaced with a "too many lines" message (8553-8556).
- [ ] 01-127 Patches over 96 KiB or with more than 2,048 newlines are parsed on a background thread; the view shows loading first (6113-6201).
- [ ] 01-128 Tab width from preferences, clamped to 1-16 (8446, 8558).
- [ ] 01-129 Unified view width follows the longest line, so the list scrolls horizontally (7908-7937, 8553-8817).
- [ ] 01-130 Fullscreen commit diff: same patch, same selection, and a line jump (3238-3270; `ui.rs:2165`).
- [ ] 01-131 Fullscreen view with no file selected shows "no file selected" (3243-3256).
- [ ] 01-132 Jump to a new-file line number in the patch, for fullscreen navigation (6274-6300, used by `ui.rs:2137`).

Loading, timing and state
- [ ] 01-133 Loading text and spinners appear only after 160 ms, to avoid flicker (4399-4432).
- [ ] 01-134 Keep the last complete view while the next selection loads ("holding") (4710-4728).
- [ ] 01-135 Keep scroll position per repository page, up to 8 pages (4550-4575).
- [ ] 01-136 Preferences saved when these change: details visibility, dock position, bottom height, right split, containing-refs expansion (392, 525, 1442, 1482, 2763).

## 4. UI

Layout is in one column: a tab strip and toolbar row on top, then one body. Heights are in rem or px, scaled by the UI scale (`ui_scale`, a percentage).

- Header row (187-483): height 2.1875 rem, padding 8 px, sidebar background, bottom border. Holds the tab strip (flex, scrolls sideways) and the toolbar buttons on the right. Opens and closes with the tabs; no dialog.
- Log meta row (915-991): height 1.75 rem, count text on the left, small buttons on the right. Shows only in the log view.
- Log header row (1012-1075): height 25 px, right-click opens the display menu. Hidden while there are no rows.
- Log rows (1115-1243): height 2.125 rem. Selected row has the active background and a left bar. Hover uses the hover colour.
- Branch column (131, 499): shown only when the window is at least 490 px times scale wide. Built elsewhere.
- Right dock (546-552): width from `HistoryDock::layout`. Separator sash is in `history/dock.rs`.
- Commit summary (2428-2662): padding 9 or 12 px. Height is 17 rem and capped at 50% in the right dock, or fixed by splitter ratio.
- Changed-files header (1309): height 1.9375 rem.
- File row (4258-4268): height 1.625 rem, indent 15 px per depth level, depth capped at 10.
- Multi-commit header (1667-1706): padding 8 px by 12 px, pills and buttons, wraps.
- Multi-commit list (1841-1873): header 1.95 rem; list height 220 px by default, resizable.
- Bottom details (1489-1665): height between 134 px and 640 px (clamped with the window height); left pane 34% of width, clamped 250-420 px.
- Patch toolbar (3360-3698): height 32 px inline, 38 px in other places. Buttons drop out as the width falls. Thresholds are in `CommitTools::for_width` (3773-3788): inline reserves 156 px, expanded 322 px, fullscreen 430 px.
- Diff gutter (8185-8226): action slot 26 px per button; line number columns set by `code_style`.
- Overview ruler (7556-7575): 14 px wide, at the right edge.
- Horizontal scrollbar for split view (7425-7499): height 12 px.
- Tooltips: used on almost every icon button (see Features).
- Dialogs and menus opened from here: commit menu (`MenuKind::Commit`, `Commits`, `CommitChangedDir`, `CommitChangedFile`, `CommitDiffOptions`, `HistoryScope`), dialogs for cherry-pick, batch cherry-pick, create branch, compare revisions, and file inspect (open functions are in other modules; calls at 1743, 1722, 2608, 2624, 3356).
- No confirmation step is in this file. Destructive actions are dispatched to other modules.

Open and close: the log is the default. Commit diff opens from a file click's second click, the Commit diff tab, or the expand button. It closes with the × button, with `close_diff` (2674), or by clicking the History tab (1-001).

## 5. Child processes and network

- Child processes: none. A search of the file for `Command`, `process`, and network calls finds nothing.
- Network: none.
- Background work (GPUI background executor, not OS processes):
  - Containing refs width measurement: `measure_containing_refs` at 2881, on a `Weak` cancel handle, in batches of 256 refs (4150).
  - Loading delay timer, 160 ms (4418-4431).
  - Syntax highlighting per file: `DiffSyntaxJob::run` at 5974, spawned at 4517. Stale results are dropped by a generation number (4514, 4521-4522).
  - Change tree build for more than 512 files: 4629-4632. The old tree is dropped on a background thread at 4737-4738.
  - Large patch parse: `PatchLoader` 6189-6192. Result is read back by `sync` (6195-6198).
- Syntax engine (`githalo::syntax::highlight_code_segments_for_theme`, lines 5987 and 6010) is in another module. Its limits are not verified here.
- Untrusted input guards inside this file:
  - Diff display lines capped at 4,096 bytes; cut only at a char boundary (8441-8456, 8491-8497).
  - Whole diff rejected above 120,000 lines and bytes (8553-8556).
  - Large patch moved off the UI thread above 96 KiB or 2,048 newlines (6113-6114).
  - Path components capped at 64 for tree building (5028).
  - Inline word diff capped at 2,048 bytes per line (9313-9318).
  - Tab width clamped to 1-16 (8446).
  - All string slicing uses `is_char_boundary` or `clamp_char_boundary` (5545-5551, 6370-6371, 8450-8451, 8492, 9217, 9225).
  - Diff header paths are used only for file-type detection, never opened (9087-9112).
  - Commit text, author, ref names, and paths are rendered as plain text, not as markup.
- Timeouts and output caps for git commands: not in this file (see Unclear U5).

## 6. State, threads, caches and files on disk

Files on disk: none written by this file directly. Preferences are written through `save_preferences` (`ui.rs:1084`), which is called from the points listed in Features 01-136.

Owner: `DesktopView` (`ui.rs`) owns `history_details: HistoryDetails` (431, 875), `history_dock` (433, 877), `main_tabs` (429, 873).

| Cache or state | Owner and line | Cap or rule |
|---|---|---|
| Visible commit indices and query | `LogViewCache` 4272, in `HistoryDetails.log_cache` | Reset when the commit page changes (4571-4574) |
| Commit graph | `LogViewCache.graph` 4277, built at 672-684 | One per commit page |
| Multi-selected row set | `LogViewCache.multi_rows` 4274 | Rebuilt on commit change (4821-4832) |
| Log scroll handles | `HistoryDetails.log_scrolls` 4475 | At most 8 pages (4561) |
| Frame snapshot (what details show) | `DetailFrame` 4368 | Cheap Arc clones (4383-4396) |
| Changed-files tree | `ChangeTree` 4967 (`changes`, `prepared_tree`) | Built inline up to 512 files, then in background (4618-4649) |
| Per-parent file order | `ChangeTree.parent_orders` 4974 | One per parent group |
| Containing refs layout | `ContainingRefLayout` 4281 | Rebuilt when width, font, or refs change (2861-2868) |
| Current parsed patch | `HistoryDetails.patch` 4468 (Rc) | Replaced on file, commit, or option change (4902-4926) |
| Background patch result | `PatchLoader.ready` 6121 | One pending job at a time (6176-6185) |
| Syntax output | `ParsedPatch.syntax` 6228 (RefCell) | Replaced when a newer generation finishes (4521-4525) |
| Diff selection and visible rows | `DiffSelection` 5617 | Visible rows cleared each paint (5623) |
| Horizontal scroll offset | `SplitHScroll` 5368 | Clamped to content width (5385-5399) |
| Loading timer | `LoadingDelay.timer` 4403 | Replaced on each request key (4413-4431) |
| File click for double-click | `HistoryDetails.file_click` 4458 | Cleared on any mouse down (176) |
| Pending file reveal | `HistoryDetails.file_location` 4473, `change_location` 4474 | Cleared on repo or selection change (4694-4701) |

Memory: each parsed patch holds the display text of every line, split cells (prefix, changed, suffix each as a `SharedString`), per-row meta, and a syntax copy. Parsing duplicates text per row (see Suspicions S5).

## 7. Suspicions (all unverified unless the evidence says otherwise)

Each item says where it is and why it might matter. None has been run or measured.

- S1 (performance). `multi_commit_scroll_list` clones every selected commit on each render (1884-1885). If a user selects many commits (for example with Select All at 832-859), this clones all of them per frame.
- S2 (performance). `update_async` copies the selected-commit list each refresh (4742-4746) and compares it with the previous list each frame (4747-4750). Cost grows with selection size.
- S3 (performance). For each visible diff row, per frame: `full_code()` allocates the whole line (6700, 8314 area), `merge_diff_highlights` builds a new run list (6724, 8329, 8338), and `tab_ranges` is cloned (8363, 6752). Nothing is cached between frames.
- S4 (performance). `select_all_for_side` (6481-6495) and `selected_text` (6360-6478) call `text_for_row`, which allocates a new `String` for every row, just to find the first and last non-empty row. On a 120,000-row diff this is many allocations per Select All.
- S5 (memory). `build_diff_syntax_template` copies the full text of every row (9165, 9171). The patch then holds the text twice (display and template).
- S6 (performance). `rebuild_rows` (5100-5143) rebuilds all rows and refills the row index (`fill` at 5104) on every folder click (5086-5097). Cost is linear in the file count.
- S7 (performance). Each visible commit row formats the exact date even when no tooltip is shown (1135), and formats the relative time (3927). Both run per frame.
- S8 (correctness risk). Parent-group file rows use a synthetic source index, `1_000_000 + group * 10_000 + file_index` (2120). That value is also used as a row element id (2285). It may collide if a group has 10,000 or more files, or if there are over a million regular rows. Unverified.
- S9 (behaviour). Diffs over the 120,000-line and 120,000-byte limit are replaced with a message, not shown partly (8553-8556). That may hide a diff the user wants to read. Intended, but worth a product decision.
- S10 (copy fidelity). Copy uses the display text. Tabs become spaces (test 10383-10414 asserts this). Lines over 4,096 bytes are cut and end with " …" (8488-8498), so a copied long line can be shorter than the file line. Intended by the display path, but a user copying code may not expect it.
- S11 (render side effect). `containing_refs_row` calls `observe_visible_tags` during render (2723-2725). If that call notifies the view, it could loop. Behaviour lives in `ui/tag_locations.rs:302`, not checked here.
- S12 (cache key). `PatchLoader::prepare_with` keys its result on the raw address of the `Arc` (6170-6176) together with request id, tab size, and locale. If an address is reused, a stale result could be returned. Low likelihood.
- S13 (assumption). Containing refs count uses `partition_point` (2717), which assumes refs are sorted with tags last. The sort happens elsewhere (`history::containing_refs`).
- S14 (i18n). Some labels are hard-coded English: "Cherry-pick" (1735), "Cherry-pick…" (2601), "Stash" and "Shelf" (325-326). Other labels use `tr!`.
- S15 (performance). `visible_commit_indices` lowercases the query each call (622), even on a cache hit. It also lowercases every subject and author on a cache miss (640-641), which allocates per commit. A per-page lowercase index would avoid this.
- S16 (performance). Right-click on a folder clones every changed file to filter it (2228-2234). Linear, on click only.
- S17 (display security). Commit subjects, author names, ref names, and file names are shown as plain text. The file does not check for bidi control characters (for example U+202E) that can make names look different from what they are. Unverified.
- S18 (diff header parsing). `extract_diff_header_path` (9087-9112) does not decode quoted C-style paths (escapes such as `\t` or octal bytes). The result is used for file-type detection only, so the effect is limited. Unverified.
- S19 (GPUI listener lifetime). Several `window.on_mouse_event` calls are made inside paint closures (7516, 7660, 7727, 7769). That is correct only if the framework clears listeners each frame. Unverified here.
- S20 (UI thread work). Patches under the background threshold are still parsed on the UI thread when a selection changes (4906-4910). The threshold is 96 KiB or 2,048 newlines. `large_patch` also scans the text on the UI thread (6114) each time.
- S21 (UI scale). `rem_size` is `16 * ui_scale / 100` (2850). If `ui_scale` can be 0, text sizes collapse. The valid range is not visible here.
- S22 (minor). The commit body is cloned on every render while expanded (2481).
- S23 (minor). The parent-group order lookup uses `parent_oid` as a key (5046-5055). Two groups with the same parent id would overwrite each other. Unverified; probably impossible for real merges.

## 8. Unclear

- U1. The value of `workspace.history_limit` and how `LoadMoreHistory` pages (920, 966-974). Defined in the workspace crate.
- U2. Format of `commit.date` for `after:` and `before:` (652-654). The code compares strings, so it only works if dates are in a sortable format.
- U3. Cost and size limits of `graph::Graph::from_commits` (681). In `history/` graph module, not in this slice.
- U4. Side effects of `observe_visible_tags` (2724). See S11.
- U5. Whether git diff output is capped before `PatchData::parse` (8550). The limits here apply after the diff is read, so any git-side cap is elsewhere.
- U6. Cost and limits of `highlight_code_segments_for_theme` (5987, 6010), in `githalo::syntax`.
- U7. Which keys map to the `LogSelect*`, `LogExtend*`, `LogCopy*` actions (1248-1268). Keymap is outside this file.
- U8. The callbacks behind `DiffBlockActions` (stage, revert, apply). They are supplied by daily, staging, or other modules. This file only draws them.
- U9. Valid range of `ui_scale` (S21).
- U10. Sorting guarantee for `commit.refs` (S13).
- U11. Whether the GPUI version used clears window listeners per frame (S19).
- U12. Which app `Panel` values reach `history()` (112-115, 157). Only the `ProjectFiles` case is handled here.
- U13. Whether `HistoryDock::layout` (546-548) enforces a minimum width for the log. Defined in `history/dock.rs`.
- U14. Exact behaviour of `commit_diff_column_labels` when a selected file is renamed in a combined diff (3006-3015). The code uses the previous path when known.

## 9. Coverage

| File | Lines | Last line read | Status |
|---|---|---|---|
| client/src/ui/history.rs | 10,425 | 10,425 | Read in full, in 18 chunks: 1-400, 401-1000, 1001-1600, 1601-2200, 2201-2800, 2801-3400, 3401-4000, 4001-4600, 4601-5200, 5201-5800, 5801-6400, 6401-7000, 7001-7600, 7601-8200, 8201-8800, 8801-9400, 9401-10000, 10001-10425 |

Also consulted with grep only (not part of the manifest, listed for callers): the sibling modules under `client/src/ui/history/`, and the callers listed in section 2.

Not fully read: none.

Feature count: 136 (IDs 01-001 to 01-136).
