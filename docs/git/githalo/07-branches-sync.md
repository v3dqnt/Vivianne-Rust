# 07 Branches, tags and sync review (GitHalo survey)

Slice 07 of the GitHalo survey. Source root: `C:/Users/v3dqn/Work/0901/githalo`.
Paths below are relative to that root unless marked absolute.
Scope: branch and tag tree, branch and tag context menus, pull/push/fetch review (sync picker), tag location markers, and repo-operation dialogs and banners that the branch tree opens (merge, revert, reset, tag, rename, delete, conflicts, rollback, amend).

Manifest files (all read in full):
- `client/src/ui/branches.rs` (4159 lines)
- `client/src/ui/repo_ops.rs` (3174 lines)
- `client/src/ui/sync_review.rs` (791 lines)
- `client/src/ui/tag_locations.rs` (907 lines)

Cross-slice owners (not read in this slice, only referenced):
- `client/src/ui/operations.rs` (slice 09): `prepare_remote` (925), `prepare_remote_for_branch` (934), `open_branch_form` (576), `open_set_upstream_dialog` (700), `confirm_git_review` (1126). Also `ReviewDialog` (imported at `sync_review.rs:4`).
- `client/src/ui/navigation.rs` (slice not listed here): `dock_branch_tree` (195), `swap_branch_position` (198).
- `client/src/ui.rs`: key bindings (330-332), drag move handler (4159-4163), drag end (3638-3649), `begin_frame` call (3966), `sync_branches_panel` callers (726, 2488).
- `client/src/branch_ops/tag_locations.rs` (slice 14): `read_remote_tags` (97-135), `RemoteTags::parse` (176-200), `local_projection` (241), `same_entries` (170), `tag_source` (66).
- `client/src/i18n.rs` (preferences): show flags (511-512, 628-629), `repo_favorites` (519), save format (986, 1067-1073).
- `client/locales/en-US.ftl`: English strings for every `tr!` key (see note in section 4).

## 1. What this slice does

The slice is the branch and tag browser of GitHalo and the sync review that sits on top of it.

- A tree of HEAD, all branches, local branches (optionally grouped by directory), remote branches (grouped by remote), and tags (local plus tags only seen on a remote).
- Two places show the tree: a resizable drawer at the bottom of the Repositories sidebar, and a standalone column left of the log. The tree can be filtered by a search box, by favorites, and by a log filter.
- Clicking a row filters the log to that ref or jumps to its commit, depending on a setting. Right-click opens a context menu for each kind of row.
- The sync picker reviews a pull or push for a whole repository: a table of branches with incoming or outgoing counts, a preview of the chosen branch, and a confirm button.
- Tag markers show whether each local tag matches the same tag on a chosen remote. The remote is checked on demand or automatically when the tags are visible, with a cache.
- `repo_ops.rs` holds the dialogs and banners for operations started from this tree and from the commit panel: undo commit, reset, revert, merge, abort merge/revert, create/delete tag, create/rename/delete branch, conflict resolution, rollback, and amend.

The slice does not run git itself. It builds `RepoOpAction`, `DailyAction` and `Action` values and dispatches them (section 5). The git work happens in the workspace and engine code of other slices.

```mermaid
flowchart TD
  subgraph BR["branches.rs"]
    SNAP["BranchSnapshot (engine)"] --> CACHE["cached_branch_tree_rows 932"]
    CACHE --> BUILD["build_tree 384 and flatten_* 643-844"]
    BUILD --> ROWS["TreeRows and BranchTreeRow 34, 213"]
    ROWS --> DRAW["drawer 1222 and column 1282"]
    DRAW --> HDR["header bar 1341"]
    DRAW --> BODY["tree body 1624"]
    BODY --> RENDER["render_branch_row 3243"]
    RENDER --> CLICK["handle_branch_row_click 1127"]
    RENDER --> MENU["item menus 2020 and settings menu 1847"]
    MENU --> DIALOGS["checkout remote, checkout and rebase, delete remote 2911-3190"]
  end
  subgraph RO["repo_ops.rs"]
    BANNERS["merge and revert banners 393-1084"]
    DLG["reset, revert, merge, tag, branch, conflict, rollback, amend dialogs 1086-3095"]
  end
  subgraph SR["sync_review.rs"]
    PICK["open_branch_sync 132 and picker state 39-109"]
    PANEL["branch_sync_dialog 373-743"]
  end
  subgraph TL["tag_locations.rs"]
    STATE["TagLocations state 49-63"]
    MARK["marker 160-243 and tag controls 657-763"]
    CHECK["check_remote_tags 511-611"]
    PROJ["project_remote_tags 474-509"]
  end
  CLICK -->|"Action, DailyAction, RepoOpAction"| ENGINE["workspace dispatch (other slices)"]
  MENU --> ENGINE
  DLG --> ENGINE
  PANEL --> ENGINE
  CHECK -->|"read_remote_tags (engine)"| GIT["git ls-remote --tags (engine, 15 s)"]
  STATE --> MARK
  MARK --> RENDER
  STATE --> CHECK
  CHECK --> PROJ
  PICK --> PANEL
```

## 2. Files

### 2.1 `client/src/ui/branches.rs` (4159 lines)

Purpose: the branch and tag tree (drawer and column), its header buttons, its row rendering, the row and settings context menus, and the small dialogs for checkout-remote, delete-remote and checkout-and-rebase.

