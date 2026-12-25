# Survey 09: worktrees, operations and conflict resolver, stash, shelf, shared components

Source root: `C:/Users/v3dqn/Work/0901/githalo` (GitHalo, Apache-2.0). All paths below are relative to `client/src/ui/` unless shown otherwise. Line numbers are from reading each file in full.

## 1. What this slice does

This slice holds the UI building blocks that the Git screens share, plus four screens of their own:

- `worktrees.rs` (2346 lines): list, add, open, lock and remove git worktrees.
- `operations.rs` (2293 lines): the git-operation dialogs and menus (branches, commit, pull, push, remote review). It does NOT contain the conflict resolver; that is in `repo_ops.rs` (`open_resolve_conflict_dialog` at line 2305, `resolve_conflict_dialog` at 2414, `conflict_pane` at 3098; outside this slice). Worktree rows only route to it.
- `stash.rs` (1481 lines): stash list, stash detail, apply/pop/drop.
- `shelf.rs` (1191 lines): the "shelf" (saved, named work-in-progress patches).
- `components.rs` (1525 lines): theme palettes (dark and light), the icon set (drawn with paths, not image files), and shared buttons, pills, splitters, tooltips, headers and empty states.
- `scrollbar.rs` (321 lines): a custom vertical scrollbar for virtual (uniform) lists.
- `hover_fade.rs` (54 lines): a reversible eased fade used for hover highlights.

```mermaid
flowchart TD
    C[components.rs<br/>theme, icons, buttons, pills, splitters, tooltips] --> W[worktrees.rs]
    C --> O[operations.rs<br/>operations + conflict resolver]
    C --> S[stash.rs]
    C --> SH[shelf.rs]
    SB[scrollbar.rs<br/>ListScrollbar] --> OTHER[history, file_search, sync_review<br/>outside this slice]
    HF[hover_fade.rs<br/>HoverFade, ease_out] --> SBAR[sidebar/panel_highlight.rs, toolbar/sync_hover.rs]
```

## 2. Files

### 2.1 `client/src/ui/hover_fade.rs` (54 lines, fully read)

Purpose: a reversible, eased 0..1 opacity fade. The caller decides when frames are scheduled.

- `ease_out(elapsed, duration) -> f32` (line 4): cubic ease-out, clamped to 1. Used by `HoverFade` and by `sidebar/panel_highlight.rs:20`.
- `struct HoverFade { since, from, visible }` (lines 9-14): `Copy + Default`.
- `HoverFade::running(&self) -> bool` (17-19): true while a fade is in progress. Used by `toolbar/sync_hover.rs:48`.
- `HoverFade::opacity(&mut self, visible, animate, now, enter, exit) -> f32` (21-53): when the target changes, it starts a new fade from the current value; enter and exit durations differ; with `animate == false` it snaps to 1 or 0.
- Callers (grep): `sidebar/panel_highlight.rs:34, 181`; `toolbar/sync_hover.rs:22, 48`.

### 2.2 `client/src/ui/scrollbar.rs` (321 lines, fully read)

Purpose: a vertical scrollbar drawn on top of a `UniformListScrollHandle`. The list's own offset is the single source of truth, so the wheel, keys and pointer all share it.

- `VSCROLL_PAD_Y = 2.0` (line 10), `VSCROLL_MIN_THUMB = 28.0` (line 11).
- `compute_vscroll_thumb_geometry(scroll_y, max_y, viewport_h, track_h) -> Option<(offset, thumb_h, travel)>` (14-32): returns None when the list cannot scroll (`max_y <= 0.5`) or the track is under 4 px.
- `track_click_offset(local_y, thumb_h, travel, max_y) -> f32` (34-40): maps a click position on the track to a scroll offset, centring the thumb.
- `thumb_rgba(hovered, dragging) -> u32` (42-51): alpha 0xb8 when dragging, 0x8c when hovered, 0x66 otherwise, over the theme colour.
- `read_vscroll_metrics(scroll, track_h) -> (scroll_y, max_y, viewport_h, content_h)` (53-69): `pub(super)`; reads the list state (`base_handle.max_offset`, `last_item_size`).
- `struct ListScrollbarState` (71-77): track bounds, hovered flag, drag `(origin_y, start_scroll_y, travel)`.
- `pub(super) struct ListScrollbar(Rc<RefCell<ListScrollbarState>>)` (80-81): `Clone + Default`; one per list, kept by the owner so that drag survives redraws.
- `ListScrollbar::apply_scroll_y(scroll, next_y) -> bool` (106-122): `pub(super)` static; clamps to the scrollable range, clears `deferred_scroll_to_item` (line 116), skips changes under 0.1 px.
- `begin_drag(&self, scroll, mouse_y, snap) -> bool` (124-161): starts a thumb drag when the press lands on the thumb (±1 px); otherwise a track click either jumps to a caller-supplied `snap` target (decorated track, e.g. a diff hunk start) or centres the thumb.
- `update_drag` (163-173) and `end_drag` (175-178).
- `render(&self, track, scroll, decorate, snap) -> Stateful<Div>` (180-283): adds a `canvas` child (prepaint records bounds; paint draws the thumb, then registers window-level mouse-move and mouse-up listeners), a scroll-wheel handler (268-275) and a left-mouse-down handler (276-282).
- Tests: lines 286-321 (track click mapping; thumb geometry for large lists).
- Callers (grep): `history.rs:41, 6102, 6224, 7738-7751` (diff/history track); `file_search.rs:8, 25, 102`; `sync_review.rs:6, 47, 72, 199`; `history/ref_overflow.rs:3, 201`; `history/snapshot.rs:144, 336, 745`. None of the four screens in this slice (`worktrees.rs`, `operations.rs`, `stash.rs`, `shelf.rs`) imports it yet (checked against the grep result; they may still use it under another path, see Unclear).

### 2.3 `client/src/ui/components.rs` (1525 lines, fully read, 1-1525)

Purpose: shared visual language. Palettes, icons, buttons, pills, splitters, tooltips, headers and empty states. Used by almost every screen (about 2,867 matches across 52 files in `client/src/ui`; per-function counts in the grep below).

Types and constants:
- `struct ThemePalette` (9-142): about 150 `u32` colour tokens in groups (surfaces, text, hover/select, brand, primary, semantic, diff, editor, graph, avatar, badges, markdown). Colours use `0xRRGGBB` or `0xRRGGBBAA`.
- `DARK_PALETTE` (145-276), `LIGHT_PALETTE` (279-410): full palette instances. Comments are in Chinese: "cool slate dark", "cool white slate light", "brand cyan-green".
- `theme() -> &'static ThemePalette` (414-420): picks light or dark from `githalo::theme::is_light()` (line 415).
- `enum Icon` (423-481): about 60 kinds (Add, Branch, Merge, Calendar, CherryPick, Chevrons, Close, CollapseAll/ExpandAll, Compare, Copy, DiffApplyLeft/Right, DiffRevert, Download/DownloadTray/Upload, Eye/EyeOff, File, Folder, Fetch, Globe, HeadTag, HistoryClock, ListTree, Maximize, Minus, More, PanelBottom/Left/Right, Refresh, Reload, RepoBook, Repositories, Rollback, Search, Settings, Shelve, Stack, Star/StarFilled, Tag variants, Target, and two Linux-only window icons).
- `icon(kind, color) -> impl IntoElement` (483-485) at 1 rem; `icon_sized` (487-489) at a given px size.
- `icon_canvas(kind, color: Option<u32>, base_stroke) -> Canvas` (491-1009): paints each icon as stroke and optional fill paths on a 16-unit grid, scaled by width/16 (line 499). `color: None` means the current text colour (line 498).
- `dot(window, center, diameter, color)` (1011-1021): filled circle via `paint_quad`.
- `selection_bar()` (1023-1032): a 2.5 px brand-coloured bar on the left edge.
- `vertical_rule()` (1034-1040): 1x15 px separator.
- `elide(text) -> Div` (1042-1044): single-line truncation.
- `icon_button(id, kind, label) -> Stateful<Div>` (1046-1071): 1.6875 rem square, role Button, `aria_label`, `tab_index(0)`, focus ring, tooltip with the label, hover background. `Icon::Fetch` is special: muted text colour and brand colours on hover (1048, 1062-1065, 1070).
- `text_button` (1073-1079) and `command_button` (1081-1088): both call `action_button`; `text_button` always enables availability.
- `enum ButtonAvailability { Enabled, Checking, Disabled }` (1092-1097): `for_refresh(enabled, checking)` (1100-1108); `enabled()` (1110-1112); `describe()` (1114-1123) adds an aria description and tooltip text `githalo::tr!(NAV_CHECKING_STATE)` only in the Checking state (1116-1119). `From<bool>` (1126-1130): true is Enabled, false is Disabled.
- `icon_text_button(id, leading_icon, text, primary, availability)` (1132-1146).
- `action_button` (1148-1207): private core. Primary style uses `primary_bg` and medium weight; disabled uses subtle text and card background; hover and focus only when enabled (1196-1201). Checking keeps the tone but no action (test at 1516-1524).
- `danger_button(id, text, enabled)` (1209-1239): red-tinted; hover and focus only when enabled.
- `vertical_splitter(id, width, hint, dragging)` (1241-1268): role Splitter, `aria_label(hint)`, tooltip, `ResizeLeftRight` cursor; shows a 2x32 px brand sash while dragging (1259-1267). It does not set `tab_index` (see section 7).
- `HORIZONTAL_SPLITTER_HEIGHT = 6 px` (1270); `horizontal_splitter(id)` (1272-1289): `ResizeUpDown` cursor, hover background, 26x2 px grip. No role, label or tooltip.
- `PILL_HORIZONTAL_PADDING` (1291) and `PILL_TEXT_REMS = 0.6875` (1292); `pill(text, bg, border, fg)` (1294-1307): small rounded label.
- `workspace_tab(id, label, active)` (1309-1342): role Tab, `aria_selected`, `tab_index(0)`, hover, focus ring; active uses panel colour and medium weight.
- `app_mark(size)` (1344-1353): the logo, PNG `include_bytes!` from `../../../docs/design/githalo-logo.png` (line 1349) and cached in a `OnceLock` (1345).
- `saved_at_label(unix_secs) -> String` (1355-1363): local time `YYYY-MM-DD HH:MM`; empty string on an invalid timestamp.
- `workspace_header` (1365-1371) and `workspace_header_with_badge` (1373-1418): title (1.02 rem semibold, optional badge) over a muted context line, panel background, bottom border.
- `workspace_empty(symbol, title, detail)` (1420-1459): centred icon tile, title and detail.
- `empty(text)` (1461-1473): centred muted text.
- `struct Tooltip(SharedString)` (1475-1493) with `Render` impl (1477-1492): popup background, 320 px max width.
- `tooltip(content: String)` (1495-1497) and `shared_tooltip(content)` (1499-1503): build a new `Tooltip` entity each time the tooltip shows (1502).
- `optional_icon(kind, color) -> AnyElement` (1505-1510): icon or a blank 1 rem placeholder.
- Test module (1512-1525): `checking_preserves_the_tone_but_cannot_enable_an_action`.

