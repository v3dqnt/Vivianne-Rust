# Slice 05: Sidebar, groups, nested repositories, repository tabs, notes

Source: `C:/Users/v3dqn/Work/0901/githalo` (paths below are relative to that repo).

## 1. What this slice does
<!-- S1-END -->

## 2. Files
Paths are relative to `client/src/ui/`. Line numbers are from the file as read.

### 2.1 `sidebar/order.rs` (747 lines)
Purpose: manual ordering of groups, repositories inside a group, and nested children. Pure ordering logic plus `DesktopView` drop handlers. Changed-first priority and manual "holds".
- `enum Edge` (13): Before or After a drop target. Used by sidebar.rs and nested drops.
- `Edge::for_row` (21): picks Before/After from the mouse Y against the row midpoint (bounds lookup only on hover).
- `Edge::highlight` (35): drop-indicator style (top or bottom 2px border).
- `ranks` (47): order list to HashMap rank. Rebuilt on every call.
- `ordered_groups` (55): groups sorted by saved order; ungrouped (id None) always last; unknown IDs last. Callers: sidebar.rs:640, order.rs:315.
- `apply_group_repo_order` (75): sorts group members by saved order; unknown IDs last. Callers: sidebar.rs:686, 4683 (test), order.rs:337.
- `place` (84): moves an ID before or after a target in a list; returns whether it changed. Callers: order.rs:319, 343, tests.
- `enum Priority` (110): Changed, Historical, Blocked, Normal (sort order).
- `priority` (117): maps a repo to Priority; Normal when the feature is disabled. Calls `repo_is_dirty`, `repo_is_live_diverged`, `repo_is_actionable`, `repo_has_blocking_issue`.
- `sort_nested_children` (133): sorts children by (priority, rank, lowercase name, id) and returns the count eligible for auto-expansion. Callers: sidebar.rs:858, order.rs:369.
- `confirmed_clean` (166): true only when all reads are settled and live with zero local changes and no ahead/behind (NoUpstream, Detached, Unborn count as clean). Callers: order.rs:266.
- `clear_parent` (191): removes all holds for one parent. Callers: order.rs:299, test.
- `move_child` (200): builds the new full child order after a drop, keeps active siblings in place, records holds, and truncates the tail. Callers: order.rs:375, tests.
- `DesktopView::apply_sidebar_update` (243): applies a workspace update; releases a hold when a held child is confirmed clean. Caller: ui.rs:689, 697.
- `DesktopView::prune_nested_order_holds` (274): drops holds for children whose revision changed or that left the parent. Caller: ui.rs:718.
- `DesktopView::clear_nested_order_holds` (298): caller sidebar.rs:2902.
- `DesktopView::sidebar_order_changed` (302): bumps `repo_order_version`, saves preferences, notifies. Callers: order.rs:321, 348, 384; sidebar.rs:2893, 2905; overlay.rs:1667; admin.rs:6758.
- `DesktopView::reorder_sidebar_group` (308): moves a group before or after another and saves. Caller: sidebar.rs:2424.
- `DesktopView::reorder_group_repo` (325): moves a repo inside a group (ungrouped when `None`). Callers: sidebar.rs:2449, 3360; overlay.rs:1773.
- `DesktopView::reorder_nested_repo` (352): moves a nested child under a parent. Callers: sidebar.rs:3342, 3351; overlay.rs:1771.
- Tests (389-747): place exhaustive check, group rename/delete survival, disabled priority restores manual order, counts do not reorder, holds survive edits until a clean cycle, failed refresh never re-arms, holds scoped by parent and revision, hidden siblings preserved on a 512-child drop.