Main items:
- 29-31: width constants. Default 232, min 186, max 400.
- 34-67: `TreeRows`. Flat row list plus a key-to-index map. `shows_tags` (45) checks the tags section is expanded and visible. `build` (54) builds the rows.
- 69-83: `BranchesTreeCache`. Cached rows, last snapshot (Arc), query, view flags, favorites copy, extra remote-only tags (weak), pending background job token.
- 87-92: `SavedBranchRows`. Render-only copy of a worktree's tree, kept per worktree for switching back.
- 94-106: `BranchesPanelUi`. Recent trees (deque), focus, search field entity, scroll handle, collapsed set, selected row key, width, drag state, current worktree.
- 110-113: `drawer_height`. Clamps the drawer height to the window: viewport minus 336 scaled px, with a floor of 86 scaled px.
- 116-139: `BranchesPanelUi::new`. Creates the search field and subscribes to its change event to scroll to the top.
- 141-146: `panel_width`. Clamps the standalone column width to 42% of the available width and to min/max.
- 149-187: `BranchMenuTarget`. Context-menu targets: Head, Local, Remote, Tag, RemoteRoot.
- 189-210: `CheckoutRemoteForm`, `DeleteRemoteBranchDialog`, `CheckoutAndRebaseDialog` structs.
- 212-280: `BranchTreeRow`. Row kinds: Head, AllBranches, Section, Folder, LocalBranch, RemoteBranch, RemoteTag, Tag. `key` (283-294) gives the stable key used for selection and collapse.
- 297-331: `DirNode`. Directory tree used for grouping by directory. `insert` (314) splits paths into up to 48 segments.
- 334-366: `LocalEntry`, `RemoteEntryItem`, `TagEntryItem`. Intermediate items.
- 368-382: `TreeBuildOptions`, `build_branch_tree_rows`. Public builder used by tests and by "collapse all" (1950).
- 384-641: `build_tree`. Builds head row, all-branches row, local section (433-498), remote section grouped by remote (501-566), tags section (569-638), and remote-only tags appended after local tags (629-636).
- 643-844: `flatten_local_dir`, `flatten_remote_dir`, `flatten_tag_dir`. Order: current and favorite first, then subfolders, then the rest, each alphabetical (655-665, 728-738, 793-803).
- 846-852: `short_branch_display`. Strips `refs/heads/`, `refs/remotes/`, `refs/tags/`.
- 855-925: `sync_branches_panel`. Runs when the worktree changes. Saves the old tree in `recent` (up to 8), restores the saved tree for a worktree when there is one, and clears the search (919-923).
- 927-930: `branch_tree_pending`. True while the remote-only tag list is rebuilding or a tree is building.
- 932-1077: `cached_branch_tree_rows`. Returns cached rows when nothing changed. Builds synchronously when total entries are 512 or fewer. Otherwise builds on a background thread with a 35 ms debounce for a non-empty query, and publishes only if the query is still current (1041-1056, 1058-1074).
- 1079-1086: `active_branch_snapshot`. Returns the branch snapshot only when it matches the active worktree.
- 1088-1090: `toggle_branches_panel`. Calls `swap_branch_position` (navigation.rs:198).
- 1092-1108: `toggle_favorite_ref`. Adds or removes a favorite for the selected repo, keyed by repo id and path revision. Saves preferences.
- 1110-1125: `jump_to_commit_oid`. Selects and centers the commit if it is in the loaded log. Otherwise it clears a branch filter and shows a notice, or shows a notice that the commit is outside loaded history.
- 1127-1214: `handle_branch_row_click`. Click behaviour per row kind (section 3). Opens the Repositories panel first for non-section rows.
- 1216-1219: `selected_branch_row`. Finds the selected row by key.
- 1222-1279: `sidebar_branches_drawer`. The bottom drawer in the Repositories sidebar. Splitter (1263-1275), header, body.
- 1282-1321: `branches_panel`. The standalone column left of the log.
- 1323-1339: `branches_sash`. Drag handle for the column width.
- 1341-1622: `branches_header_bar`. Header buttons: new branch, compare, favorite, settings, dock or expand, hide (1341-1622). Button availability uses `ButtonAvailability` (1359-1389).
- 1624-1762: `branches_tree_body`. Search field, favorites banner, list (uniform list), empty and loading states, F2/Delete key actions.
- 1764-1786: `trigger_rename_selected_branch`. F2 for a local branch row.
- 1788-1844: `trigger_delete_selected_branch`. Delete key for local, remote or tag rows.
- 1847-2017: `branch_tree_settings_menu`. The gear menu: group, show tags, favorites only, click mode, expand all, collapse all, delete selected, clear filter, refresh.
- 2020-2909: `branch_tree_item_menu`. Context menu per target kind.
- 2911-2940: `open_checkout_remote_dialog`. Opens the form with a suggested local name.
- 2942-2977: `checkout_remote_dialog`. Local name field and track button.
- 2979-3006: `submit_checkout_remote`. Requires the active worktree to match. Dispatches `RepoOpAction::CheckoutRemoteBranch`.
- 3008-3025: `open_delete_remote_branch_dialog`.
- 3027-3085: `delete_remote_branch_dialog`. Confirmation dialog. Dispatches `RepoOpAction::DeleteRemoteBranch`.
- 3087-3110: `open_checkout_and_rebase_dialog`.
- 3112-3170: `checkout_and_rebase_dialog`. Autostash checkbox.
- 3172-3190: `submit_checkout_and_rebase`. Dispatches `RepoOpAction::CheckoutAndRebase`.
- 3193-3232: `menu_item_shortcut`. Menu item with a right-aligned shortcut label. Records a 27 px menu row height (3202).
- 3234-3241: `BranchRowCtx`. Per-row render context.
- 3243-3889: `render_branch_row`. Renders each row kind, with click and right-click handlers.
- 3891-3935: `local_branch_sync_pill`. The clickable "down N" and "up N" pills on local rows.
- 3937-4159: tests. `make_tree_repo` (3966-4003) creates a bare origin and a local repo with branches, a tag and pushes. Tests cover drawer height (3947-3953), tag check rules (4006-4031), grouping and priority (4034-4083), search (4086-4129), favorites-only (4132-4158).

Callers (grep):
- `sync_branches_panel`: `client/src/ui.rs:726, 2488`.
- `cached_branch_tree_rows`: `branches.rs:1229, 1285`.
- `sidebar_branches_drawer`: `client/src/ui/sidebar.rs:2040`.
- `branches_panel`: `client/src/ui/history.rs:499`.
- `short_branch_display`: `history.rs:35, 865`, `branches.rs:1504, 2121, 2516`.
- `toggle_branches_panel`: `toolbar/actions.rs:182`, `ui.rs:4139`, `branches.rs:1601`.
- `observe_visible_tags`: `branches.rs:1702`, `history.rs:2724`.
- `tag_controls`: `branches.rs:3423`, `history.rs:2756`.
- `handle_branch_row_click`: `branches.rs:3318, 3384, 3428, 3496, 3690, 3763, 3810, 3860`.
- `branch_tree_item_menu`: `overlay.rs:1577` (via `MenuKind::BranchTreeItem`).
- `branch_tree_settings_menu`: `overlay.rs:1578`.
- `tag_remote_menu`: `overlay.rs:1579`.
- `checkout_remote_dialog`, `delete_remote_branch_dialog`, `checkout_and_rebase_dialog`: `overlay.rs:2663, 2669, 2675`.
- `open_create_branch_at_dialog`: `branches.rs:1488, 2159, 2556, 2762`, `cherry_pick.rs:295`, `history.rs:2624`.
- `open_merge_dialog`: `operations.rs:428`, `worktrees.rs:544`, `branches.rs:2263, 2636`.
- `open_rebase_dialog`: `rebase.rs:117` (defined there), `branches.rs:2253, 2622`.
- `open_delete_tag_dialog`: `admin.rs:3240`, `cherry_pick.rs:346`, `branches.rs:1842, 2897`.
- `open_compare_revisions_labeled`: `admin.rs:1457`, `worktrees.rs:519`, `branches.rs:1517, 2211, 2577, 2780`.
- `open_compare_working_tree_dialog` (admin.rs:1494): `branches.rs:2231, 2597, 2800`.

### 2.2 `client/src/ui/repo_ops.rs` (3174 lines)

Purpose: dialogs and banners for repository operations. These are merge, revert, reset, undo commit, tag create and delete, branch create at commit, rename and delete, conflict resolution, rollback, and amend. Each dialog shows a preview and dispatches a `RepoOpAction` on confirm.