Callers (grep, count of matches per screen; `components.rs` has 56 internal matches): the icon, button and tooltip helpers are used across `admin.rs` (370), `branches.rs` (100), `change_menu.rs` (113), `cherry_pick.rs` (113), `daily.rs` (163), `file_viewer.rs` (114), `history.rs` (295), `nested.rs` (42), `operations.rs` (94), `overlay.rs` (66), `rebase.rs` (75), `repo_ops.rs` (219), `shelf.rs` (81), `sidebar.rs` (230), `stash.rs` (92), `toolbar.rs` (27), `updater_ui.rs` (51), `worktrees.rs` (156) and 30 more files.

### 2.4 `client/src/ui/operations.rs` (2293 lines, fully read, 1-2293)

Purpose: the git-operation dialogs and menus. These cover new branch, set upstream, rename and delete branch, commit, pull, push, the remote-review preview (which shows what a pull or push would do before it runs), and checkout-then-pull. The conflict resolver is not in this file. The file is an `impl DesktopView` extension, so state lives on `DesktopView`, `self.workspace.daily`, `self.workspace.repo_ops` and `self.daily_ui`.

Types:
- `enum ReviewDialog { Commit { push_after }, Pull { strategy, branch_ref }, Push { force_with_lease, up_to: Option<(oid, subject)>, branch_ref } }` (lines 23-37). Owns what the user chose.
- `upstream_label(&LocalBranch) -> Option<String>` (39-42): strips `refs/remotes/`.
- `branch_matches_preview(expected, preview) -> bool` (44-49).
- `ReviewDialog::blocked_fast_forward(&review)` (52-60): a fast-forward-only pull is blocked when the branch is current and known to have diverged.
- `ReviewDialog::title()` (62-78), `confirm_label()` (80-95): strings only.
- `ReviewDialog::matches(target, review)` (97-114): a dialog only accepts a review that has the same target, operation and branch.
- `struct RemoteReviewState` (119-126): `choices: OnceCell<Vec<RemoteChoice>>`, `expanded`, `scroll: ScrollHandle`, `show_progress`, `progress_timer`.
- `struct RemoteChoice` (128-135): branch, `current`, `count` (behind for pull, ahead for push), `destination`, `last: Option<Arc<RemotePreview>>` (display-only, comment at 133).
- `RemoteChoice::diverged` (137-143), `matches` (145-147).
- `RemoteReviewState::new(cx) -> Box<Self>` (151-155) and `start_validation` (157-176): after a 160 ms timer (line 162) it sets `show_progress` so the "loading" line only appears for slow checks. Replacing the task cancels the old timer.
- `RemoteReviewState::active` (178-183), `accepts` (185-193): a late preview is accepted only if it still matches the selected row.
- `struct BranchForm` (205-210) and `struct SetUpstreamForm` (212-219).

Functions on `DesktopView`:
- `open_branches` (222-234): opens the Branches menu when writes are allowed; dispatches `LoadBranches` if not loading.
- `branch_menu_items` (236-370): "New branch" item, then up to 120 local branches (`MAX_MENU_BRANCHES`, line 280). Each row has a switch item and a "more" icon button that opens branch actions. Current branch shows a tick (line 301). Branches checked out in another worktree or while writes are blocked are shown as labels only (302-303). A hidden-count note appears when there are more (361-368).
- `branch_action_items` (372-574): back, checkout (398-417), merge into current (418-430), rebase current onto branch (431-441), pull/fast-forward (454-489), push (490-512), set upstream (514-533), rename (534-549), safe or force delete (551-571; not for current or occupied branches).
- `open_branch_form` (576-597), `create_branch` (599-630; requires non-empty trimmed name, rejects while IME composing, line 613), `new_branch_dialog` (632-698; checkbox "switch after creation", `checkout` toggles, lines 657-681).
- `open_set_upstream_dialog` (700-730): fires `RepoOpAction::LoadRemoteBranches` (line 728).
- `confirm_set_upstream` (732-767), `set_upstream_dialog` (769-923): suggestion chips from remote branches (789-834, click fills the field, lines 822-825), "unset upstream" danger button (883-900), save (910-920).
- `prepare_remote` (925-932), `prepare_remote_for_branch` (934-967): opens the review with pull strategy `self.default_pull_strategy`.
- `switch_remote_review_branch(index, cx)` (969-1037): changes the target inside an open review. It resets `force_with_lease` to false (line 1020) so consent does not carry over to another destination.
- `checkout_and_pull_review_branch` (1039-1073): sets `pending_pull_after_switch` (line 1064), then switches branch.
- `prepare_push_up_to(oid, subject)` (1075-1101): pushes up to a chosen commit.
- `open_git_review` (1103-1124), `confirm_git_review` (1126-1219): checks guards, then dispatches `ConfirmCommit` or `ConfirmRemote`. For pull it saves the chosen strategy to preferences (1185-1186) when the branch is current. Push uses fast-forward-only pull and `force_with_lease` (1206-1212).
- `inspect_review_branch` (1223-1255): from a failed preview, opens the upstream form for the branch the review was about. It never submits.
- `git_review_dialog(kind, target, remote, viewport_height, cx)` (1257-1625): the dialog body and footer. Commit preview is a `uniform_list` of patch lines with syntax spans (1365-1377), height clamped 100-270 px (1352, 1381). Commit "skipped checks" notice when `commit_no_verify` (1314-1316). Footer: progress text, cancel, confirm (danger style for force push, 1492-1497), "try fast-forward" or "checkout and pull" (1498-1535).
- `remote_review(preview, dialog_kind, state, cx)` (1627-2056): from/to endpoints (1668-1716), "technical details" toggle (1717-1750) that shows branch, tip, upstream, remote, ref and URL (1751-1800), pull strategy chooser of FastForwardOnly, Merge, Rebase (1825-1898; enabled only if the branch is current; tooltip on each), divergence note (1812-1824), push: `up_to` pill (1924-1949), force-with-lease toggle and warning (1950-2004), outgoing commits list, first 6 shown (2025-2046).
- `populate_remote_choices` (2058-2118): builds the choices once from `snapshot.quick_branches(...)`. Counts come from the branch summary when it is not stale (2087, 2099-2107).
- `remote_branch_quick_switcher` (2120-2208): pills for each candidate, with arrows and counts (`↓` behind, `↑` ahead, "current" marker). Tooltip when the name is longer than 14 characters (2194). Click calls `switch_remote_review_branch` (2199).
- `review_buttons(id, label, enabled, confirm fn, cx)` (2210-2234): cancel plus command button.