### 2.2 `sidebar/group_status.rs` (774 lines)
Purpose: group summary badges ("sync" and "issues"), branch-info menu items, and the inspection panel that explains a repo's state and pages through matching repos.
- `enum StatusKind` (10): Sync, Issue, Info(BranchInfo).
- `enum BranchInfo` (18): NoUpstream, Detached, Unborn. `ALL` (25).
- `BranchInfo::label` (27), `menu_label` (35): translated labels with count (keys GROUP_STATUS_*).
- `comparison` (46): maps a repo to Ok(info) or an error; a failed summary read is an error even on a detached HEAD.
- `struct Inspection` (61) and `extra_height` (68): 28px for Info, 54px for Sync/Issue. Used by sidebar.rs:2039, 4409.
- `struct Detail` (77): the inspection plus index, count, previous and next target.
- `struct GroupSummary` (86): per-group lists (sync, issues, per-info), common issue. Built in sidebar.rs:697.
- `GroupSummary::add` (94): classifies one repo. Callers: sidebar.rs:697+ (cache build), tests.
- `GroupSummary::targets` (113), `count` (121), `detail` (125; wraps previous/next), `label` (138), `append_status_summary` (148; text for the status bar, caller sidebar.rs:2256).
- `repo_has_blocking_issue` (163): caller order.rs:124, sidebar.rs:12 import.
- `warning_label` (167): text for the row warning; caller sidebar.rs:2996.
- `issue_label` (177): translated label for each ComparisonIssue.
- `explanation` (191): long text for the status row or tooltip; uses counts, upstream name or the issue.
- `DesktopView::append_group_status_menu` (250): adds info items to the group context menu. Caller overlay.rs:1648.
- `DesktopView::dismiss_group_inspection` (290; `pub(crate)`): clears inspection, returns whether one was open. Callers: ui.rs:2478 (on ShowPanel), ui.rs:4029 (Escape chain), sidebar.rs:2361, 519 and 372 in this file.
- `DesktopView::inspect_group` (299): sets the inspection, moves focus.
- `DesktopView::status_badge` (306): the pill badge for Sync or Issue (Info returns None).
- `DesktopView::inspected_repo` (390): the inspection panel under the repo row. Caller sidebar.rs:2127.
- Tests (565-774): routine detached checkouts give no warning, failures surface, cached and loading states do not create live targets, navigation order, no-upstream appears once in the status bar.

### 2.3 `sidebar/panel_highlight.rs` (192 lines)
Purpose: one animated highlight behind the five top-level panel tabs (sliding background, hover fades).
- consts `SLIDE` 145 ms (8), `FADE` 90 ms (9).
- `struct Slide` (12) and `Slide::at` (19): ease-out interpolation of the rect.
- `struct PanelHighlight` (29): active panel, rect, slide, tab bounds, five hover fades.
- `PanelHighlight::select` (38): decides snap or slide; continues a moving slide on a second click (52-57).
- `strip` (71): builds the tab strip; paints highlight and hover quads in a canvas. Caller sidebar.rs:1312.
- Tests (134-192): rapid reselection, reduced motion snap, hover fade.

### 2.4 `nested.rs` (687 lines)
Purpose: the "adopt nested repositories" and "import container folder" dialog.
- `enum NestedDialogSource` (20): Parent (repo with nested children) or Container (folder import).
- `enum NestedPlacementChoice` (35): Primary (under parent or target group) or NewGroup.
- `struct AdoptNestedDialog` (42): source, repo list, selected paths (BTreeSet), placement, group-name field, truncated flag, error.
- `DesktopView::open_adopt_nested_dialog` (53): opens the dialog from discovered nested repos of a parent. Caller sidebar.rs:2598.
- `DesktopView::sync_container_discovery_dialog` (99): opens the import dialog when the workspace has a container discovery and no overlay is open. Caller ui.rs:3968.
- `DesktopView::open_container_import_dialog` (113): builds the import dialog; default placement is Primary if the folder maps to a group, else NewGroup.
- `DesktopView::adopt_nested_dialog` (164): renders the dialog: two choice cards, select all and clear, a uniform list of checkboxes, truncation warning, error, and buttons. Caller overlay.rs:2831.
- `choice_card` (219; closure inside 164): one selectable card.
- `DesktopView::submit_adopt_nested` (629): validates selection and group name, closes the dialog, dispatches AdoptNested or ImportContainerRepos. Callers nested.rs:621, overlay.rs:2829.

### 2.5 `repository_note.rs` (314 lines)
Purpose: per-repository free-text note (dialog, inline note field in clone dialog, hover tooltip).
- `struct NoteDialog` (14): target, input field, saving flag, error.
- `DesktopView::note_input` (22): multiline field with char limit `REPOSITORY_NOTE_LIMIT`; subscribes to LimitReached and Changed events.
- `DesktopView::set_note_error` (45): sets the error on the note dialog or clone dialog.
- `DesktopView::clone_note_section` (68): "Add note" link, then the field, inside the clone dialog. Caller admin.rs:834.
- `DesktopView::open_repository_note` (114): opens the dialog for a repo with its current note. Caller overlay.rs:1817 (menu item).
- `DesktopView::repository_note_dialog` (144): renders the dialog. Caller overlay.rs:2754.
- `DesktopView::save_repository_note` (225): saves through the workspace; async wait; closes on success unless text changed meanwhile.
- `local_hint` (282): "local" hint text (REPOSITORY_NOTE_LOCAL).
- `struct NoteTooltip` (290) and `Render` (292): hover tooltip of a note, 8-line clamp, 320px. Caller sidebar.rs:3274.