Main items:
- 28-116: dialog state structs. `UndoCommitDialog` (28), `ResetDialog` (34), `RevertDialog` (40), `MergeDialog` (46), `TagForm` (52), `DeleteTagDialog` (60), `BranchAtForm` (65), `RenameBranchForm` (74), `DeleteBranchForm` (82), `ResolveConflictDialog` (89, with debounce task and count), `RollbackDialog` (101), `AmendDialog` (107).
- 119-121: `dispatch_repo_op`. Wraps `Action::RepoOp`.
- 123-137: `active_merge`, `active_revert`. Return the status only when it belongs to the active worktree.
- 139-144: `has_ongoing_operation`. Cherry-pick, merge, revert or rebase in progress.
- 146-152: `can_start_repo_op`. No loading, no failed state, and the repo operation is idle.
- 154-159: `repo_operation_idle`. Writable, not preparing, no ongoing operation.
- 161-183: `open_undo_commit_dialog`.
- 185-207: `open_reset_dialog`. Opens the dialog and dispatches `RepoOpAction::PrepareReset` (206).
- 209-231: `open_revert_dialog`. Dispatches `PrepareRevert` (230).
- 233-255: `open_merge_dialog`. Dispatches `PrepareMerge` (254).
- 257-297: `open_create_tag_dialog`. Name and optional message fields.
- 299-327: `open_create_branch_at_dialog`.
- 329-354: `open_rename_branch_dialog`.
- 356-377: `open_delete_branch_dialog`.
- 379-391: `ongoing_operation_banner`, `commit_panel_ongoing_banner`. Pick the first in-progress banner in the order cherry-pick, merge, revert, rebase.
- 393-592: `merge_banner`. Conflict count pill, view conflicts (opens the commit panel), refresh state, complete merge (only with no conflicts), abort (opens confirm).
- 594-809: `revert_banner`. Same as merge, plus empty-revert handling and continue.
- 811-887: `conflict_file_rows`. Up to 6 conflicted files with Resolve and Mark Resolved buttons. More than 6 shows a "more files" line (879-886).
- 889-980: `commit_panel_merge_banner`. Compact version in the commit panel.
- 982-1084: `commit_panel_revert_banner`.
- 1086-1146: `undo_commit_dialog`. Soft reset warning. Dispatches `UndoLastCommit`.
- 1148-1377: `reset_dialog`. Preview with branch, commit, author and date. Mode buttons (soft, mixed, hard, keep). Hard mode shows a warning with the dirty file count. Confirm dispatches `ExecuteReset`.
- 1379-1583: `revert_dialog`. Mainline parent buttons for merge commits. Confirm dispatches `ExecuteRevert`.
- 1585-1774: `merge_dialog`. Shows source, relation (already up to date, fast-forward, three-way), and the four strategies. Confirm dispatches `ExecuteMerge`.
- 1776-1827: `abort_merge_dialog`. Dispatches `AbortMerge`.
- 1829-1884: `abort_revert_dialog`. Dispatches `AbortRevert`.
- 1886-1949: `open_delete_tag_dialog`, `delete_tag_dialog`. Dispatches `DeleteTag`.
- 1951-1980: `create_tag_dialog`.
- 1982-2013: `submit_create_tag`. Name required. Message is optional. Dispatches `CreateTag`.
- 2015-2081: `create_branch_at_dialog`. Checkout checkbox changes the button label.
- 2083-2113: `submit_create_branch_at`. Dispatches `CreateBranchAt`.
- 2115-2148: `rename_branch_dialog`.
- 2150-2179: `submit_rename_branch`. Dispatches `RenameBranch`.
- 2181-2268: `delete_branch_dialog`. Force checkbox. Dispatches `DeleteBranch` with `force`.
- 2270-2303: `schedule_conflict_count`. Recounts unresolved blocks in the custom editor 45 ms after an edit, on a background thread. A generation number drops stale results (2283-2301).
- 2305-2342: `open_resolve_conflict_dialog`. Subscribes to editor changes, opens the dialog and dispatches `OpenConflict`.
- 2344-2377: `open_rollback_dialog`, `open_rollback_files_dialog`. Confirm dialog for discarding one or many files.
- 2380-2412: `open_amend_dialog`.
- 2414-2779: `resolve_conflict_dialog`. Three panes (ancestor on toggle, yours, theirs). Accept yours or theirs, keep both (two orders, shown only for text), custom editor with block buttons, unresolved count, save result.
- 2781-2992: `rollback_dialog`. Text describes the effect per change kind. Lists up to 120 files. Confirm dispatches `RollbackFile` or `RollbackFiles`.
- 2994-3095: `amend_dialog`. Shows target branch, previous head, included changes, message, and a notice when hooks are skipped. Dispatches `AmendCommit`.
- 3098-3156: `conflict_pane`. A scrollable pane for one conflict side (3106-3132).
- 3158-3170: `short_branch_label`. Branch name, or "Detached HEAD (commit)".
- 3172-3174: `short_oid`. First 8 characters.

Callers (grep):
- `open_reset_dialog`: `cherry_pick.rs:219`.
- `open_revert_dialog`: `cherry_pick.rs:208`, `open_batch_revert_dialog` (cherry_pick.rs:455).
- `open_undo_commit_dialog`: `cherry_pick.rs:243`.
- `open_create_tag_dialog`: `app_menu.rs:820`, `cherry_pick.rs:311`, `toolbar/actions.rs:108`.
- `open_create_branch_at_dialog`: `cherry_pick.rs:295`, `history.rs:2624`.
- `open_rename_branch_dialog`, `open_delete_branch_dialog`: `operations.rs:541, 563`.
- `open_resolve_conflict_dialog`: `daily.rs:4307`, `cherry_pick.rs:1211`, `repo_ops.rs:859`.
- `open_rollback_dialog`, `open_rollback_files_dialog`: `daily.rs:1720, 3215, 3448, 4417`.
- `open_amend_dialog`: `daily.rs:1512`.
- `ongoing_operation_banner`: `history.rs:1274`. `commit_panel_ongoing_banner`: `daily.rs:1879`.
- `conflict_file_rows`: `rebase.rs:382`, `repo_ops.rs:574, 791`.
- `can_start_repo_op`: `branches.rs:2026, 3117, 3173`, `cherry_pick.rs:62`.
- Dialog renderers are called from `overlay.rs` (2585-2711).

### 2.3 `client/src/ui/sync_review.rs` (791 lines)

Purpose: the sync picker. It opens from a repository total (ahead or behind counts), shows branches that can be pulled or pushed, and previews the chosen one.

Main items:
- 22-25: constants. 5 visible rows max, 35 px row height, 75 px count column, 12 px scrollbar.
- 27-32: `count_label`. "Incoming" or "Outgoing".
- 34-37: `Matches`. Filtered indices and the commit total for the query.
- 39-48: `BranchPicker`. Summary snapshot, direction, selected index, search field, matches, filter task, scroll state, scrollbar.
- 50-67: `kind_for`. Builds the confirm kind for pull (strategy, branch) or push (force-with-lease false).
- 69-109: `BranchPicker` methods. `reset_scroll` (70), `selected` (75), `can_confirm` (79-102), `indices` (104).
- 111-129: `filter_branches`. Matches name or destination label, and sums commit counts.
- 132-212: `open_branch_sync`. Creates the picker, subscribes to search changes (145-189, 70 ms debounce), opens the dialog, and selects the direction.
- 214-241: `choose_sync_direction`. Switches pull or push. Auto-selects when there is exactly one candidate (236-238).
- 243-274: `select_sync_branch`. Selects a row and dispatches `PrepareBranchSync` unless the branch is taken elsewhere or a push has diverged (265-272).
- 276-371: `sync_table_row`. One row: name, current and taken pills, destination, count with an arrow, tooltip for long names (305-307).
- 373-743: `branch_sync_dialog`. Header with pull and push tabs, search field (shown when there are more than 5 candidates), counts line, table, details box, footer with strategy buttons, selection text, cancel and confirm.
- 746-791: `sync_strategies`. Fast-forward only, merge, rebase buttons for a pull into the current branch.