Free functions:
- `menu_label(label, subtitle)` (2237-2256): records the menu height (42 px with subtitle, 27 px without, line 2239).
- `review_label` (2258-2265): fixed label width 4.5 rem for Chinese, 7.5 rem otherwise (2260).
- `review_detail(label, value)` (2267-2282): a row with `role Label` and aria text `label value`.
- `branch_label(reference, oid)` (2284-2293): branch name, or "detached HEAD" with the first 8 characters of the oid.

Callers (grep for the main entry points): files that reference them include `toolbar/actions.rs`, `sidebar.rs`, `sidebar/group_status.rs`, `repo_tabs.rs`, `repo_ops.rs`, `overlay.rs`, `rebase.rs`, `daily.rs`, `branches.rs`, `app_menu.rs`, `change_menu.rs`, `cherry_pick.rs`, `file_viewer.rs`, `admin.rs`, plus `worktrees.rs`, `stash.rs` and `shelf.rs` (all in this slice). The exact call sites per method were not enumerated (see section 8).

### 2.5 `client/src/ui/shelf.rs` (1191 lines, fully read, 1-1191)

Purpose: the "Shelf" sub-tab of the Stash panel. A shelf is a named, saved patch of selected changes. The user can browse shelves, see the files in one, view its diff, restore some or all files (unshelve), delete a shelf, and shelve current changes. It shares the patch renderer with history.

Types:
- `struct ShelfUi` (23-34): UI-only state per DesktopView: active worktree, selected entry id, `checked_files: BTreeSet<PathBuf>` (which files will be restored), three `UniformListScrollHandle`s (entries, files, diff), loaded `patch: Option<(Arc<str>, Rc<ParsedPatch>)>`, `patch_loader`, `diff_block_idx`.
- `ShelfUi::patch_rc` (37-39), `rehighlight_patch` (41-45).
- `struct ShelveForm { target, paths, name_input, keep_local }` (48-53).
- `struct UnshelveDialog { snapshot, entry, keep_entry, paths }` (55-60).
- `struct DeleteShelfDialog { snapshot, entry }` (62-65).

Functions on `DesktopView`:
- `sync_shelf_view` (68-125): resets scroll and selection when the active worktree changes (70-76). When the selected shelf changes, it checks every file of that shelf by default (85-91). It also re-parses the diff when the text or tab size changes (94-123), and cancels the loader when there is no diff (97).
- `scroll_fullscreen_shelf_diff_to_line` (127-139): centres the requested line.
- `jump_shelf_diff_block(delta)` (141-179): next or previous change block; wraps at both ends (153-161). Side-by-side and unified use different block lists (145-149, 163-174).
- `dispatch_shelf` (181-183), `shelf_patch_available` (185-187: panel is Stash and sub-tab is Shelf), `shelf_patch_open` (189-191), `show_shelf_patch` (193-198), `close_shelf_patch` (200-203).
- `open_shelve_dialog(paths)` (205-241): requires writes and an active worktree. Default name is "Shelve <path>" for one path, empty for several (217-221). Opens the dialog and focuses the name field.
- `shelf_snapshot()` (243-249): only shows a snapshot for the active worktree.
- `shelf_entries_body` (251-369): the shelf list. Rows are 50 px high, with name, branch pill, file count and save time. Click selects the entry (335-344). Empty and loading states (358-360).
- `shelf_file_list(selected, cx)` (371-496): the file rows of the selected shelf, 24 px high. Status letter colours: A green, U or ? untracked, D red, R or C amber, other blue (386-392). `?` is shown as `U` (393-397). Each row has a restore checkbox that stops propagation (441-459) and a click that selects the file (470-479).
- `shelf_operation_items` (498-524): "delete shelf" menu item, which opens the delete dialog only when that entry is still selected and writes are allowed (512).
- `shelf_patch(_available, cx)` (526-730): the main pane. No selection shows error with retry, loading, or "Shelve changes" empty state (527-561). Otherwise: a header with the shelf name and "Shelf · branch · time" (563-575, 616), a "restore selected (N)" button (570, 618-619), a more-actions menu button (645-656), a "patch files" count row (670-677, list height 26 px per file, clamped to 1-4 rows plus 8 px), a toolbar with whitespace controls, mode toggle and fullscreen (678-711), then the patch view or an error (712-729).
- `render_fullscreen_shelf_diff` (732-937): fullscreen layout. Previous and next change block (770-790), previous and next file with counter (799-842), restore and more actions (861-895). Error, loading and patch states (897-928).
- `shelve_dialog` (939-1007): shows scope (all non-conflicted changes, or the chosen paths), name field, "keep local changes" checkbox (save a copy only, 966-991), note (992-999), confirm button.
- `submit_shelve` (1009-1028): reads the name (not trimmed, line 1022), skips while IME composing, dispatches `ShelfAction::Shelve`.
- `unshelve_dialog` (1030-1136): lists the paths to restore (scrollable, max 120 px), "keep shelf entry after restoring" checkbox (1073-1101, shown only when the restore is a full one), and confirm dispatches `ShelfAction::UnshelveFiles` (1121-1131).
- `delete_shelf_dialog` (1138-1190): warning that the patch will be removed permanently, danger confirm, dispatches `ShelfAction::Delete` (1177-1186).

Callers (grep): `open_shelve_dialog` is called from `app_menu.rs:865`, `daily.rs:1753, 3233, 3466, 4402`, `toolbar/actions.rs:146`, `stash.rs:396` and `shelf.rs:557`. The dialog bodies are dispatched from `overlay.rs:2735, 2741, 2747`; `MenuKind::ShelfActions` goes to `shelf_operation_items` at `overlay.rs:1562`. `Dialog::Shelve`, `Dialog::Unshelve` and `Dialog::DeleteShelf` are declared at `overlay.rs:209-211` (the variant bodies are not in this slice).

### 2.6 `client/src/ui/stash.rs` (1481 lines, fully read, 1-1481)