### 2.6 `repo_tabs.rs` (1272 lines)
Purpose: the repository tab strip. A tab keeps a bookmark (view state) per repo; Git state stays in Workspace.
- `struct SearchLocation` (13): commit OID and optional file, from cross search (cross_search.rs:577).
- `enum SidebarReview` (19): Current(pull) or Branches(summary, op). `target` (25), `valid` (31).
- `struct Switch` (42): one requested tab switch (target, group, keep, closing, locate, panel, review).
- `struct ViewState` (53) and `Default` (74): per-tab UI state (panel, filter, selection, scroll handles, collapsed sets, file tabs, diff path, expanded).
- `struct Bookmark` (99): target, view, return_to.
- `struct PendingTabFile` (105) and `take_ready` (115): file to restore once the commit and changes are loaded.
- `struct Rail` (134) with `rebuild` (141), `open` (151; preview replacement), `remove` (174), `last_other` (178).
- `struct Slide` (189) and `sample` (196): tab slide and stretch animation.
- `struct RepoTabs` (214) and `RepoTabs::new` (232): tab state; startup order from prefs.open_tabs. Caller ui.rs:805.
- `RepoTabs::ids` (258), `pinned` (261; saved to prefs at ui.rs:1143), `contains` (270), `location` (273), `remove` (276), `activate` (281).
- `struct Layout` (303), `new` (311; tab width 128-202 px, 104 px overflow reserve), `reveal` (325), `range` (332; visible tab index range).
- `DesktopView::sync_catalog_tabs` (339): reconciles tabs with the catalog. Caller ui.rs:723.
- `DesktopView::retain_active_tab` (383): turns a preview tab into a permanent tab. Callers daily.rs:990, 1295, 1374, 5062; file_viewer.rs:625.
- `DesktopView::capture_tab` (391): snapshot of the current view into `ViewState`.
- `DesktopView::restore_tab_ui` (414): applies a `ViewState` to the UI.
- `DesktopView::cancel_tab_file` (463): caller ui.rs:668, 2457, repo_tabs.rs:673.
- `DesktopView::restore_tab_file` (467): restores the selected file when ready.
- `DesktopView::open_repo_panel` (487): switch to a repo and a panel. Callers sidebar.rs:3039, 3083, 3776.
- `DesktopView::request_tab` (511): switch to a repo, optional group and keep flag, optional search location. Callers ui.rs:2655, cross_search.rs:573, toolbar/actions.rs:76, sidebar.rs:3413, repo_tabs.rs:1014.
- `DesktopView::request_sidebar_pull` (534) and `request_branch_sync` (544): sidebar review actions. Callers overlay.rs:1747, sidebar.rs:3176.
- `DesktopView::request_sidebar_review` (555): drops the request if an overlay is open or it is stale.
- `DesktopView::guard_tab_switch` (582): asks before switching away when any editor has unsaved changes.
- `DesktopView::close_repo_tab` (595): closes a tab; asks when a draft exists; picks the next tab. Callers repo_tabs.rs:1008, 1023, 1164; overlay.rs:2930.
- `DesktopView::apply_tab_switch` (638): the central switch: checks targets, saves the old bookmark, activates the rail, restores the view, focuses.
- `DesktopView::reset_tab_transients` (788): clears transient UI state; clears custom tabs when `clear`.
- `DesktopView::can_restore_location` (810) and `restore_location` (817): return-to-previous-location after a search jump. Callers navigation.rs:473, 503.
- `RepoTabs::geometry_changed` (843): clears slide and sets reveal on size change.
- `DesktopView::repo_tab_strip` (849): renders the visible tabs, scroll wheel, keyboard (left, right, home, end), tab buttons, close button, overflow arrows, overflow picker. Caller navigation.rs:470.
- `DesktopView::repo_tab_menu` (1139): menu for a tab: Keep (preview only) and Close. Caller overlay.rs:1535.
- Tests (1171-1272): search-return restores file once ready; preview uniqueness; layout reveal; slide endpoint.