Callers (grep):
- `open_branch_sync`: `client/src/ui/repo_tabs.rs:782`.
- `branch_sync_dialog`: `overlay.rs:2534`.
- `can_confirm`: `sync_review.rs:385`, `operations.rs:1137` (`confirm_git_review`).

### 2.4 `client/src/ui/tag_locations.rs` (907 lines)

Purpose: tag location markers. It compares local tags with one chosen remote, keeps a short-lived cache of the remote result, and projects the remote-only tags into the tree.

Main items:
- 27-29: constants. `MAX_AGE` 300 s. `VISIBLE_DELAY` 250 ms. `MAX_SAVED_BYTES` 64 MiB.
- 31-37: `Checked`. Remote tag list (Arc), time of check, invalidated names, time text.
- 39-46: `Saved`. Cache entry for a source and remote, kept for revisits.
- 48-63: `TagLocations`. Current snapshot, remote name, remembered remote per worktree (32 entries), recent saves (8), checked result, remote-only projection, last failure, visibility cell, wake timer, request and projection tokens, progress flag, pushed tag.
- 65-78: `default_remote`. Keeps the previous choice, else `origin`, else the only remote. Never guesses between several remotes.
- 80-148: `TagLocations` methods. `begin_frame` (81), `leave` (85-124) saves the state and evicts beyond 8 entries or 64 MiB, `stale` (126-132), `auto_delay` (134-148).
- 150-158: `has_remote`, `rebuilding_remote_only`.
- 160-243: `marker`. Returns the marker for a tag: both match (TagBoth), differ (TagDifferent), local only (TagLocal), remote only (TagRemote), or unknown or in progress.
- 246-253: `failure`. Text for each `TagReadError`.
- 255-297: `TagMarker`. `accessible` (261) builds the screen-reader text. `render` (265) draws the icon with a 300 ms tooltip.
- 299-331: `observe_visible_tags`. Arms at most one timer when tags are visible, with `auto_delay`, then checks the remote if the window is active and no fetch is running (318-327).
- 333-427: `sync_tag_locations`. Runs each frame. Handles a finished fetch, a finished tag push (invalidates the affected remote), a snapshot change, and a worktree change (chooses the remote).
- 429-472: `set_tag_remote`. Changes the remote, restores a saved cache when the source matches (446-466), and checks the remote when asked.
- 474-509: `project_remote_tags`. Builds the remote-only projection on a background thread, cancelled by a weak token.
- 511-611: `check_remote_tags`. The remote check. Progress shows after 160 ms (531-543). Reads with a 40 ms debounce (550-575). Reuses the prior projection when the tag entries are the same (556-565). Publishes on the UI thread.
- 613-655: `tag_remote_menu`. Lists the tag remotes with a check mark on the current one. Choosing one checks it if stale.
- 657-763: `tag_controls`. The remote menu button (only with more than one remote) and the check button. The check button is hidden in the detail pill when the drawer or column is open and the cache is fresh.
- 765-789: `locate_remote_tag`. Jumps to a remote-only tag's commit when the cache is fresh, otherwise shows a notice.
- 792-820: `FocusTag`. Keeps one focus stop per visible tag row. Shows the hint on keyboard focus only.
- 822-842: `keyboard_hint`.
- 844-907: tests. Cold reads, expired reads, debounce, back-off after failure, remote choice.

Callers (grep):
- `sync_tag_locations`: `branches.rs:861`.
- `rebuilding_remote_only`: `branches.rs:928, 942`.
- `marker`: `branches.rs:3795, 3833`, `history.rs:2938`.
- `keyboard_hint`: `branches.rs:3813, 3886`, `history.rs:3000`.
- `locate_remote_tag`: `branches.rs:1148`, `history.rs:2989`.
- `check_remote_tags`: `tag_locations.rs:327, 416, 469, 648, 758`, `branches.rs` none directly.
- `begin_frame` (tag_locations): `ui.rs:3966`. Note that `image_diff.rs:125` has its own `begin_frame` with a different signature.
- `tag_remote_menu`: `overlay.rs:1579`.
- `tag_controls`: `branches.rs:3423`, `history.rs:2756`.

## 3. Features

Each line is one behaviour. Menu and button labels are the English text from `client/locales/en-US.ftl`. Keys are in the source as `tr!` or `tr_format!`; the English is the ftl value.

### 3.1 Branch tree: drawer, column and header (branches.rs)