Purpose: the Stash panel. It has two sub-tabs: "Stash" (git's native stash refs) and "Shelf" (the `shelf.rs` view, combined here at line 402-405). The Stash sub-tab lists entries, shows the changed files of the selected entry, shows the diff or an image preview, and offers save, apply, pop, branch-from-stash and drop.

Types:
- `struct StashUi` (25-40): worktree, selected entry, files (`Arc<Vec<StashFile>>`), selected file, `holding` plus `hold_timer` and `hold_expired` (a 160 ms hold that blocks clicks while a diff is loading, lines 97-123), three scroll handles, patch, patch loader, `diff_block_idx`.
- `StashUi::patch_rc`, `rehighlight_patch` (42-51).
- `struct StashSaveForm { snapshot, input, include_untracked, keep_index }` (54-59).
- `enum StashOperation { Apply, Pop, Drop, Branch }` (61-67).
- `struct StashReview { snapshot, entry, operation, restore_index, branch_input: Option<Entity<TextField>> }` (69-75); `title()` (78-85).

Functions on `DesktopView`:
- `sync_stash_view` (89-163): resets scroll on worktree change. While files or diff are loading it holds the old view for up to 160 ms (97-123, 160 ms at line 113). It re-parses the patch when the diff text or tab size changes (134-161).
- `scroll_fullscreen_stash_diff_to_line` (165-177), `jump_stash_diff_block` (179-217; same logic as shelf, see section 7).
- `dispatch_stash` (219-221); `stash_patch_available` (223-225: Stash panel and Stash sub-tab); `stash_patch_open` (227-229); `show_stash_patch` (231-234); `close_stash_patch` (236-239).
- `stash_snapshot` (241-247), `stash_can_write` (249-251: daily writes allowed, not loading, snapshot present).
- `combined_stash_panel(cx)` (253-414): header with sub-tabs "Stash (n)" and "Shelf (n)" (271-322; hover shows a hint, 310-312; click switches sub-tab and previews the first file, 313-320), reload icon (359-376), "Save" or "Shelve" button (377-400). Availability uses `ButtonAvailability::for_refresh` (262-269). Empty state when there is no active worktree (254-256).
- `stash_entries_body` (416-442): entry list, loading, "no entries" and "unavailable" states. A red one-line error row with tooltip (430-441).
- `stash_entries` (444-470): virtual list "stash-entries".
- `stash_entry_row` (472-544): 51 px row with `stash@{n}` selector, cleaned title (`stash_title`), and time. First click selects; click again on the selected row opens the diff and previews the first file (527-541).
- `stash_patch(available, cx)` (546-746): the main pane. No-selection states (loading, error with retry, "save stash" empty state, 547-580). Header with title, context (`stash@{n} · origin · time`) and "apply (keep)" button (608-649). "More" menu (650-664). Changed-files heading (666-670), file list height 29 px per row, clamped to 1-4 rows plus 8 px (628, 671-679). Toolbar with diff whitespace controls, context toggle, diff mode toggle and fullscreen (680-726). Image preview when the file is an image (581-583, 608-609). Holding overlay (743-745).
- `render_fullscreen_stash_diff` (748-974): fullscreen header with prev or next block (hidden for images, 790-812), prev or next file with counter (821-864), "loading" tag, path, part and title pills (865-894), whitespace controls, context toggle, mode toggle, apply, more (895-936). Body: error, image, loading, patch, ignored-whitespace note, or "no displayable text diff" (938-965).
- `stash_operation_items` (976-1010): menu items "Apply and remove" (Pop), "Restore to new branch" (Branch), separator, "Delete stash" (Drop). Each re-checks that the selected entry is still the same one (1004).
- `stash_files` (1012-1040) and `stash_file_row` (1042-1108): 25 px rows, with part label (Staged, Unstaged, Untracked) and the path. Renames show `old → new` (`stash_path`, 1476-1481). Click selects the file unless holding (1095-1106).
- `stash_diff_list` (1110-1139): patch view with labels "Base" and "Stashed"; expand-omitted is available when not full context (1111-1127).
- `open_stash_save` (1141-1167) and `confirm_stash_save` (1169-1186): message is trimmed; options are include untracked and keep index. `save_stash_dialog` (1188-1240).
- `open_stash_review(operation)` (1242-1278): for Branch it creates a name field and subscribes to changes (1257-1262). Opens `Dialog::ReviewStash`.
- `confirm_stash_review` (1280-1317): maps the operation to `StashAction::Restore` (Apply or Pop with `restore_index`, or Branch with a trimmed name) or `StashAction::Drop`.
- `stash_review_dialog` (1319-1397): description per operation (1320-1329), details (repository, branch, entry, message, commit, base for Branch), "restore index state" toggle for Apply and Pop (1356-1378), name field for Branch (1379-1389), confirm.
- `stash_dialog_can_write` (1399-1403) and `stash_review_can_write` (1405-1411: Branch needs a non-empty, non-composing name).
- Free functions: `stash_pane_heading` (1414-1423), `stash_dialog_body` (1425-1427), `stash_option` (1429-1450, a checkbox row), `stash_title` (1452-1463: strips "On <branch>: " and "WIP on <branch>: " prefixes), `stash_selector` (1464-1466: `stash@{n}`), `part_label` (1468-1474), `stash_path` (1476-1481).

Callers (grep): `combined_stash_panel` is called from `sidebar.rs:1389` (the Panel::Stash arm). `sync_stash_view` is called from `ui.rs:731, 1478, 2493`. The fullscreen body is chosen at `ui.rs:2167`. `shelf.rs` supplies `shelf_entries_body`, which this file calls at line 404. `stash.rs` calls `open_shelve_dialog` at line 396 and `dispatch_shelf` at line 374. Stash dialogs are dispatched from `overlay.rs:2559, 2567`; `MenuKind::StashActions` goes to `stash_operation_items` at `overlay.rs:1561`.

### 2.7 `client/src/ui/worktrees.rs` (2346 lines, fully read, 1-2346)

Purpose: the Worktrees panel. It lists the main and linked worktrees of the selected repository, filters them, and opens them. It offers create (with a path picker), remove (with dirty and branch options), lock and unlock, prune, pin to the board, and sync with main (rebase, merge or fast-forward, with an autostash option). Each row shows its status badges.

Types:
- `struct WorktreeRows` (31-38): cache of the visible row indices, keyed by `version`, `query`, `locale` and the main branch label.
- `struct WorktreesUi` (39-44): cache in a `RefCell`, `owner_id`, `scroll`, `filter_input` (a search field).
- `WorktreesUi::new(cx)` (46-64): creates the search field; any change scrolls to the top (50-56).
- `struct CreateWorktreeForm` (66-75), `RemoveWorktreeDialog` (77-84), `SyncWorktreeDialog` (86-95).

Functions on `DesktopView`:
- `sync_worktrees_view` (98-104): resets scroll and filter when the selected repository changes.
- `worktrees_panel(cx)` (106-403): header with "Worktree" and count, reload, "New" button (writes only). Banners for the active linked worktree (with "Back to main") (322-351), for prunable entries with "Prune" (352-391), and a filter row when there are 5 or more worktrees or a query (392-401). List "worktrees-panel-list" (182-211). Empty states: no matches, no worktrees, loading, unavailable (238-246). A hint when only the main worktree exists (219-236).
- Filter (139-152): case-insensitive, all words must match the branch or the path.
- `worktree_item_menu_items(wt, cx)` (405-695): menu for right-click and the "more" button. Items: resolve conflicts and continue (445-457, only when busy or conflicted), switch (459-470), view local changes or commit (471-481), sync with main (483-496), compare with main (498-529), merge into the active worktree (531-547), separator, open terminal (553-565), reveal in file manager (567-584), copy path (590-599), pin repository board (601-620), lock or unlock (627-656), remove (657-671), prune stale entry (672-691).
- `open_create_worktree_dialog(start_ref)` (697-768): suggests a path from the branch name (710-714) and keeps it in sync until the user edits the path (734-750).
- `create_worktree_dialog` (770-909): branch name (optional), directory with Browse button, start ref, "switch after creation" and "pin to board" checkboxes, errors, cancel and create.
- `pick_create_worktree_directory` (911-985): native folder picker. If the picked folder is not empty, it adds `<repo>-<suffix>` under it (951-971). It sets `path_prompt_open` and suppresses the activation reload for 2 s, then 1.5 s (915-916, 944).
- `submit_create_worktree` (987-1028): needs a path and a start ref; the path goes through `platform::repository_path_input`. Dispatches `RepoOpAction::AddLinkedWorktree`.
- `open_remove_worktree_dialog` (1030-1060): refused for the main or a locked worktree. Uses the cached dirty count.
- `remove_worktree_dialog` (1062-1231): warns about uncommitted files (1088-1104). Options: delete the local branch (1105-1134; off by default; unchecking it clears the force option), force-delete an unmerged branch (1135-1164), and force remove that discards uncommitted changes (1166-1194; shown only when the worktree is dirty or prunable). Confirm dispatches `RepoOpAction::RemoveLinkedWorktree` (1205-1229).
- `sync_worktree_sync_dialog` (1233-1252): when a fresh preview arrives, it applies the recommended strategy and sets autostash when there are local changes.
- `open_sync_worktree_for(path)` (1254-1274): if another worktree is active and editors have unsaved changes, it opens the "unsaved changes" dialog first (1264-1270).
- `force_open_sync_worktree_for` (1276-1336): switches to the worktree, sets the base to the main branch and dispatches `RepoOpAction::PrepareWorktreeSync`. Default strategy is Rebase, autostash off.
- `sync_worktree_dialog` (1338-1814): preview pills (base, target, behind, ahead, 1361-1398); "use this base" banner when an alternate base exists (1400-1459); "already up to date" (1461-1475); incoming commits list, height 22 % of viewport clamped to 72-168 px (1476-1534); strategy cards (1536-1601): fast-forward and merge when there is nothing ahead, rebase and merge otherwise; notes for upstream (1648-1664), merge with dirty files (1666-1683), autostash checkbox for other strategies (1684-1722); an isolation note (1725-1737); confirm dispatches `RepoOpAction::ExecuteWorktreeSync { preview_id, strategy, autostash }` (1796-1809) and dismisses the overlay.
- `render_worktree_row` (1817-2230, free function): 58 px card. Shows the branch or name, icon (repo book for main, branch for others), "Main" and "Active" pills, operation-state badges (rebase, merge, cherry-pick, revert, conflicts, 1985-2040), lock pill with reason tooltip (2041-2065), prunable pill (2066-2090), dirty-count badge with "99+" cap (2100-2164), behind badge (click opens sync when allowed, 2166-2202), ahead badge (2203-2222), and a more button shown only on hover or when active (1932-1946). Click selects; double click on a dirty worktree opens the commit view (1925-1929). Right click opens the item menu (1904-1915).
- Free helpers: `short_oid` (2232-2234), `worktree_display_branch` (2236-2253: "bare", branch, "detached @ oid" or short oid), `sanitize_branch_dir_suffix` (2255-2278: maps path separators, reserved characters and control characters to `-`, trims trailing `-` and `.`), `suggest_worktree_path` (2280-2296: sibling folder `<repo>-<suffix>`), `open_in_terminal` (2298-2346, see section 5).

Callers (grep): `worktrees_panel` from `sidebar.rs:1388`; `sync_worktrees_view` from `ui.rs:733` and `ui.rs:2495`; `open_create_worktree_dialog` from `worktrees.rs:317`, `branches.rs:2278, 2650`; dialog bodies from `overlay.rs:2790-2802`; `MenuKind::WorktreeItem` from `overlay.rs:1568`; `open_in_terminal` only from `worktrees.rs:560`; `reveal_in_file_manager` (defined at `file_viewer.rs:324` and `341`) from `worktrees.rs:579`, `toolbar/actions.rs:172` and others.


## 3. Features

Feature IDs run 09-001 to 09-131, grouped by file. Items marked with a file:line cite the code that gives the behaviour.

### 3.1 Shared: hover fade and scrollbar

- [ ] 09-001 Hover highlights fade in and out with an ease-out curve; reversing mid-fade starts from the current opacity (`hover_fade.rs:21-53`)
- [ ] 09-002 With animation off, a hover highlight snaps to fully on or fully off (`hover_fade.rs:46-52`)
- [ ] 09-003 List scrollbar thumb is drawn only when the list overflows (`scrollbar.rs:14-32, 203-225`)
- [ ] 09-004 Thumb is at least 28 px and sized to the visible share of content (`scrollbar.rs:11, 26-27`)
- [ ] 09-005 Thumb brightens on hover and while dragging (`scrollbar.rs:42-51, 206-207, 249`)
- [ ] 09-006 Drag the thumb to scroll; pointer movement maps to the scroll range (`scrollbar.rs:124-173`)
- [ ] 09-007 A drag keeps working when the pointer leaves the narrow track; release outside ends it (`scrollbar.rs:227-246, 256-262`)
- [ ] 09-008 Click on the track jumps and centres the thumb on the click (`scrollbar.rs:34-40, 149-159`)
- [ ] 09-009 Click on a decorated track jumps to a target such as a diff hunk start (`scrollbar.rs:149-159`)
- [ ] 09-010 Mouse wheel scrolls the list; the event is consumed only when the list moved (`scrollbar.rs:268-275`)
- [ ] 09-011 Any scroll clears a pending deferred scroll so it does not overwrite a drag (`scrollbar.rs:115-116`)

### 3.2 Shared: components

- [ ] 09-012 Dark and light palettes chosen from the global theme state (`components.rs:414-420`)
- [ ] 09-013 About 60 icons are drawn as paths, two of them Linux window controls (`components.rs:423-481, 704-720`)
- [ ] 09-014 Icon buttons have a tooltip, an accessible label, a focus ring and a hover background (`components.rs:1046-1071`)
- [ ] 09-015 The Fetch icon button uses muted text and brand colours on hover (`components.rs:1062-1065`)
- [ ] 09-016 Primary, secondary and disabled command buttons; disabled ones have no hover or focus (`components.rs:1148-1207`)
- [ ] 09-017 "Checking" state keeps the normal look, shows a "checking" tooltip and cannot act (`components.rs:1090-1124, 1516-1524`)
- [ ] 09-018 Danger button is red and acts only when enabled (`components.rs:1209-1239`)
- [ ] 09-019 Vertical splitter: left-right cursor, tooltip, brand sash while dragging (`components.rs:1241-1268`)
- [ ] 09-020 Horizontal splitter: up-down cursor, hover background, grip (`components.rs:1270-1289`)
- [ ] 09-021 Pills: small coloured badge labels (`components.rs:1294-1307`)
- [ ] 09-022 Workspace tab with selected, hover and focus states (`components.rs:1309-1342`)
- [ ] 09-023 Logo mark, decoded once and cached (`components.rs:1344-1353`)
- [ ] 09-024 Saved time shown in local time as `YYYY-MM-DD HH:MM` (`components.rs:1355-1363`)
- [ ] 09-025 Workspace header: title, optional badge, muted context line (`components.rs:1365-1418`)
- [ ] 09-026 Empty-state panel with icon, title and detail text (`components.rs:1420-1459`)
- [ ] 09-027 Single-line text that truncates with an ellipsis (`components.rs:1042-1044`)
- [ ] 09-028 Tooltip popup, at most 320 px wide (`components.rs:1475-1503`)
- [ ] 09-029 Selected rows show a brand bar on the left edge (`components.rs:1023-1032`)
- [ ] 09-030 Centred muted text for empty lists (`components.rs:1461-1473`)

### 3.3 Operations (`operations.rs`)

- [ ] 09-031 Open the Branches menu; branches load on open if not already loading (`operations.rs:222-234`)
- [ ] 09-032 Branches menu shows up to 120 local branches and a note for the rest (`operations.rs:280, 361-368`)
- [ ] 09-033 Current branch has a tick; a branch checked out elsewhere is info only (`operations.rs:285-303`)
- [ ] 09-034 Switch branch from the menu (checkout) (`operations.rs:307-326, 398-417`)
- [ ] 09-035 "More" button on a branch row opens its actions (`operations.rs:338-356`)
- [ ] 09-036 Merge a chosen branch into the current HEAD (`operations.rs:418-430`)
- [ ] 09-037 Rebase the current branch onto a chosen branch (`operations.rs:431-441`)
- [ ] 09-038 Pull or fast-forward a branch from its upstream (`operations.rs:454-489`)
- [ ] 09-039 Push a branch (`operations.rs:490-512`)
- [ ] 09-040 Set or change the upstream, with suggestions from remote branches (`operations.rs:514-533, 769-923`)
- [ ] 09-041 Unset the upstream with a danger button (`operations.rs:883-900`)
- [ ] 09-042 Rename a branch (`operations.rs:534-549`)
- [ ] 09-043 Delete a branch, safe or forced (`operations.rs:551-571`)
- [ ] 09-044 New-branch dialog: name, start point, "switch after creation" checkbox (`operations.rs:576-698`)
- [ ] 09-045 New branch name is trimmed; an empty name shows a message and keeps focus (`operations.rs:613-622`)
- [ ] 09-046 Remote review: preview what a pull or push would do before it runs (`operations.rs:925-967, 1257-1625`)
- [ ] 09-047 Switch the target branch inside an open review through quick pills (`operations.rs:969-1037, 2120-2208`)
- [ ] 09-048 Pull strategy: fast-forward only, merge or rebase (`operations.rs:1825-1898`)
- [ ] 09-049 Confirmed strategy is saved as the default when the branch is current (`operations.rs:1183-1187`)
- [ ] 09-050 Force-with-lease push shows a warning; the choice resets when the target changes (`operations.rs:1950-2004, 1020`)
- [ ] 09-051 Push up to a chosen commit (shown as a pill with its subject) (`operations.rs:1075-1101, 1924-1949`)
- [ ] 09-052 Outgoing commits list before a push, first six shown (`operations.rs:2025-2046`)
- [ ] 09-053 Checkout and pull a diverged branch in one step (`operations.rs:1039-1073, 1523-1535`)
- [ ] 09-054 From a failed review, open the branch settings without submitting (`operations.rs:1223-1255, 1441-1450`)
- [ ] 09-055 Commit review: list of changed files and patch lines with syntax colours (`operations.rs:1301-1387, 1365-1377`)
- [ ] 09-056 Commit review: "push after committing" toggle (`operations.rs:1338-1347`)
- [ ] 09-057 Commit review: notice when hooks are skipped (`operations.rs:1314-1316`)
- [ ] 09-058 Technical details toggle: branch, tip, upstream, remote, ref, URL (`operations.rs:1717-1800`)
- [ ] 09-059 Set-upstream suggestions: click a remote branch to fill the field (`operations.rs:789-834, 822-825`)
- [ ] 09-060 Confirm stays off while the preview loads; progress text appears after 160 ms (`operations.rs:157-176, 1481-1522`)
- [ ] 09-061 Cancel closes any review or form (`operations.rs:1618-1621, 2225-2227`)
- [ ] 09-062 Path shown with a middle ellipsis and a tooltip (`operations.rs:1560-1569`)
- [ ] 09-063 While remote branches load, a message shows; with none, "fetch first" hint (`operations.rs:789-834`)
- [ ] 09-064 Diverged fast-forward note explains why the pull is blocked (`operations.rs:1812-1824`)
- [ ] 09-065 Tooltips on pull strategies and on long branch names in the switcher (`operations.rs:1878-1880, 2194`)
- [ ] 09-066 The `Confirm` action submits the new-branch and set-upstream forms (the key bound to it is not in this slice) (`operations.rs:645, 842`)

### 3.4 Shelf (`shelf.rs`)

- [ ] 09-067 Shelf list: 50 px rows with name, branch, file count and time; click selects (`shelf.rs:251-369`)
- [ ] 09-068 Shelf file rows show a status letter in colour; `?` shows as `U` (`shelf.rs:371-397`)
- [ ] 09-069 Each file has a checkbox to choose what to restore; all files are checked on select (`shelf.rs:85-91, 441-459`)
- [ ] 09-070 Restore selected files (unshelve); a partial restore keeps the shelf (`shelf.rs:526-635, 1030-1136`)
- [ ] 09-071 Keep the shelf after restoring (checkbox on a full restore) (`shelf.rs:1073-1101`)
- [ ] 09-072 Delete a shelf from the more menu, with a warning and danger confirm (`shelf.rs:498-524, 1138-1190`)
- [ ] 09-073 Shelve dialog: optional name, scope, "keep local changes" option (`shelf.rs:205-241, 939-1007`)
- [ ] 09-074 Shelve submit: name is not trimmed; IME composition blocks submit (`shelf.rs:1009-1028`)
- [ ] 09-075 Shelf diff with whitespace, mode and fullscreen controls (`shelf.rs:678-711`)
- [ ] 09-076 Fullscreen shelf diff with previous and next change, and file navigation (`shelf.rs:732-937, 141-179`)
- [ ] 09-077 Retry buttons on shelf list and shelf patch load errors (`shelf.rs:526-537, 712-725`)
- [ ] 09-078 Loading states for shelf list and patch (`shelf.rs:358, 576-579`)

### 3.5 Stash (`stash.rs`)

- [ ] 09-079 Sub-tabs "Stash (n)" and "Shelf (n)" with a hover hint; click switches and previews the first file (`stash.rs:253-322`)
- [ ] 09-080 Reload button for stashes or shelves (`stash.rs:359-376`)
- [ ] 09-081 Save button for stashes, or Shelve for shelves; disabled while loading (`stash.rs:262-269, 377-400`)
- [ ] 09-082 Save-stash dialog: optional message, include untracked, keep index (`stash.rs:1141-1240`)
- [ ] 09-083 Click a stash row to select it; click again to open its diff and preview the first file (`stash.rs:472-544`)
- [ ] 09-084 Stash row shows `stash@{n}`, a cleaned title (the "On <branch>:" prefix is removed) and time (`stash.rs:472-486, 1452-1466`)
- [ ] 09-085 Changed-files list with Staged, Unstaged or Untracked label; renames show `old → new` (`stash.rs:1012-1108, 1476-1481`)
- [ ] 09-086 Image files in a stash get an image preview (`stash.rs:581-583, 608-609`)
- [ ] 09-087 Toggle diff context (full file or hunks) (`stash.rs:690-704`)
- [ ] 09-088 Expand an omitted region to open the fullscreen diff (`stash.rs:1111-1127`)
- [ ] 09-089 Apply (keep the stash), with optional restore of the index (`stash.rs:1242-1317, 1356-1378`)
- [ ] 09-090 Pop (apply and remove) from the more menu (`stash.rs:976-1008, 1296-1300`)
- [ ] 09-091 Restore a stash to a new branch with a name (`stash.rs:1302-1312, 1379-1389`)
- [ ] 09-092 Delete (drop) a stash, after a review dialog (`stash.rs:1301, 1325-1327`)
- [ ] 09-093 A 160 ms hold over the diff blocks clicks while a loading diff settles (`stash.rs:89-123, 743-745`)
- [ ] 09-094 Stash list error shows its first line with a tooltip (`stash.rs:430-441`)
- [ ] 09-095 Fullscreen stash diff: previous and next change, file navigation with counter (`stash.rs:748-974`)
- [ ] 09-096 Stash more menu items re-check that the selected entry is still the same (`stash.rs:1004`)
- [ ] 09-097 The `Confirm` action submits the save and review dialogs (`stash.rs:1192-1194, 1381-1383`)

### 3.6 Worktrees (`worktrees.rs`)

- [ ] 09-098 Worktree list: main first, then linked; branch or detached label, folder name, path (`worktrees.rs:1817-2230`)
- [ ] 09-099 Filter box: every typed word must match the branch or the path; shown with 5 or more worktrees (`worktrees.rs:129, 139-152, 392-401`)
- [ ] 09-100 Banner for the active linked worktree with "Back to main" (`worktrees.rs:322-351`)
- [ ] 09-101 Banner for stale (prunable) worktrees with a Prune button (`worktrees.rs:352-391`)
- [ ] 09-102 Click a row to select that worktree (`worktrees.rs:1922-1930`)
- [ ] 09-103 Double click a worktree with changes opens its commit view (`worktrees.rs:1925-1929`)
- [ ] 09-104 Right click or the "more" button opens the item menu (`worktrees.rs:1904-1915, 1932-1946`)
- [ ] 09-105 "Resolve conflicts and continue" menu item for busy or conflicted worktrees (`worktrees.rs:445-457`)
- [ ] 09-106 "Switch worktree" menu item (`worktrees.rs:458-470`)
- [ ] 09-107 "View local changes / commit" menu item (`worktrees.rs:471-481`)
- [ ] 09-108 Sync with main from the menu or the behind badge (`worktrees.rs:483-496, 2166-2202`)
- [ ] 09-109 Compare with the main worktree (`worktrees.rs:498-529`)
- [ ] 09-110 Merge the worktree's branch into the active worktree (`worktrees.rs:531-547`)
- [ ] 09-111 Open a terminal in the worktree folder (`worktrees.rs:553-565, 2298-2346`)
- [ ] 09-112 Reveal the worktree folder in the file manager (`worktrees.rs:567-584`)
- [ ] 09-113 Copy the path to the clipboard (`worktrees.rs:590-599`)
- [ ] 09-114 Pin the worktree's repository to the board (`worktrees.rs:601-620`)
- [ ] 09-115 Lock or unlock a linked worktree (`worktrees.rs:627-656`)
- [ ] 09-116 Remove a linked worktree; warns about uncommitted files; force option (`worktrees.rs:657-671, 1062-1231`)
- [ ] 09-117 Remove dialog: also delete the local branch (off by default) and force-delete an unmerged branch (`worktrees.rs:1105-1164`)
- [ ] 09-118 Prune a stale worktree entry from its menu (`worktrees.rs:672-691`)
- [ ] 09-119 Create worktree dialog: folder suggested from the branch name until edited by hand (`worktrees.rs:697-768, 2280-2296`)
- [ ] 09-120 Browse for a folder; a non-empty folder gets a `<repo>-<suffix>` subfolder (`worktrees.rs:911-985`)
- [ ] 09-121 Create-worktree checkboxes: switch after creation; pin to board (`worktrees.rs:830-879`)
- [ ] 09-122 Create worktree submit: path and start ref are required; path is normalised (`worktrees.rs:987-1028`)
- [ ] 09-123 Sync dialog: strategy cards (fast-forward or merge when nothing is ahead; rebase or merge otherwise) (`worktrees.rs:1536-1601`)
- [ ] 09-124 Sync dialog: alternate base banner with "use this base" (`worktrees.rs:1400-1459`)
- [ ] 09-125 Sync dialog: incoming commits list; shows latest N of total when truncated (`worktrees.rs:1476-1534`)
- [ ] 09-126 Sync dialog: autostash checkbox, and warnings for rebase on tracked branches and for merge with dirty files (`worktrees.rs:1648-1722`)
- [ ] 09-127 Worktree badges: operation state (rebase, merge, cherry-pick, revert, conflicts), locked, prunable, dirty count capped at "99+" (`worktrees.rs:1985-2164`)
- [ ] 09-128 Hover hint shows the full path and "click to switch" (`worktrees.rs:1892-1903`)
- [ ] 09-129 Switching worktree with unsaved editors asks first (`worktrees.rs:1254-1274`)
- [ ] 09-130 Empty states: loading, no matches, no worktrees, unavailable; hint when only main exists (`worktrees.rs:219-246`)
- [ ] 09-131 Reload and New worktree buttons in the panel header (`worktrees.rs:289-320`)


## 4. UI

Views in this slice. Heights are the code's own values. All views use GPUI's native `uniform_list` scrolling (`track_scroll`), not the custom `ListScrollbar`; grep found no use of `ListScrollbar` in these four screens.

**Worktrees panel** (sidebar Panel::Worktrees, `sidebar.rs:1388`). Header 2.5 rem: "Worktree" with count pill, reload, "New" button. Optional banners (active linked worktree, prunable count), optional filter field (shown at 5+ worktrees or when a query exists). List rows 58 px in a 62 px slot. Opens by selecting the Worktrees panel; no dialog.

**Worktree item menu** (`MenuKind::WorktreeItem`, `overlay.rs:1568`). Opened by right click on a row (`worktrees.rs:1904-1915`) or the row's more button (`worktrees.rs:1932-1946`). Items as in 09-102 to 09-118. Each item closes the menu first.

**Create-worktree dialog** (`Dialog::CreateWorktree`, `overlay.rs:2790`). Fields: new branch (optional), directory (text plus Browse), start ref; checkboxes "switch after creation" (on by default) and "pin to board" (off by default); error line; Cancel and Create (`worktrees.rs:770-909`). Confirm action submits (`worktrees.rs:783-785`).

**Remove-worktree dialog** (`Dialog::RemoveWorktree`, `overlay.rs:2796`). Warnings and checkboxes as in 09-116 and 09-117. Danger confirm. No typed confirmation (`worktrees.rs:1062-1231`).

**Sync-worktree dialog** (`Dialog::SyncWorktree`, `overlay.rs:2802`). Body scrolls; its max height is viewport minus 146 px (`worktrees.rs:1771`). Incoming commit list 72-168 px (22 % of viewport). Confirm is off until the preview shows behind commits.

**Stash panel** (sidebar Panel::Stash, `sidebar.rs:1389`). Header with sub-tabs, reload, save or shelve button. Left column: entries list (rows 51 px). Right side: selected entry's header (apply, more menu), changed-files list (rows 29 px per file, height clamped to 1-4 files, plus 8 px), toolbar (whitespace, context, mode, fullscreen), and the diff or image. A 160 ms hold overlay covers the pane while loading (`stash.rs:743-745`).

**Fullscreen stash/shelf diff** (`ui.rs:2167-2168`, body functions in `stash.rs:748-974` and `shelf.rs:732-937`). Header row with change-block and file navigation, title and path pills, whitespace, context, mode, apply or restore, more menu. Opened from the fullscreen button or by expanding an omitted region.

**Stash save dialog** (`Dialog::SaveStash`, `overlay.rs:2559`): message field, include untracked, keep index (`stash.rs:1188-1240`).

**Stash review dialog** (`Dialog::ReviewStash`, `overlay.rs:2567`): details, restore-index toggle (Apply, Pop), name field (Branch), confirm labelled by operation (`stash.rs:1319-1397`).

**Stash more menu** (`MenuKind::StashActions`, `overlay.rs:1561`): Pop, Restore to new branch, separator, Delete (`stash.rs:976-1010`).

**Shelf sub-tab** (same panel). Entries list (rows 50 px), file list (rows 24 px, height clamped to 1-4 rows plus 8 px), shelf patch pane with header (restore selected, more menu), toolbar (`shelf.rs:251-730`).

**Shelve dialog** (`Dialog::Shelve`, `overlay.rs:2735`): scope, name field, "keep local changes" toggle, note, confirm (`shelf.rs:939-1007`).

**Unshelve dialog** (`Dialog::Unshelve`, `overlay.rs:2741`): path list (max 120 px high, scrolls), keep-entry toggle on full restores, confirm (`shelf.rs:1030-1136`).

**Delete-shelf dialog** (`Dialog::DeleteShelf`, `overlay.rs:2747`): permanent-removal warning, danger confirm (`shelf.rs:1138-1190`).

**Shelf more menu** (`MenuKind::ShelfActions`, `overlay.rs:1562`): delete shelf entry only (`shelf.rs:498-524`).

**Branches menu** (`MenuKind::Branches`, opened by `open_branches`, `operations.rs:222-234`). Up to 120 branch rows, each with a switch item and a more button. Row height from `menu_label` (27 px, 42 px with subtitle, `operations.rs:2239`).

**Branch actions menu** (`MenuKind::BranchActions`). Back, checkout, merge, rebase, pull, push, set upstream, rename, delete (`operations.rs:372-574`).

**New-branch dialog** (`Dialog::NewBranch`). Source line, name field, checkbox, error, buttons (`operations.rs:632-698`).

**Set-upstream dialog** (`Dialog::SetUpstream`). Local branch, current upstream, name field, remote-branch chips (list max 200 px at 28 % of viewport, 90 px minimum), unset button, save (`operations.rs:769-923`).

**Git review dialog** (`Dialog::GitReview`, opened by `open_git_review`, `operations.rs:1103-1124`). Three kinds: Commit, Pull, Push. Commit: details, changed files, patch lines (100-270 px, 35 % of viewport), push-after toggle. Pull and Push: from/to endpoints, strategy or force options, outgoing commits, technical details, quick switcher, footer with progress text, Cancel, confirm, and "checkout and pull" where it applies (`operations.rs:1257-1625, 1627-2056`).

**Unsaved-changes dialog** (`Dialog::UnsavedChanges`, `PendingDirtyAction::SyncWorktree`). Shown before switching worktree with dirty editors (`worktrees.rs:1264-1270`). Its body is not in this slice.

**Shared shell**: dialog heading; `review_buttons` puts Cancel left and the confirm command button right (`operations.rs:2210-2234`). Shared empty states and tooltips come from `components.rs`.

## 5. Child processes and network

Network: none in these files. Child processes and OS calls are below.

Child processes and OS calls (all in this slice):

| Where | What | Arguments | Timeout / output cap | Cancel | Untrusted input guard |
|---|---|---|---|---|---|
| `worktrees.rs:2301-2307` (macOS) | `open -a Terminal <dir>` | argv: `-a`, `Terminal`, the worktree path | none; stdin, stdout and stderr to null; `spawn` only, child not waited | none | argv, no shell. Path is a worktree root from the repository list. |
| `worktrees.rs:2313` (Windows) | `githalo::platform::open_terminal(dir)` | worktree path | not in this slice | not in this slice | not in this slice |
| `worktrees.rs:2319-2343` (Linux/other Unix) | tries in order: `xdg-terminal-exec --dir=<dir>`, `ptyxis`, `x-terminal-emulator`, `gnome-terminal`, `konsole --workdir`, `alacritty`, `kitty --directory`, each with `--working-directory <dir>` where shown in the code | argv only | none; stdio to null; success means `spawn` returned without error, not that the terminal opened | none | argv, no shell |
| `worktrees.rs:560` (caller) | error path | error text copied into `view.notice` | | | |
| `worktrees.rs:917-922` | native folder picker `cx.prompt_for_paths` (directories only, single selection) | prompt text | user-driven | dialog only | returned path used as a folder name |
| `worktrees.rs:932-941` | `std::fs::read_dir` on the picked folder, run on the background executor, only to test whether it is empty | picked path | returns one entry at most (`it.next()`) | none | none needed (read only) |
| `operations.rs:160-175`, `stash.rs:111-120` | timers (`cx.spawn` + `background_executor().timer`), not processes | 160 ms | n/a | replacing the task cancels it | n/a |
| `worktrees.rs:579` | `reveal_in_file_manager(&reveal_path, cx)` (defined at `file_viewer.rs:324` and `341`, not read in this slice) | folder path | not in this slice | not in this slice | not in this slice |

Git itself is not run here. Every git action is sent as a `DailyAction`, `RepoOpAction`, `ShelfAction` or `StashAction` to the `githalo::workspace` layer (outside this slice), so git timeouts, output caps and argument guards belong to that layer.

## 6. State, threads, caches and files on disk

Nothing in this slice writes to disk directly. All writes go through dispatched actions. The one direct call is `save_preferences()` (`operations.rs:1186`), which saves the default pull strategy.

| State | Owner (declared in) | Size cap or bound | Notes |
|---|---|---|---|
| `ShelfUi` (patch, checked files, scrolls, loader, block index) | `DesktopView.shelf_ui` (`shelf.rs:23-34`) | `checked_files` is an unbounded `BTreeSet<PathBuf>`; one patch as `Rc<ParsedPatch>` | reset when the worktree or selected shelf changes (`shelf.rs:70-93`) |
| `StashUi` (selected entry, files, patch, hold timer, scrolls) | `DesktopView.stash_ui` (`stash.rs:25-40`) | one patch; file list unbounded | hold timer 160 ms (`stash.rs:113`) |
| `WorktreesUi` and `WorktreeRows` (cached visible indices, filter field) | `DesktopView.worktrees_ui` (`worktrees.rs:31-64`) | visible indices for all worktrees; rebuilt on version, query or locale change (`worktrees.rs:133`) | `RefCell` borrowed in render (`worktrees.rs:132`) |
| `RemoteReviewState` (choices `OnceCell`, expanded, scroll, progress task) | the review dialog, `Dialog::GitReview.remote` (`operations.rs:119-126`) | choices built once from `quick_branches` (`operations.rs:2089`) | progress timer 160 ms (`operations.rs:162`) |
| `RemoteChoice.last` | same | display only (comment at `operations.rs:133`) | |
| Branch menu list | built on each render | 120 branches (`operations.rs:280`) | |
| Commit review patch | `DesktopView.daily_ui.review_patch` | full patch in a `uniform_list` | syntax spans per line (`operations.rs:1365-1377`) |
| `ListScrollbarState` | `scrollbar.rs:71-81` | fixed fields | `Rc<RefCell<>>`; not used in these four screens |
| `HoverFade` | owner struct in sidebar and toolbar | 3 values | `hover_fade.rs:9-14` |
| Palettes and icons | `components.rs:145-410` (static consts) | static | `OnceLock` for the logo (`components.rs:1345`) |
| Timers | `operations.rs:162` (160 ms), `stash.rs:113` (160 ms), `worktrees.rs:916` (suppress activation reload, 2 s), `worktrees.rs:944` (1.5 s) | fixed | |
| Path prompt guard | `DesktopView.path_prompt_open` (`worktrees.rs:912-915`) | boolean | |
| Pending actions | `DesktopView.pending_pull_after_switch` (`operations.rs:1064`), `pending_push_commit` (`operations.rs:1171-1173`) | one each | run after the switch or commit |
| Preferences | `save_preferences()` (`operations.rs:1186`) | default pull strategy | save path outside this slice |

Threads and tasks: `cx.spawn` tasks for two 160 ms timers (`operations.rs:160`, `stash.rs:111`) and the folder-picker task (`worktrees.rs:923`). The emptiness check runs on `background_executor` (`worktrees.rs:933-941`). The slice starts no threads of its own.

## 7. Suspicions (all unverified; read from code only)

Security:

- [ ] S-1 Stale entry targets (highest priority). The stash review and the shelf dialogs capture a `StashEntry` or `ShelfEntry` (which carries an index for `stash@{n}`) when they open (`stash.rs:1251-1274`; `shelf.rs:1033-1036, 1145-1146`). Confirm dispatches that stored value (`stash.rs:1287-1301`; `shelf.rs:1121-1131, 1177-1186`). If the stash list changes while a dialog is open (another process, or a save), pop or drop could hit a different stash unless the backend resolves the entry by OID. Verify in `githalo::stash` and `githalo::shelf`.
- [ ] S-2 Dirty-editor guard coverage. `open_sync_worktree_for` checks unsaved editors before switching (`worktrees.rs:1264-1270`). The menu paths that switch worktree (`worktrees.rs:454, 467, 479`) call `select_linked_worktree`, which is not in this slice. Confirm that it guards unsaved editors too.
- [ ] S-3 Forced remove depends on cached metrics. The force option appears only when the cached dirty count is above zero or the entry is prunable (`worktrees.rs:1071-1072`). A stale cache hides the force option. Git should refuse the removal, so this fails safe, but it is a usability gap. Confirm the backend re-checks.
- [ ] S-4 Force-push consent. `force_with_lease` resets when the target changes (`operations.rs:1020`), which is correct. The danger styling applies to the confirm button (`operations.rs:1492-1497`). Confirm the backend re-validates the preview id (`operations.rs:1163`) before pushing.
- [ ] S-5 Terminal launch. `open_in_terminal` (`worktrees.rs:2298-2346`) uses argv only, no shell, which is good. It tries a list of emulators by name from `PATH`, so a malicious binary earlier on `PATH` would run with the worktree path as argument. This is the usual trust model for a desktop app; note it for the security review.
- [ ] S-6 Path and folder names. `sanitize_branch_dir_suffix` maps `/`, `\`, `:` and control characters to `-` (`worktrees.rs:2255-2278`), so a branch name cannot add a path separator. Reserved Windows device names (such as `CON`) are not handled (unverified impact, minor).

Bugs and robustness:

- [ ] B-1 Possible panic after a mode switch. `jump_shelf_diff_block` and `jump_stash_diff_block` keep `diff_block_idx` across a change between side-by-side and unified views. The fallback indexes `patch.diff_blocks[next]` without a bounds check (`shelf.rs:169`; `stash.rs:207`). Whether the mode toggle resets the index is not visible in this slice.
- [ ] B-2 Outgoing commit count label. `operations.rs:2027-2031` maps exactly 7 rows to "first 6 outgoing commits", but the list then shows 6 rows (`operations.rs:2034`). The intent (a truncation marker) is unclear.
- [ ] B-3 Hard-coded English. `shelf.rs:567` ("Diff") and `shelf.rs:571-575` ("Shelf  ·  …") are not passed through `tr!`.
- [ ] B-4 Name not trimmed. `submit_shelve` passes the shelf name untrimmed (`shelf.rs:1022`). The stash save message and the branch names are trimmed (`stash.rs:1179`, `operations.rs:616`). Confirm whether the backend trims.
- [ ] B-5 Invisible click target. The worktree "more" button is set to opacity 0 for inactive rows (`worktrees.rs:1934`). It may still take clicks while invisible (GPUI hit-testing; unverified).
- [ ] B-6 Blank frame. The list processor returns an empty list when the version changes mid-frame (`worktrees.rs:186-189`), so rows may blink.
- [ ] B-7 Keyboard access to splitters. `horizontal_splitter` (`components.rs:1270-1289`) has no role, label, tooltip or tab stop. `vertical_splitter` (`components.rs:1241-1268`) has a role and label but no `tab_index` and no key handler. The parent may handle keys (unverified).
- [ ] B-8 Zombie children. `open_in_terminal` spawns and drops the `Child` without waiting (`worktrees.rs:2301-2343`). On Unix, a dropped child is not reaped until the parent exits (unverified; minor).
- [ ] B-9 Licence and attribution. The comments at `components.rs:604, 610, 616` say the DiffApply and DiffRevert icons match JetBrains `expui` SVG files. The paths are redrawn here, but the source is named. Check the licence and attribution before shipping (unverified; those files are not in this repository).

Performance:

- [ ] P-1 Icon paths rebuilt on every paint. `icon_canvas` (`components.rs:491-1009`) creates stroke and fill path builders for each icon on each paint. There is no cache. Magnitude unverified; icons are small.
- [ ] P-2 Worktree filter allocations. The filter lowercases each branch and path on every query or version change (`worktrees.rs:139-152`). Keep lowercase keys to avoid this.
- [ ] P-3 Remote choices computed on first render. `populate_remote_choices` runs `quick_branches` during render the first time (`operations.rs:1267, 2058-2118`). Cost depends on branch count.
- [ ] P-4 Branch menu clones. `snapshot.branches()` (`operations.rs:282`) may clone the whole list on every render; only 120 rows are used (`operations.rs:280-283`). Unverified.
- [ ] P-5 Scrollbar paint side effects. `scrollbar.rs:222-223` and the listener registration in `paint` (`scrollbar.rs:230, 256`) change state during paint. This works only if GPUI clears listeners each frame (unverified).

## 8. Unclear

- [ ] U-1 Conflict resolver. The conflict resolver is in `repo_ops.rs` (`open_resolve_conflict_dialog` 2305, `resolve_conflict_dialog` 2414, `conflict_pane` 3098); it is not in this slice. Worktree rows only route there (`worktrees.rs:445-457`).
- [ ] U-2 Backend behaviour. `githalo::workspace` (`DailyAction`, `RepoOpAction`, `ShelfAction`, `StashAction`) decides: branch-name validation, trimming, stash and shelf resolution (OID or index), dirty checks, and whether the review id is re-checked (`operations.rs:1146-1163`). None of this is in the slice.
- [ ] U-3 Helpers defined elsewhere: `open_confirmation`, `dismiss_overlay_after_submit`, `open_menu`, `replace_menu`, `close_overlay`, `set_hovered_hint`, `open_merge_dialog`, `open_rebase_dialog`, `open_rename_branch_dialog`, `open_delete_branch_dialog`, `open_compare_revisions_labeled`, `commit_options`, `daily_can_write`, `can_start_repo_op`, `active_worktree`, `select_linked_worktree`, `force_select_linked_worktree`, `save_preferences`, `diff_selection_host`, `apply_pending_fullscreen_scroll`, `schedule_patch_highlight`.
- [ ] U-4 Platform helpers: `githalo::platform::open_terminal` (Windows), `repository_path_input`, `display_path`; `reveal_in_file_manager` at `file_viewer.rs:324` and `341`.
- [ ] U-5 `render_patch_view_with_options`, `PatchLoader`, `DiffSyntaxJob` and `ParsedPatch` live in `history.rs` (not in this slice).
- [ ] U-6 Whether `RemoteReviewState.progress_timer` is cancelled when the dialog is dismissed. The comment says replacing the task cancels it (`operations.rs:159`); dismissal is not shown here.
- [ ] U-7 Whether the Windows build is intended to show the terminal option (`worktrees.rs:2313`).
- [ ] U-8 `Dialog::UnsavedChanges` body and `PendingDirtyAction` are not in this slice.
- [ ] U-9 Strings in `components.rs` and elsewhere use `githalo::tr!` keys; the keys were not checked against the translation tables.

## 9. Coverage

| File | Lines (wc -l) | Read | Last line read | Status |
|---|---|---|---|---|
| `client/src/ui/components.rs` | 1525 | 1-540, 541-1080, 1081-1525 | 1525 | fully read |
| `client/src/ui/hover_fade.rs` | 54 | 1-54 | 54 | fully read |
| `client/src/ui/operations.rs` | 2293 | 1-800, 801-1600, 1601-2293 | 2293 | fully read |
| `client/src/ui/scrollbar.rs` | 321 | 1-321 | 321 | fully read |
| `client/src/ui/shelf.rs` | 1191 | 1-600, 601-1191 | 1191 | fully read |
| `client/src/ui/stash.rs` | 1481 | 1-750, 751-1481 | 1481 | fully read |
| `client/src/ui/worktrees.rs` | 2346 | 1-790, 791-1580, 1581-2346 | 2346 | fully read |

Total: 9211 lines across 7 files, all read in full. Call sites were checked with grep (no git, builds, tests or network used).