<!-- S2-END -->

## 3. Features
Feature IDs are numbered in the order they were written. Each line is one behaviour. Behaviours that depend on sidebar.rs are listed with the sidebar IDs at the end of this section.

Ordering (order.rs):
- [ ] 05-001 Drag a group onto another group's upper or lower half to reorder groups; the order is saved (order.rs:308-323, 302-306)
- [ ] 05-002 Drag a repo into a group or the ungrouped list at a chosen position (order.rs:325-350; no target puts it first, order.rs:95)
- [ ] 05-003 Drag a nested child before or after a sibling under its parent (order.rs:352-386)
- [ ] 05-004 Dropping an item on itself does nothing (order.rs:87, 209)
- [ ] 05-005 With changed-first on, dirty or diverged children sort first, then actionable, then blocked, then normal (order.rs:117-129, 133-161)
- [ ] 05-006 With changed-first off, children keep the manual order, then name (order.rs:133-161, test 472-509)
- [ ] 05-007 A child dragged by hand keeps its place until a settled, clean refresh (order.rs:144-150, 191-196, 243-272)
- [ ] 05-008 Ahead/behind counts and status never reorder rows (test order.rs:523-549)
- [ ] 05-009 Nested drops keep hidden siblings and cut the tail after the last kept entry (order.rs:198-199, 234-236; test 696-746)
- [ ] 05-010 Saved IDs that no longer exist are skipped; unknown items sort last (order.rs:55-80, 84)
- [ ] 05-011 Clean means: no loading, no fetch, no stale, no summary error, no local changes, zero ahead and behind; NoUpstream, Detached and Unborn count as clean (order.rs:166-189)
- [ ] 05-012 Hold removal is blocked while a write or a changes load is running for the selected repo (order.rs:263-266)

Group badges and inspection (group_status.rs):
- [ ] 05-013 Click the group sync badge (up/down glyph and count) to inspect the first repo that is ahead or behind; click again to close (group_status.rs:315-388, 363-388)
- [ ] 05-014 Click the group issues badge (warning glyph and count) to inspect the first repo with an issue (group_status.rs:315-388)
- [ ] 05-015 Double-click on a badge is ignored by the badge handler (group_status.rs:368-370)
- [ ] 05-016 Badge tooltip: for one repo, name, branch, and explanation; for many, the summary label; then the action text (group_status.rs:333-344)
- [ ] 05-017 Group context menu lists branch-info items (no upstream, detached, empty) with counts; picking one opens the inspection (group_status.rs:250-288; overlay.rs:1648)
- [ ] 05-018 Inspection panel shows the explanation for the current repo (group_status.rs:409, 541-560)
- [ ] 05-019 "Open repository" link switches to the repo when it is not active (group_status.rs:415-433)
- [ ] 05-020 "Set upstream" link on the active branch when it has no upstream and the user can write (group_status.rs:434-475); opens the set-upstream dialog (464-471)
- [ ] 05-021 Previous and next buttons with an "n/m" counter when more than one repo matches (group_status.rs:477-510)
- [ ] 05-022 Close button in the panel (group_status.rs:511-521)
- [ ] 05-023 Dismiss action (Escape) closes the inspection only when the fullscreen diff, the repo filter, the branch search and the main search are not handling it first (ui.rs:4020-4029, the else-if at ui.rs:4029)
- [ ] 05-024 Opening a panel (ShowPanel) closes the inspection (ui.rs:2478)
- [ ] 05-025 Hovering an info row shows its explanation in the status line (group_status.rs:542-552)
- [ ] 05-026 Hovering a sync or issue explanation shows a tooltip with the warning or the explanation (group_status.rs:553-557)
- [ ] 05-027 Routine detached or no-upstream checkouts show no warning and no issue badge (test group_status.rs:589-642)
- [ ] 05-028 A failed count read is shown as an issue, with "counts unavailable" text (group_status.rs:54-56, 170, 205; test 645-703)
- [ ] 05-029 While counts load, the explanation says the status is being read (group_status.rs:232)
- [ ] 05-030 Each comparison problem has its own translated label and explanation (group_status.rs:177-189, 191-247)