- [ ] 07-001 Open the Branches & Tags drawer at the bottom of the Repositories sidebar, shown when the drawer flag is on (branches.rs:1222-1279; i18n.rs:629 default true)
- [ ] 07-002 Resize the drawer by dragging its top splitter; the drag is clamped to 140-460 px (branches.rs:1263-1273; ui.rs:4162-4163)
- [ ] 07-003 Double-click the drawer splitter to reset its height to 302 px and save it (branches.rs:1266-1268)
- [ ] 07-004 The drawer height is clamped so the window keeps room for the repository list; this does not overwrite the saved height (branches.rs:110-113, 1248-1252; test 3947-3953)
- [ ] 07-005 Open the standalone Branches column left of the log (branches.rs:1282-1321; history.rs:499); from the drawer header button (branches.rs:1592-1604), the toolbar (toolbar/actions.rs:182) or the menu (ui.rs:4139)
- [ ] 07-006 Resize the standalone column by dragging its right edge; width is 186-400 px and at most 42% of the available width (branches.rs:141-146, 1323-1339; ui.rs:4159-4160)
- [ ] 07-007 Dock the standalone column back into the sidebar drawer from its header button (branches.rs:1588-1590; navigation.rs:195-196)
- [ ] 07-008 Hide the branches drawer and column with the header close button; both flags are cleared and saved (branches.rs:1614-1620)
- [ ] 07-009 Search branches and tags by name; the query is trimmed and matched case-insensitively (branches.rs:389, 444, 510, 579)
- [ ] 07-010 Search reveals matching tags even when Show Tags is off (branches.rs:569-570, 603-606; test 4114-4128)
- [ ] 07-011 While a search is active, collapsed sections and folders open so matches show (branches.rs:477, 527, 542, 608)
- [ ] 07-012 Changing the search text scrolls the list back to the top (branches.rs:119-125)
- [ ] 07-013 The search box clears when the active worktree changes (branches.rs:919-923)
- [ ] 07-014 No-match message "No matching branches or tags" when a search has no results (branches.rs:1683-1686)
- [ ] 07-015 HEAD row, labelled "HEAD (Current Branch)", shows the branch name, or a short commit id when detached (branches.rs:413-419, 394-407, 3280-3305)
- [ ] 07-016 Click HEAD in Filter mode: sets the log filter to HEAD, or jumps to HEAD when that filter is already set (branches.rs:1159-1168)
- [ ] 07-017 Click HEAD in Navigate mode: jumps the log to the HEAD commit (branches.rs:1169-1174)
- [ ] 07-018 Right-click HEAD: New Branch from current, Show All Branches in Log, Jump to HEAD in Log (branches.rs:2020-2068, 3326-3337)
- [ ] 07-019 "All Branches" row clears the log branch filter (branches.rs:1177-1183, 3344-3388)
- [ ] 07-020 Section rows Local, Remote and Tags show a count; click toggles collapse (branches.rs:478-484, 525-534, 609-615, 1150-1158)
- [ ] 07-021 Right-click the Remote section: Manage Remotes… and Fetch All Remotes (branches.rs:3431-3457, 2072-2100)
- [ ] 07-022 One folder row per remote, with count; click toggles it (branches.rs:541-550, 3459-3498)
- [ ] 07-023 Right-click a remote folder: Manage Remote '<name>' / Remotes… (branches.rs:3499-3525, 2072-2088)
- [ ] 07-024 Group by Directory toggle in the settings menu; nested folders with counts, click to collapse or expand (branches.rs:1855-1862, 685-699, 754-768, 817-831)
- [ ] 07-025 Without grouping, branches show as a flat list (branches.rs:493, 559, 624)
- [ ] 07-026 Local order: current branch and favourites first, then folders, then the rest, each alphabetical (branches.rs:655-684)
- [ ] 07-027 Remote and tag order: favourites first, then the rest, each alphabetical (branches.rs:728-753, 793-816)
- [ ] 07-028 Show Tags toggle in the settings menu (branches.rs:1867-1880, 569)
- [ ] 07-029 Tags section header shows a count and, when a tag remote exists, the remote menu and check button (branches.rs:3421-3424; tag_locations.rs:657-763)
- [ ] 07-030 Tags that exist only on a remote appear as RemoteTag rows after the local tags (branches.rs:629-636, 3794-3814)
- [ ] 07-031 Click a branch or tag row in Filter mode: sets the log filter to that ref; click the active filter again to clear it (branches.rs:1194-1212)
- [ ] 07-032 Click a branch or tag row in Navigate mode: jumps the log to its commit (branches.rs:1208-1210)
- [ ] 07-033 Double-click (click count 2 or more) a branch or tag row: jumps to its commit, in either mode (branches.rs:1196-1199)
- [ ] 07-034 Settings menu: "Filter Log on Branch Selection" and "Navigate Log on Branch Selection" as a choice with a check mark (branches.rs:1897-1926)
- [ ] 07-035 Star button in the header: when a branch is selected, adds or removes it from favourites; with no selection it toggles the favourites-only view (branches.rs:1530-1562)
- [ ] 07-036 The star button shows a filled warning-coloured star when the selection is a favourite or favourites-only is on (branches.rs:1540-1552, 1548-1551)
- [ ] 07-037 Favourites-only view shows a "Favorites only" banner with a × to clear it (branches.rs:1639-1673, 1885-1895)
- [ ] 07-038 Add or remove a favourite from the row menu (branches.rs:2432-2444, 2692-2705, 2846-2859)
- [ ] 07-039 Favourites are kept per repository (branches.rs:1092-1108, 868-872; i18n.rs:519, 986)
- [ ] 07-040 New branch button in the header: opens Create Branch at HEAD, or Create Branch at the selected commit (branches.rs:1476-1499; enabled rule 1350-1362)
- [ ] 07-041 Compare button in the header: compares HEAD with the selected non-current branch, remote branch or tag (branches.rs:1372-1390, 1506-1528)
- [ ] 07-042 Gear button opens "Branch View Options & Actions" (branches.rs:1564-1578)
- [ ] 07-043 Settings: Expand All Directories and Collapse All Directories (branches.rs:1929-1973); collapse-all builds the full tree on the UI thread (branches.rs:1950-1960)
- [ ] 07-044 Settings: Delete Selected Branch or Tag…, only for a writable repo with a branch selected (branches.rs:1974-1991)
- [ ] 07-045 Settings: Clear Active Branch Filter, only when a filter is set (branches.rs:1992-2004)
- [ ] 07-046 Settings: Refresh Branches reloads branch data (branches.rs:2005-2015)
- [ ] 07-047 F2 renames the selected local branch (branches.rs:1764-1786, 2466; binding ui.rs:330)
- [ ] 07-048 Delete or Backspace deletes the selected local branch, remote branch or tag (branches.rs:1788-1844; bindings ui.rs:331-332)
- [ ] 07-049 Rows take keyboard focus (tab stop) and show a focus ring (branches.rs:3259-3277, 3838-3840, 3799-3803)
- [ ] 07-050 Selection is kept by row key; right-click also selects the row (branches.rs:1216-1219, 3326, 3438, 3698, 3771, 3868)
- [ ] 07-051 Header buttons show tooltips; disabled ones are dimmed; while checking, the button shows accessible text instead of a tooltip (branches.rs:1412-1456)
- [ ] 07-052 Clicks are ignored while the tree is rebuilding (branches.rs:1134-1136)
- [ ] 07-053 A click on a non-section row first switches the sidebar to the Repositories panel (branches.rs:1138-1144)
- [ ] 07-054 Tree body shows "Select a repository" when none is selected (branches.rs:1675-1676)
- [ ] 07-055 Tree body shows "Loading branches…" while the first load runs (branches.rs:1677-1681)
- [ ] 07-056 Tree body shows "No branches in repository" or "No favorite branches" when the list is empty (branches.rs:1682-1690)
- [ ] 07-057 Tree body is covered and blocks clicks while the snapshot is missing (branches.rs:1758-1760)

### 3.2 Branch tree: row content and markers (branches.rs)

- [ ] 07-058 Current branch row: bold label and brand-coloured icon (branches.rs:3545-3551, 3650)
- [ ] 07-059 Favourite local row: filled warning-coloured star (branches.rs:3545-3551)
- [ ] 07-060 Filtered row: brand highlight and a dot marker (branches.rs:3544-3547, 3675-3677; HEAD 3283-3286, 3306-3314; All 3345-3380)
- [ ] 07-061 Local row shows an upstream hint when there are no ahead or behind counts (branches.rs:3563-3566, 3657-3673; max width 88 px at 3665)
- [ ] 07-062 Upstream that is gone shows "<name> · gone" in warning colour (branches.rs:3657-3663, 2306-2307)
- [ ] 07-063 Local row shows a "wt" marker when the branch is checked out in another worktree (branches.rs:3678-3686, 3553)
- [ ] 07-064 Local row shows the "down N" pill for commits behind upstream; click pulls that branch; only when writable (branches.rs:3569-3603, 3892-3935)
- [ ] 07-065 Local row shows the "up N" pill for commits ahead; click pushes that branch; only when writable (branches.rs:3605-3640, 3892-3935)
- [ ] 07-066 Pill tooltips describe the direction and count, with and without checkout (branches.rs:3574-3627)
- [ ] 07-067 Behind and ahead counts use the fresh branch summary when it exists for this repository (branches.rs:3554-3562)
- [ ] 07-068 Remote row: star for favourites, otherwise a remote-coloured branch icon (branches.rs:3739-3743)
- [ ] 07-069 Tag row: tag icon (warning colour) or star for favourites; filtered dot marker (branches.rs:3827-3831, 3853-3856)
- [ ] 07-070 Tag rows show the tag location marker on the right (branches.rs:3833-3836, 3856; tag_locations.rs:265-296)
- [ ] 07-071 Remote-only tag row has a marker and a click, but no right-click menu (branches.rs:3794-3814)
- [ ] 07-072 Click a remote-only tag: locates its commit in the log when the remote check is fresh; otherwise shows "Refresh remote tags before locating this commit" (branches.rs:1146-1148; tag_locations.rs:765-789)
- [ ] 07-073 Click a remote-only tag whose commit is not loaded: shows "Target <oid> is outside the loaded history. Nothing downloaded." (tag_locations.rs:782-787)
- [ ] 07-074 Section rows and folder rows are not affected by the Repositories-panel switch (branches.rs:1138-1141)

### 3.3 Branch context menus (branches.rs)

- [ ] 07-075 Local branch: Checkout (only when writable, not current, not in another worktree) (branches.rs:2130-2149)
- [ ] 07-076 Local branch: New Branch from this branch (branches.rs:2150-2167)
- [ ] 07-077 Local branch: Checkout & Rebase onto the current branch (branches.rs:2168-2195)
- [ ] 07-078 Local branch: Compare with the current branch (non-current only) (branches.rs:2201-2221)
- [ ] 07-079 Local branch: Show Diff with Working Tree (branches.rs:2222-2239)
- [ ] 07-080 Local branch: Rebase the current branch onto this one (non-current, when a repo operation can start) (branches.rs:2242-2255)
- [ ] 07-081 Local branch: Merge this branch into the current branch (branches.rs:2256-2265)
- [ ] 07-082 Local branch: New Worktree from this branch (branches.rs:2269-2281)
- [ ] 07-083 Local current branch: Pull… (with shortcut label Ctrl+T or ⌘T) (branches.rs:2285-2303)
- [ ] 07-084 Local non-current branch: Fast-Forward Update… with a subtitle showing upstream, behind count or "gone" (branches.rs:2305-2328)
- [ ] 07-085 Local current branch: Push… (shortcut Ctrl+Shift+K or ⇧⌘K) (branches.rs:2330-2345)
- [ ] 07-086 Local non-current branch: Push with a subtitle showing ahead count (branches.rs:2346-2368)
- [ ] 07-087 Local branch: Set Upstream Branch…, showing the current upstream (branches.rs:2370-2394)
- [ ] 07-088 Local branch: Filter Log by the branch, or Clear Log Branch Filter (branches.rs:2395-2420)
- [ ] 07-089 Local branch: Navigate to Branch Tip in Log (branches.rs:2421-2430)
- [ ] 07-090 Local branch: Add or Remove from Favorites (branches.rs:2432-2444)
- [ ] 07-091 Local branch: Copy Branch Name to the clipboard (branches.rs:2446-2454)
- [ ] 07-092 Local branch: Rename… with shortcut F2 (branches.rs:2458-2478)
- [ ] 07-093 Local branch: Delete with shortcut Backspace; not shown for the current or occupied branch (branches.rs:2479-2499)
- [ ] 07-094 Remote branch: Checkout… opens the tracking-branch dialog (branches.rs:2523-2547)
- [ ] 07-095 Remote branch: New Branch from this remote branch (branches.rs:2548-2563)
- [ ] 07-096 Remote branch: Compare with current; Show Diff with Working Tree (branches.rs:2566-2605)
- [ ] 07-097 Remote branch: Rebase onto current; Merge into current (branches.rs:2607-2639)
- [ ] 07-098 Remote branch: New Worktree from this remote branch (branches.rs:2641-2653)
- [ ] 07-099 Remote branch: Filter log, Navigate to tip, Favourite, Copy Branch Name (branches.rs:2655-2716)
- [ ] 07-100 Remote branch: Delete Remote Branch… with shortcut Backspace (branches.rs:2718-2738)
- [ ] 07-101 Tag: New Branch from Tag (writable only) (branches.rs:2753-2770)
- [ ] 07-102 Tag: Compare with Current HEAD (branches.rs:2771-2790)
- [ ] 07-103 Tag: Show Diff with Working Tree (branches.rs:2791-2808)
- [ ] 07-104 Tag: Filter Log or Clear Log Tag Filter; Navigate to Tag in Log; Favourite; Copy Tag Name (branches.rs:2809-2870)
- [ ] 07-105 Tag: Push / Manage Tags… opens the tags dialog (branches.rs:2871-2890)
- [ ] 07-106 Tag: Delete Local Tag… with shortcut Backspace (branches.rs:2891-2904)
- [ ] 07-107 Remote root menu items: Manage Remotes… and Fetch All Remotes (branches.rs:2071-2100)
- [ ] 07-108 Context menus are built per target and opened at the pointer (branches.rs:3326-3337, 3438-3449, 3698-3719, 3771-3788, 3868-3882)
- [ ] 07-109 Tag remote menu: lists the tag remotes, with a check mark on the one in use; choosing one re-checks it when stale (tag_locations.rs:613-655)

### 3.4 Branch dialogs owned by branches.rs

- [ ] 07-110 Checkout Remote Branch dialog: remote shown, local branch name prefilled from the remote name, "Checkout & Track" button (branches.rs:2911-2977; text en-US.ftl "Checkout Remote Branch", "Checkout & Track")
- [ ] 07-111 Checkout Remote Branch: empty name shows "Enter a local branch name" and keeps the dialog open (branches.rs:2993-2998)
- [ ] 07-112 Checkout Remote Branch: confirm needs the same active worktree and a writable repo (branches.rs:2979-3006)
- [ ] 07-113 Delete Remote Branch dialog: shows remote, branch and a warning that it runs a remote delete (branches.rs:3027-3051; warning key BRANCH_MENU_RUNS_GIT_PUSH_DELETE_REMOVES_BRANCH_REMOTE_REPOSITORY)
- [ ] 07-114 Delete Remote Branch: Cancel and "Delete Remote Branch" (danger button, enabled only when writable and active) (branches.rs:3052-3084)
- [ ] 07-115 Checkout and Rebase dialog: branch and target shown; "Automatically stash and pop local changes" checkbox (branches.rs:3119-3162)
- [ ] 07-116 Checkout and Rebase: confirm "Checkout & Rebase" needs a repo operation to be possible (branches.rs:3117, 3163-3169, 3172-3190)

### 3.5 Sync picker (sync_review.rs)