Panel highlight (panel_highlight.rs):
- [ ] 05-031 The highlight slides between top-level panel tabs in 145 ms with ease-out (panel_highlight.rs:8, 11-26, 92)
- [ ] 05-032 A second click during a slide continues from the current position (panel_highlight.rs:52-57)
- [ ] 05-033 Hovering a non-selected panel tab fades a hover background in and out in 90 ms (panel_highlight.rs:102-112)
- [ ] 05-034 Resize, scale and language changes snap the highlight without animating (panel_highlight.rs:58-61, test 165-176)
- [ ] 05-035 Reduced motion (app or system) snaps the highlight (panel_highlight.rs:45-47; the animate flag comes from the caller at sidebar.rs:1312)

Nested repositories (nested.rs):
- [ ] 05-036 Open "adopt nested repositories" for a parent that has discovered nested repos (nested.rs:53-97; sidebar.rs:2598)
- [ ] 05-037 Dialog opens only if there are discovered repos; all are selected by default (nested.rs:62-70)
- [ ] 05-038 Choose "nest under parent" (recommended) or "create a separate group" (nested.rs:193-217, 282-288)
- [ ] 05-039 Check or uncheck each nested repo by clicking its row (nested.rs:488-502)
- [ ] 05-040 Select all and clear buttons (nested.rs:363-392)
- [ ] 05-041 Selected-count summary and a confirm button with the count; confirm is disabled at zero (nested.rs:331, 613-623)
- [ ] 05-042 "Ignore these" on a parent dialog dismisses all discovered repos, not only the selected ones (nested.rs:580-598)
- [ ] 05-043 Cancel on a container import also clears the container discovery (nested.rs:605-611)
- [ ] 05-044 Container import dialog: default placement is the target group if the folder maps to one, else a new group (nested.rs:129-133)
- [ ] 05-045 New-group name field is shown only for the new-group choice; prefilled with the parent or folder name (nested.rs:71-78, 135-142, 542-556)
- [ ] 05-046 Submitting with no selection shows "select at least one" (nested.rs:638-642, 639)
- [ ] 05-047 Submitting a new group with an empty name shows a required-name error (nested.rs:651-655)
- [ ] 05-048 Enter during IME composition does not submit (nested.rs:633-637)
- [ ] 05-049 A truncated scan shows a warning about the directory safety limit (nested.rs:558-567)
- [ ] 05-050 Confirm dispatches AdoptNested (parent) or ImportContainerRepos (container) (nested.rs:658-684)
- [ ] 05-051 A container folder is offered on a background check when no overlay is open (nested.rs:99-111; ui.rs:3968)

Repository note (repository_note.rs):
- [ ] 05-052 Open a note dialog for a repo from its menu (repository_note.rs:114-142; overlay.rs:1817)
- [ ] 05-053 Note field is multiline, prefilled, with a character limit that shows an error when reached (repository_note.rs:22-43)
- [ ] 05-054 Error clears when the text changes (repository_note.rs:38-41, 45-66)
- [ ] 05-055 Save with Cmd/Ctrl+Enter (Confirm action bound in ui.rs:292 for context "RepositoryNote"), or the Save button (repository_note.rs:152-154, 216-220). Plain Enter inserts a newline (text_field.rs:115 binding for the multiline context)
- [ ] 05-056 Saving shows "Saving" on the button and disables it; Cancel becomes Close while saving (repository_note.rs:194-214)
- [ ] 05-057 Saving unchanged text closes the dialog without a write (repository_note.rs:234-242)
- [ ] 05-058 A save error stays in the dialog; if the dialog changed, the error goes to the app notice (repository_note.rs:255-274)
- [ ] 05-059 A "Clear" hint appears when a note already exists (repository_note.rs:172-179)
- [ ] 05-060 The note target path is shown with a start-ellipsis and a tooltip with the full path (repository_note.rs:163-170)
- [ ] 05-061 Note hover tooltip, clamped to 8 lines and 320 px (repository_note.rs:290-314; sidebar.rs:3274)
- [ ] 05-062 Clone dialog: "Add note" link reveals a 66 px note field; the main note dialog field is 116 px (repository_note.rs:68-111, 130)
- [ ] 05-063 "Local" hint label on the note (repository_note.rs:282-287)