- [ ] 07-117 Open the sync picker from a repository's total pull or push count (sync_review.rs:132-212; repo_tabs.rs:782)
- [ ] 07-118 Pull (↓ N) and Push (↑ N) tabs switch direction; a tab with a zero count does nothing (sync_review.rs:396-424, 214-241)
- [ ] 07-119 When there is exactly one candidate it is selected automatically (sync_review.rs:236-238)
- [ ] 07-120 Search box filters by branch name or destination name, 70 ms debounce; shown only when there are more than 5 candidates (sync_review.rs:145-189, 555-557)
- [ ] 07-121 Stats line: "Branches N of M · Commits K" while filtering, or "Branches N · Commits K" (sync_review.rs:443-447)
- [ ] 07-122 Table header: Local branch, Upstream (pull) or Push target (push), and the count column label (sync_review.rs:566-580)
- [ ] 07-123 Table row: branch name, current-branch pill, "In use" pill when another worktree has it, destination, count with arrow (sync_review.rs:276-371)
- [ ] 07-124 Long branch or destination names show a full tooltip (sync_review.rs:305-307)
- [ ] 07-125 Click a row selects it and requests a preview, unless it is in use or a push has diverged (sync_review.rs:243-274, 369)
- [ ] 07-126 No match shows "No matching branches" (sync_review.rs:582-590)
- [ ] 07-127 Details box shows the route line: "dest → name" for pull, "name → dest" for push (sync_review.rs:600-605)
- [ ] 07-128 Details note: branch in use elsewhere, push diverged, preview loading, error, pull diverged, fast-forward info, or current-branch status (sync_review.rs:606-650)
- [ ] 07-129 Details note shows "Branch status changed. Close and reopen this preview." when the picker is stale (sync_review.rs:594-598)
- [ ] 07-130 Pull into the current branch shows strategy buttons: Fast-forward only, Merge, Rebase, each with a tooltip (sync_review.rs:681-688, 746-791)
- [ ] 07-131 Footer shows the selected branch's name and count (sync_review.rs:689-700)
- [ ] 07-132 Cancel closes the picker (sync_review.rs:702-706, 523)
- [ ] 07-133 Confirm button label comes from the review kind; enabled only when the picker can confirm (sync_review.rs:79-102, 385, 707-715)
- [ ] 07-134 Notice "Only local branches with available comparison targets are counted." when the summary is partial (sync_review.rs:733-740)
- [ ] 07-135 Table height is fixed from the candidate count, between 2 and 5 rows, so the layout does not jump (sync_review.rs:430-437)

### 3.6 Tag location markers and remote tag check (tag_locations.rs)

- [ ] 07-136 Marker per local tag: both match, differ (two kinds), local only, remote only, or unknown (tag_locations.rs:184-222)
- [ ] 07-137 Marker tooltip gives the status, the short oid and the time checked (tag_locations.rs:223-234, 265-295; text TagChecked, TagSame, TagLocalOnly, TagRemoteOnly)
- [ ] 07-138 Marker tooltip appears after a 300 ms delay (tag_locations.rs:289-291)
- [ ] 07-139 Marker shows a clock icon with "Previous result" text when the result is stale or the tag was pushed since (tag_locations.rs:229-240)
- [ ] 07-140 Marker shows "Checking tags on <remote>…" with a progress icon during a check (tag_locations.rs:172-176, 718-719)
- [ ] 07-141 Marker shows "Cannot check <remote>. Check access and retry." on failure (tag_locations.rs:177-178, 248)
- [ ] 07-142 Markers have an accessible label that includes the tag name and status (tag_locations.rs:261-263; 3794-3798, 3834-3836)
- [ ] 07-143 Check button in the tags section: runs the remote tag check, with its own tooltip and icon (tag_locations.rs:718-760)
- [ ] 07-144 Check button shows "Last check at <time>. Refresh to verify." when the cached result has expired (tag_locations.rs:722-728)
- [ ] 07-145 Check button shows a failure icon and tooltip after a failed check (tag_locations.rs:720-721, 732-734)
- [ ] 07-146 Automatic check when tags are visible after a 250 ms delay, or when the cache is 5 minutes old (tag_locations.rs:302-331, 134-148)
- [ ] 07-147 Automatic check is skipped while a fetch runs or the window is inactive (tag_locations.rs:318-327, 304-305)
- [ ] 07-148 Progress indicator appears after 160 ms of checking (tag_locations.rs:531-543)
- [ ] 07-149 Cached check result is kept for 5 minutes (tag_locations.rs:27, 126-132)
- [ ] 07-150 Re-check after a fetch, and after the in-flight check is cancelled (tag_locations.rs:333-347, 412-417)
- [ ] 07-151 After a tag push, the affected remote entry is dropped and the local tag is marked as changed (tag_locations.rs:350-377)
- [ ] 07-152 Failures say why: timeout, size limit, invalid list, or unavailable (tag_locations.rs:246-253; text TAG_TIMEOUT, TAG_LIMIT, TAG_INVALID)
- [ ] 07-153 After a failure no automatic retry happens for 5 minutes; a manual check always runs (tag_locations.rs:134-148; test 882-894)
- [ ] 07-154 Revisiting the same worktree and remote restores the last result (tag_locations.rs:429-472; saved entries 8, 64 MiB at 27-29, 106-115)
- [ ] 07-155 The chosen remote is remembered per worktree (up to 32) (tag_locations.rs:438-441, 420-425)
- [ ] 07-156 Default remote: the remembered one, else origin, else the only remote; never guessed between several (tag_locations.rs:65-78; test 897-906)
- [ ] 07-157 Remote remote-menu button only appears when there is more than one tag remote (tag_locations.rs:682-710)
- [ ] 07-158 Remote-only tags are listed in the tree, rebuilt in the background when local tags change (tag_locations.rs:474-509; branches.rs:629-636)
- [ ] 07-159 Keyboard focus on a tag row shows its status as a hint (tag_locations.rs:792-842)
- [ ] 07-160 Tag marker click does not select the row (tag_locations.rs:292-293)

### 3.7 Repository operation banners (repo_ops.rs)

- [ ] 07-161 Merge banner in the log: shows "Merge Ready" or a conflict count pill, the message and the target branch (repo_ops.rs:393-424, 463-479)
- [ ] 07-162 Merge banner: "View Conflicts" opens the commit panel (repo_ops.rs:485-500)
- [ ] 07-163 Merge banner: refresh button reloads the merge state (repo_ops.rs:503-517)
- [ ] 07-164 Merge banner: "Complete Merge" enabled only with zero conflicts and a writable repo (repo_ops.rs:518-541)
- [ ] 07-165 Merge banner: "Abort…" opens a confirmation first (repo_ops.rs:542-563)
- [ ] 07-166 Conflicted files list in the merge banner: "Resolve…" and "Mark Resolved" per file (repo_ops.rs:573-588; conflict_file_rows 811-878)
- [ ] 07-167 At most 6 conflicted files are listed; the rest are summarised (repo_ops.rs:819-820, 879-886)
- [ ] 07-168 Revert banner: short commit, subject, target branch; "Revert Ready" or "Empty Revert" (repo_ops.rs:594-705)
- [ ] 07-169 Revert banner: "Continue Revert" enabled only for a non-empty, conflict-free revert (repo_ops.rs:600, 737-758)
- [ ] 07-170 Revert banner: refresh and abort buttons (repo_ops.rs:722-736, 759-780)
- [ ] 07-171 Revert banner: conflicted files use the same rows as merge (repo_ops.rs:790-805)
- [ ] 07-172 Commit panel merge banner: compact summary, message, Complete Merge and Abort (repo_ops.rs:889-980)
- [ ] 07-173 Commit panel revert banner: compact summary, Continue (not for empty revert) and Abort (repo_ops.rs:982-1084)
- [ ] 07-174 Only one ongoing-operation banner shows at a time, in order cherry-pick, merge, revert, rebase (repo_ops.rs:379-391)
- [ ] 07-175 Repo operations are blocked while another is running, preparing, loading or failed (repo_ops.rs:139-159)

### 3.8 Repository operation dialogs (repo_ops.rs)

- [ ] 07-176 Undo Last Commit dialog: explains that a soft reset keeps changes staged; "Undo Commit" confirm (repo_ops.rs:161-183, 1086-1146)
- [ ] 07-177 Reset dialog: opens with a preview request; shows the current branch and target commit with author and date (repo_ops.rs:185-207, 1148-1202)
- [ ] 07-178 Reset dialog: mode buttons Soft, Mixed, Hard, Keep (repo_ops.rs:1172-1177, 1244-1290)
- [ ] 07-179 Reset dialog: Hard mode shows a danger warning with the number of uncommitted files (repo_ops.rs:1292-1314)
- [ ] 07-180 Reset dialog: "Confirm Hard Reset" uses the danger style for Hard mode (repo_ops.rs:1329-1331)
- [ ] 07-181 Reset dialog: confirm runs only when the preview matches this target and is current (repo_ops.rs:1155-1166, 1334-1339)
- [ ] 07-182 Revert dialog: opens with a preview request; shows target branch and commit (repo_ops.rs:209-231, 1379-1424)
- [ ] 07-183 Revert dialog: merge commits show "Select mainline parent (-m)" with a button per parent (repo_ops.rs:1459-1505)
- [ ] 07-184 Revert dialog: confirm passes the mainline only for merge commits (repo_ops.rs:1564-1577)
- [ ] 07-185 Merge dialog: opens with a preview request; shows source, target and a relation pill: already up to date, fast-forward, or three-way (repo_ops.rs:233-255, 1608-1659)
- [ ] 07-186 Merge dialog: strategy buttons Default, No fast-forward, Fast-forward only, Squash (repo_ops.rs:1621-1711)
- [ ] 07-187 Merge dialog: "Confirm Merge" enabled only with a ready preview (repo_ops.rs:1603, 1761-1773)
- [ ] 07-188 Abort Merge dialog: says it clears MERGE_HEAD and restores index and working tree; "Abort Merge" (danger) (repo_ops.rs:1776-1827)
- [ ] 07-189 Abort Revert dialog: says it clears REVERT_HEAD; "Abort Revert" (danger) (repo_ops.rs:1829-1884)
- [ ] 07-190 Create Tag dialog: target commit shown; name (required) and optional message fields (repo_ops.rs:257-297, 1951-1980)
- [ ] 07-191 Create Tag: empty name shows "Enter a tag name" (repo_ops.rs:1997-2003)
- [ ] 07-192 Delete Local Tag dialog: states it deletes only the local ref; "Delete Tag" (repo_ops.rs:1886-1949)
- [ ] 07-193 Create Branch at commit dialog: start commit, name field, "Checkout after creation" checkbox (repo_ops.rs:299-327, 2015-2069)
- [ ] 07-194 Create Branch dialog button label: "Create & Checkout" when checkout is on, else "Create Branch" (repo_ops.rs:2071-2076)
- [ ] 07-195 Create Branch: empty name shows "Enter a branch name" (repo_ops.rs:2098-2104)
- [ ] 07-196 Rename Branch dialog: current name shown, new name field prefilled, "Rename Branch" (repo_ops.rs:329-354, 2115-2148)
- [ ] 07-197 Rename Branch: empty name shows "Enter a new branch name" (repo_ops.rs:2165-2171)
- [ ] 07-198 Delete Branch dialog: safe-delete explanation; "Force delete" checkbox that changes the button to "Force Delete Branch" (repo_ops.rs:356-377, 2181-2268)
- [ ] 07-199 Resolve Conflict dialog: header with operation label, file path, loading text while the three versions load (repo_ops.rs:2414-2437, 2727-2776)
- [ ] 07-200 Resolve Conflict: "Accept Yours" or "Delete File (Yours)" when a side is missing (repo_ops.rs:2591-2612)
- [ ] 07-201 Resolve Conflict: "Accept Theirs" or "Delete File (Theirs)" (repo_ops.rs:2614-2637)
- [ ] 07-202 Resolve Conflict: Keep both, current first or incoming first, for text sides only (repo_ops.rs:2638-2679)
- [ ] 07-203 Resolve Conflict: "Show base" toggle shows the common ancestor pane (repo_ops.rs:2459-2473, 2487-2499)
- [ ] 07-204 Resolve Conflict: three side-by-side panes, yours and theirs labelled (repo_ops.rs:2500-2515, 3098-3156)
- [ ] 07-205 Resolve Conflict: a missing side shows "File absent or deleted on this side" (repo_ops.rs:3122-3131)
- [ ] 07-206 Resolve Conflict: pane shows "Preview only…" when the working copy cannot be edited (repo_ops.rs:2475-2481)
- [ ] 07-207 Resolve Conflict: "Edit merge result…" opens a custom editor, seeded once with the working copy (repo_ops.rs:2680-2716, 2699-2706)
- [ ] 07-208 Custom editor: "Use current block", "Use incoming block", "Keep both in block" buttons (repo_ops.rs:2531-2541)
- [ ] 07-209 Custom editor: live count "Merge result · N unresolved", checked 45 ms after an edit (repo_ops.rs:2273-2303, 2527-2530)
- [ ] 07-210 Custom editor: "Save result and mark resolved" enabled only when no blocks remain (repo_ops.rs:2449-2452, 2544-2581)
- [ ] 07-211 Resolve Conflict: "Hide editor" and "Close" buttons (repo_ops.rs:2682-2716, 2718-2724)
- [ ] 07-212 Resolve Conflict: when the conflict cannot be read, shows the error text and a Close button (repo_ops.rs:2728-2752)
- [ ] 07-213 Rollback dialog for one file: "Target file" shown; text says unstaged edits are discarded, untracked files are deleted, or staged changes reset (repo_ops.rs:2344-2377, 2781-2827, 2835-2839)
- [ ] 07-214 Rollback dialog for many files: count, list of up to 120 files with status letter and side, "…and N more" (repo_ops.rs:2842-2910)
- [ ] 07-215 Rollback button label: "Rollback" for one file, "Rollback (N)" for many (repo_ops.rs:2829-2833)
- [ ] 07-216 Rollback confirm dispatches RollbackFile or RollbackFiles (repo_ops.rs:2964-2986)
- [ ] 07-217 Amend Commit dialog: target branch, previous head, included changes, message; notice when hooks are skipped (repo_ops.rs:2994-3058)
- [ ] 07-218 Amend Commit: confirm "Amend Commit" dispatches AmendCommit with the snapshot and options (repo_ops.rs:3070-3091)
- [ ] 07-219 Undo, reset, revert, merge, tag, branch, rename and delete dialogs all need writable, active-worktree checks before opening or confirming (repo_ops.rs:161-377, 2111-2113, 2150-2179, 2181-2268)
- [ ] 07-220 Reset, revert and merge dialogs stay open for a preview and use the preview id to reject stale results (repo_ops.rs:1166, 1336, 1396, 1569, 1604, 1766)
- [ ] 07-221 Confirm and submit buttons close the dialog and dispatch in one step; Enter submits the name dialogs (repo_ops.rs:2011-2012, 2111-2112, 2177-2178; key Confirm at ui.rs:291)
- [ ] 07-222 Cancel and close buttons on every dialog close the overlay (repo_ops.rs:1121-1124, 1371-1373, 1559-1561, 1757-1759, 1808-1810, 1865-1867, 2956-2958, 3066-3068)

### 3.9 Feature count

Count of lines above that start with `- [ ] 07-`: see section 9 for the grep result.