Repository tabs (repo_tabs.rs):
- [ ] 05-064 Click a tab to select that repo (repo_tabs.rs:1012-1019)
- [ ] 05-065 Double-click a tab to pin it (keep) (repo_tabs.rs:1014)
- [ ] 05-066 Single-click on an unpinned repo replaces the single preview tab (repo_tabs.rs:151-172)
- [ ] 05-067 A preview tab is italic, its tooltip says so, and it can be kept from its menu or by pinning (repo_tabs.rs:940-946, 987, 1139-1156)
- [ ] 05-068 A repo with a draft is always pinned when switched to (repo_tabs.rs:703)
- [ ] 05-069 A draft shows a small dot on the tab and a tooltip line (repo_tabs.rs:947-951, 988-996)
- [ ] 05-070 Close button on each tab (repo_tabs.rs:997-1011)
- [ ] 05-071 Middle-click closes a tab (repo_tabs.rs:1020-1023)
- [ ] 05-072 Right-click opens the tab menu with Keep (preview only) and Close (repo_tabs.rs:1020-1026, 1139-1168)
- [ ] 05-073 Closing a tab with a draft asks first (repo_tabs.rs:608-611; overlay.rs:2901-2930)
- [ ] 05-074 Closing the selected tab selects the most recently used other tab, else the first (repo_tabs.rs:618-636; test 1231-1246)
- [ ] 05-075 Closing an unselected tab just removes it (repo_tabs.rs:612-616)
- [ ] 05-076 Switching away from a repo with unsaved editors asks first (repo_tabs.rs:582-594)
- [ ] 05-077 Keyboard on the focused tab strip: left, right (wrapping), home, end (repo_tabs.rs:906-927)
- [ ] 05-078 Scroll wheel over the strip scrolls it when tabs overflow (repo_tabs.rs:892-905)
- [ ] 05-079 Previous and next arrows scroll by one visible page when tabs overflow (repo_tabs.rs:1069-1090, 1107, 1109)
- [ ] 05-080 An overflow counter opens a picker of open tabs (repo_tabs.rs:1119-1136; toolbar.rs:161)
- [ ] 05-081 "New tab" button opens the repository picker (repo_tabs.rs:1110-1118)
- [ ] 05-082 A side-panel button shows the sidebar when it is hidden or the window is narrow (repo_tabs.rs:1101-1106)
- [ ] 05-083 The selected tab is scrolled into view when the selection changes (repo_tabs.rs:863-872)
- [ ] 05-084 Tab width is 128 to 202 px; tab icon shown at 175 px or wider (repo_tabs.rs:314, 974, 984)
- [ ] 05-085 Only visible tabs are built each frame (repo_tabs.rs:928-930; test 1248-1257)
- [ ] 05-086 Tabs can be opened from the sidebar, a menu, the repo picker, and cross search (cross_search.rs:573-577; toolbar/actions.rs:76; ui.rs:2655)
- [ ] 05-087 Switching to a tab restores its panel, filter, selected commit, scroll, collapsed sets, branch search, and file tabs (repo_tabs.rs:685-753, 414-462)
- [ ] 05-088 A file opened from cross search is restored once the original commit and changes are ready (repo_tabs.rs:463-486, 1179-1229)
- [ ] 05-089 "Return to location" appears after a search jump; it restores the previous view once (repo_tabs.rs:810-837; navigation.rs:473-503)
- [ ] 05-090 Review intent (pull or branch sync) from the sidebar is dropped if the tab changed or the request is stale (repo_tabs.rs:653-668, 562-564)
- [ ] 05-091 Stale targets are reported with "changed, select again" text (repo_tabs.rs:656, 665)
- [ ] 05-092 Tabs persist across restarts (startup list from prefs; saved from pinned tabs) (repo_tabs.rs:232-257, 261-269; ui.rs:649-650, 1143)
- [ ] 05-093 Tabs drop when their repo leaves the catalog; their saved view is dropped too (repo_tabs.rs:339-381)
- [ ] 05-094 Selecting a repo from outside the rail adds it as a preview tab (repo_tabs.rs:376-381)

Open items from the sidebar (sidebar.rs) are listed in section 3.2 below.

<!-- S3-END -->

## 4. UI
<!-- S4-END -->

## 5. Child processes and network
<!-- S5-END -->

## 6. State, threads, caches and files on disk
<!-- S6-END -->

## 7. Suspicions (unverified)
<!-- S7-END -->

## 8. Unclear
<!-- S8-END -->

## 9. Coverage
<!-- S9-END -->
