# 06 - Window shell, key bindings, overlays, app menus, toolbar, navigation

Slice of the GitHalo survey (source tree `C:/Users/v3dqn/Work/0901/githalo`, HEAD `900930c`).
Paths below are relative to that repo root. Line numbers are from reading each file in full.
Status: complete. All 8 manifest files read in full (11,353 lines). Output sections 1-9 below.

## 1. What this slice does

The shell is the `DesktopView` root (`client/src/ui.rs`). It owns the window, the single
`Workspace` model, the global key bindings, the preference save queue, and the wiring that
turns background updates into redraws. Around it:

- `overlay.rs` draws modal dialogs, popup menus (in a second OS window on Linux/Windows,
  or a native NSMenu-style window on macOS), and the command palette style overlays.
- `app_menu.rs` builds the native application menu bar and holds the menu actions.
- `toolbar.rs` (+ `toolbar/actions.rs`, `toolbar/sync_hover.rs`) draws the top toolbar, the
  pickers, and the sync (fetch/pull/push) buttons with their hover state.
- `navigation.rs` holds column/panel drag resizing and the layout geometry helpers.
- `linux_window.rs` draws a custom client-side title bar and resize frame on Linux.

```mermaid
flowchart TD
  UI["ui.rs DesktopView (root, state, key table, prefs writer)"]
  AM["ui/app_menu.rs (native menu bar, menu actions, shortcuts and about dialogs)"]
  OV["ui/overlay.rs (single Overlay slot, Dialog and MenuKind enums, popup window)"]
  TB["ui/toolbar.rs (title bar repo picker and action palette)"]
  TBA["ui/toolbar/actions.rs (action list, run_toolbar_action)"]
  TBS["ui/toolbar/sync_hover.rs (Fetch Pull Push hover fade)"]
  NAV["ui/navigation.rs (widths, branch placement, body layout)"]
  LW["ui/linux_window.rs (Linux client-side title bar and resize)"]
  WS["githalo::workspace (model; other slice)"]
  UI --> AM
  UI --> OV
  UI --> TB
  UI --> NAV
  UI --> LW
  TB --> TBA
  TB --> TBS
  AM -->|attach_menu_actions| UI
  TBA -->|run_toolbar_action| UI
  OV -->|menu_items / dialog bodies| UI
  NAV -->|task_layout, placement| UI
  UI -->|dispatch Action| WS
  WS -->|updates channel| UI
```

## 2. Files

### 2.1 client/src/ui.rs (4405 lines) - shell root, DesktopView

Purpose: module list, shared action enum, key binding table, `DesktopView` struct and
construction, preference persistence, window close / focus / activation logic.

Main items:
- L4-20 `primary_key!` macro: literal shortcut hint strings. macOS `⌘` / `⇧⌘`; others `Ctrl+` / `Ctrl+Shift+`. Used for tooltips and labels, not for bindings.
- L22-59 module declarations: admin, app_menu, branches, change_menu, cherry_pick, code_editor, components, cross_search, daily, file_icons, file_search, file_viewer, graph, history, hover_fade, image_diff, linux_window (Linux only), markdown_preview, navigation, nested, operations, overlay, rebase, repo_ops, repo_tabs, repository_note, scrollbar, shelf, sidebar, spreadsheet, stash, sync_review, tag_locations, text_field, toolbar, updater_ui, worktrees.
- L112-146 `actions!(desktop, [...])` enum of 30 GPUI actions: Dismiss, Confirm, PaletteUp, PaletteDown, FocusNext, FocusPrevious, OpenCommandPalette, OpenCommit, TriggerPull, TriggerPush, FocusSearch, ToggleBranches, RenameSelectedBranch, DeleteSelectedBranch, SaveFile, CommitNow, CommitAndPushNow, LogSelectPrev, LogSelectNext, LogExtendPrev, LogExtendNext, LogSelectAll, LogCopyHashes, LogCopyShortHashes, ShowSelectedDiff, EditSelectedSource, ToggleMarkdownPreview, DiffCopy, DiffSelectAll, Quit.
- L149-211 `HoveredHintBar` entity: status-bar hint text. `set_hint` L168, `sync_project_hint` L178 (shows "git ignored" hint for project rows), `set_fallback` L200.
- L213-242 `Render for HoveredHintBar`: shows feedback (role Status) > hover hint > fallback path > empty.
- L245-269 `enqueue_save_preferences`: one background thread `githalo-prefs-writer` (L250) reads a channel, coalesces queued saves and writes only the latest `AppPreferences` to `AppPreferences::default_path()`; results sent to optional completion channel.
- L274-371 `bind_keys(cx)`: full key table, see section 3 (keys).
- L373-380 `FullscreenDiffSource` enum: Commit, Working, Stash, Shelf, CustomTab(u64).
- L382-547 `DesktopView` struct: all shell state (workspace, focus handles, text fields, scroll handles, overlay, popup menu window handle, preferences mirrors, auto-fetch state, update state, etc.).
- L549-555 `WindowCloseAction` enum; L557-573 `window_close_action()` decides exit fullscreen diff / confirm unsaved / quit app (macOS quits, others close window).
- L577-593 `FocusReturn`: pairs a real app departure with return so internal popups and path prompts do not trigger a refresh.
- L595-609 `should_reload_on_window_activation()`: no reload while path prompt or popup open, during suppression window, or within 3 s of the last reload.
- L611-616 `theme_mode_from_appearance()`.
- L619-1014 `DesktopView::new(window, prefs, startup_proxy, cx)`: resolves theme (`GITHALO_THEME` env override for System), sets rem size from UI scale (L643), applies code style, creates `Workspace::new(database_path())` (L645), restores initial tabs, configures auto-fetch, creates search and repo filter fields, spawns the workspace update consumer loop (L681-746, drains up to 128 queued updates per batch), registers app quit hook (L747), window activation observer (L752-785), should-close hook (L787-792), appearance observer (L793-800), focus-lost restore (L812-817), settings filter fields (L818-825), then the view with ~200 fields (L826-996). Ends by applying startup proxy (L997-999), refreshing app menus (L1000), starting auto-update loop (L1001), auto-fetch loop (L1002), relative time ticker (L1003), and a background reduced-motion probe (L1004-1012).
- L1016-1024 `suppress_activation_reload(duration)`: for native pickers.
- L1028-1041 `hover_status_row`, L1043-1052 `set_hovered_hint`, L1054-1068 `hover_project_row`: hover owner logic so a stale mouse-leave cannot clear a newer hint.
- L1070-1082 `ensure_branches_loaded_if_visible`: dispatches `DailyAction::LoadBranches` when the branch pane is visible and missing data.
- L1084-1167 `save_preferences` / `save_preferences_with_completion`: builds a full `AppPreferences` snapshot (about 80 fields, L1089-1164) and enqueues it.
- L1169-1180 `set_commit_details_position`; L1182-1208 `update_fetch_activity` (reserves a focus fetch and starts a 600 ms timer, L1197-1207); L1210-1218 `toggle_focus_fetch`.
- L1220-1250 `restart_auto_fetch_loop`: generation counter, first check after 5 s, then every 60 s, calls `workspace.check_due_auto_fetches()`; stops when generation changes or interval is Off.
- L1252-1259 `set_commit_time_format`; L1261-1297 `sync_relative_time_ticker`: 60 s ticker, re-renders on midnight or a commit in the last 3720 s among the first 32 commits, only while window active; absolute format drops the task.
- L1299-1330 `set_auto_fetch_interval` / `set_auto_fetch_scope` / `apply_auto_fetch_settings`: save prefs, reconfigure auto-fetch, run `check_due_auto_fetches()` immediately.
- L1332-1353 `set_ui_scale` (clamped by `normalize_ui_scale`) and `step_ui_scale` (delta clamped 90..130): sets rem size, remeasures sidebar list and preview layouts.
- L1355-1362 `set_diff_side_by_side` (Split vs Unified diff).
- L1364-1376 `sync_code_style_global`: pushes code font/tab/whitespace/editor defaults to the global style.
- L1378-1382 `notify_code_views_style_changed`.
- L1384-1406 `ensure_monospace_fonts_cached`: scans system fonts on a background task (`filter_monospace_fonts`), once; guarded by `fonts_loading`.
- L1408-1424 `set_code_font_size` / `step_code_font_size` (clamped to MIN..MAX code font size).
- L1426-1457 `set_code_line_height`, `set_code_font_family` (trimmed), `set_code_tab_size` (rebuilds patches).
- L1459-1473 `reset_code_typography` (restores defaults, family cleared).
- L1475-1481 `rebuild_active_patches_for_tab_size`.
- L1483-1503 `set_diff_ignore_whitespace` (dispatches `Action::SetDiffIgnoreWhitespace`), `set_diff_show_whitespace`.
- L1505-1535 `record_editor_default_*` (soft wrap, line numbers, git markers, inline blame): store and persist without touching open editors.
- L1537-1591 `set_editor_default_*`: same, plus applies to open editors (`file_viewer_ui`, `custom_tabs`); inline blame on: dispatches `Action::LoadProjectFileBlame` for open files that lack blame (L1576-1586).
- L1593-1616 `set_markdown_view_mode` (Source / Split / Preview): ensures preview for active file, closes find/replace/goto bars in Preview, focuses preview.
- L1618-1632 `toggle_markdown_preview`: only for markdown files; Split <-> Preview (Source goes to Split). Bound to mod-shift-v.
- L1634-1640 `toggle_markdown_toc`.
- L1642-1705 `diff_mode_toggle(id, cx)`: segmented control "Split" / "Unified" (role Button, aria-selected, tab index 0).
- L1707-1805 `diff_context_toggle(id, full_context, enabled, disabled_tip, on_change, cx)`: segmented control "Full file" / "Changes" (3-line context). Disabled state dims to 0.45 opacity and shows optional tip.
- L1807-1881 `diff_whitespace_controls(id, allow_ignore_ws, cx)`: "Ignore WS" (optional) and "WS" (show whitespace) toggle buttons with tooltips.
- L1883-1909 `whitespace_options` (menu items "diff-ignore-ws", "diff-show-ws", checked options; close overlay then toggle).
- L1911-1941 `diff_ignored_whitespace_empty(id, cx)`: empty state when all changes are whitespace-only, with "Show all changes" button (sets ignore false).
- L1943-1964 `should_close_window`: decision from `window_close_action`: exit fullscreen diff, open "UnsavedChanges(CloseWindow)" confirmation if dirty editors, quit app on macOS, or destroy popup and allow close.
- L1966-1978 `titlebar_shell`: fixed-height title bar (`toolbar::TITLEBAR_HEIGHT`, left/right padding); Linux adds `linux_window.titlebar`.
- L1980-1987 `fullscreen_header_shell`: title bar + back button + vertical rule (fullscreen diff header).
- L1989- `titlebar_drag_region`: macOS only: double-click calls `titlebar_double_click`, single press starts `start_window_move` (continues at L1998).

- L1999-2002 `titlebar_drag_region` (Linux: `linux_window.drag_region`). L2004-2011 `fullscreen_drag_region`.
- L2013-2044 `fullscreen_back_button`: "Back" pill with chevron, id `exit-fullscreen-diff`, tooltip "back to main view / exit fullscreen (Esc)"; click exits fullscreen.
- L2046-2083 `source_current_full_context` / `set_fullscreen_source_full_context`: per-source full-context flag. Shelf is always false and ignores set.
- L2085-2112 `enter_fullscreen_diff(source, full_context, target_line, ...)`: remembers previous full-context flag, sets `fullscreen_diff`, captures working viewport for Working source (L2100), applies context change or scrolls to pending line, focuses shell.
- L2114-2123 `exit_fullscreen_diff`: restores full-context = false if it was false before entering, refocuses.
- L2125-2156 `apply_pending_fullscreen_scroll`: scrolls to target line once the patch is loaded (Commit: `row_for_new_line`, center strategy; others delegate to per-view scroll helpers).
- L2158-2173 `render_fullscreen_diff`: dispatches to commit / working / stash / shelf / custom-tab fullscreen renderers (defined in other slices).
- L2175-2190 `diff_selection_host`: callbacks for diff text activation and context menu (`open_diff_text_menu`).
- L2192-2205 `activate_diff_patch`: single active patch; clears previous selection.
- L2207-2253 `resolve_active_diff_patch`: picks the patch the keyboard copy/select-all acts on: fullscreen source first, then active custom tab, then the last active patch if still mounted, then the panel's patch (Commit panel -> working; Stash panel -> stash or shelf sub-tab; else history).
- L2255-2264 `copy_diff_text_to_clipboard` (writes clipboard, sets status notice "Copied N lines" / "Copied selection").
- L2266-2281 `try_copy_diff_selection`: selected text, else the caret line.
- L2283-2323 `try_select_all_diff`: selects all on the preferred side (unified, or split left/right fallback).
- L2325-2347 `open_diff_text_menu`: opens `MenuKind::DiffText` context menu unless an overlay is already open.
- L2349-2379 `set_theme(pref, window, cx)`: System / Dark / Light; sets window appearance override (L2361); on macOS uses `detect_system_theme` for System (L2367), else window appearance. Saves prefs, applies theme, rebuilds menus.
- L2381-2388 `toggle_theme`: flips light / dark.
- L2390-2414 `apply_effective_theme(mode)`: returns early when unchanged; re-highlights file viewer, custom tabs, history, working, review, stash and shelf patches via `schedule_patch_highlight`.
- L2416-2426 `set_language(pref)`: applies locale; if the locale changed, clears notice and calls `workspace.on_language_changed()`; saves and rebuilds menus.
- L2428-2452 `open_stash_panel(sub_tab)`: Stash vs Shelf sub-tab; when unspecified, switches to whichever of stash or shelf is non-empty; dispatches `ShowPanel(Panel::Stash)`.
- L2454-2485 `dispatch(action)` (the shell's single entry point): cancels commit-file location, reveals main tabs for file/panel actions, preview-only file actions skip the sync, `ShowPanel` resets hover, group inspection, compact details and composer state; then `workspace.dispatch` and `sync_after_dispatch`.
- L2486-2500 `sync_after_dispatch`: calls every per-panel sync (history, branches, file viewer, first task file, daily, stash, shelf, worktrees, conflict attention, rebase dialog, worktree sync dialog) then notifies.
- L2502-2526 `sync_conflict_attention`: once per conflict sequence number, switches to the Commit panel for the active repo when a merge conflict needs attention.
- L2528-2602 `preview_first_task_file`: when a task panel (Commit / Stash) is active and nothing is selected, opens the first conflicted file (unstaged, then staged), else first unstaged or staged change; stash and shelf sub-tabs select their first file.
- L2604-2630 `sync_history_view`: syncs the log, reveals file commit, async details update, snapshot sync, patch highlight, scroll resets, located-row centering, pending fullscreen scroll.
- L2632-2646 `dismiss_search(input)`: Escape in a search field: clears text, or focuses shell if already empty; ignored while IME composing.
- L2648-2656 `select_repo` (calls `request_tab`).
- L2658-2688 `select_linked_worktree(path, open_commit)`: no-op if already selected (may show Commit panel); asks "UnsavedChanges(SwitchLinkedWorktree)" when editors are dirty, else switches.
- L2690- `force_select_linked_worktree`: clears commit diff expansion and fullscreen diff (continues at L2698).

- L2690-2720 `force_select_linked_worktree`: resets commit/fullscreen/pending state, clears 4 search fields (repo search, branches search, tree filter, file find), dispatches `SelectLinkedWorktree`, optionally shows Commit panel.
- L2722-2732 `request_quit_app`: if dirty editors, asks "UnsavedChanges(QuitApp)", else quits.
- L2734-2740 `quit_app`: sets allow-close, destroys popup window on non-macOS, `cx.quit()`.
- L2742-2761 `request_restart_update`: when an update is `ReadyToRestart` with in-place restart, dirty editors trigger "UnsavedChanges(RestartUpdate)" first; then `install_prepared_update`.
- L2763-2798 `apply_pending_dirty_action_now`: CloseFile, ReloadFile, SwitchRepo, SwitchLinkedWorktree, SyncWorktree, CloseWindow (re-runs close check, then `window.remove_window()`), QuitApp, RestartUpdate.
- L2800-2825 `execute_pending_dirty_action(action, save_first)`: closes overlay; discard runs action directly; save-first collects dirty saves (per file or all) and runs them, or runs directly if none.
- L2827-2878 `save_editor_changes`: `workspace.save_project_files` on a reply channel; on error opens "ErrorDetail" dialog (and clears duplicate status message); on success runs the pending action only if no new edits arrived during the save (L2861-2872). Guarded by active worktree.
- L2880-3013 `unsaved_changes_dialog(action)`: heading "Unsaved changes", description per action type, list of up to 8 dirty paths in mono font plus "and N more", buttons: Cancel (`unsaved-cancel`), Discard / Discard and reload (`unsaved-discard`, danger), Save all and continue / Save and continue (`unsaved-save-continue`, hidden for ReloadFile).
- L3015-3064 `error_detail_dialog(title, content, viewport_height)`: scrollable mono body (max height clamped 140-360 px), "Copy details" (`error-detail-copy`, sets notice "Copied to clipboard"), "Close" (`error-detail-close`).
- L3066-3081 `sync_pending_dialogs`: opens the deferred New Branch form or Stash Save form once branches/stashes finish loading and no overlay is open.
- L3083- `titlebar(window, cx)`: the main toolbar bar. Builds: current-branch button (`current-branch`, opens `Branches` menu at click position, only when writable; shows "—" if no branch); sync segmented group (Fetch / Pull / Push, each with count badges, tooltips, progress percent while running, disabled when not writable or fetching); continues at L3378 for repo picker and more (actions) toggles.

- L3378-3532 (rest of `titlebar`): repository picker button `worktree-picker` (toggles `PickerKind::Repositories`; icon Stack when nested repos exist, else RepoBook); empty-state brand "GitHalo" mark when no repos (L3391-3403); active linked-worktree pill `active-linked-wt-pill` (click shows Worktrees panel, "x" `exit-linked-wt` returns to main repo); a vertical rule; current branch button; drag region; Preferences icon button `open-preferences` (opens settings dialog); "More actions" icon button `more-actions` (toggles `PickerKind::Actions`, shows dot when an update notice exists).
- L3534-3607 `first_workspace()` welcome screen (`welcome-workspace`): app mark, "Open your first repository", hint to drop a folder; drop target for external paths (`ExternalPaths`); buttons `welcome-add` (Add local repository), `welcome-clone` (Clone repository, opens clone dialog), link `welcome-init` (Initialize new repository).
- L3609-3626 `SIDEBAR_SASH_WIDTH` = 4 px; `main_content_width` (drawer mode when `navigation::uses_drawer`); `sidebar_width_for` (drag-preview or saved width via `navigation::repository_width`).
- L3628-3635 `set_sidebar_width` (saves only if "remember sidebar width" is on).
- L3637-3663 `finish_panel_resize`: ends every drag (sidebar, file columns, branches pane and drawer, daily draft, multi-commit details, commit details split, history dock, markdown split), persisting widths when a drag changed them.
- L3665-3688 `sash(width)` (`repository-sidebar-sash`): vertical splitter; drag starts `ColumnDrag`; double-click resets sidebar width to default.
- L3690-3804 `remote_progress_banner()` (`remote-progress-banner`): 28 px banner under toolbar for a running pull (blue) or push (green); shows label, detail text, and either a 132 px progress bar with percent or a "Progress" pill.
- L3806-3925 `status_bar()`: 26 px footer. Left: state dot and text (Pulling / Pushing / Committing / Busy / Ready). Then hovered-hint bar (L3871). Then a message slot with priority: active write label+progress > repo error > shell notice > daily notice > workspace message. Message is truncated to first line / 180 chars, click opens "ErrorDetail" dialog (`workspace-message`); dismissable message has `clear-message` button (dispatches `ClearMessage`). Then the update pill (`render_status_bar_update_pill`, defined in another file).
- L3928-3959 `checked_option` (check mark prefix), `home_prefix` (cached `HOME` env), `abbreviate_home_path` (replace home with `~`; path display normalisation via `platform::display_path`).
- L3961-4098+ `impl Render for DesktopView::render` (root `main-window`, `key_context("GitClient")`, font 13 px, line height 1.22): per-frame prep (Linux frame update, image cache frame, tag location frame, sidebar board cache, container discovery dialog, pending dialogs, closes stale CommitRefs popup, project file editors, lazy branch load, status hint fallback path). Then the root element and the window-level `Dismiss` (Escape) handler which unwinds state in this priority order: cross flyout, popup menu, overlay (admin removal first), tree filter search, repository drawer, fullscreen diff, repo filter, branches search, main search, group inspection, right preview, compact history details, editor find/replace bars, custom tab, compact composer, working patch, stash patch, shelf patch, expanded commit diff, clear main search text, close selected diff, then reset multi-selection to one commit (L4000-4081). Also actions `FocusNext` (advance focus), `FocusPrevious`, `ShowSelectedDiff` (only when no overlay), `EditSelectedSource` (only when no overlay) (L4083-4098).

- L4099-4152 root action handlers: `DiffCopy` and `DiffSelectAll` (only with no overlay and shell focused), `OpenCommandPalette` (opens Actions picker), `OpenCommit` (shows Commit panel, focuses message box), `Quit` (`request_quit_app`), `TriggerPull` / `TriggerPush` (no overlay -> `prepare_remote`), `FocusSearch` (focus main search), `ToggleBranches`, `SaveFile` (`save_active_project_file`), `ToggleMarkdownPreview`.
- L4153-4211 `attach_menu_actions` (app-menu action wiring, see `app_menu.rs`) plus mouse handlers on the root: mouse-move drives all drags (Linux frame, branches width L4159, branches drawer height clamp 140-460 px L4162, draft height clamp 64-260 px L4167, multi-commit details clamp 120-520 px L4172, commit details bottom clamp 180..max px L4177, commit details right split L4183, markdown split L4185); left mouse-down closes the popup menu window if visible; left mouse-up and mouse-up-out call `finish_panel_resize`.
- L4212-4225 layout: in fullscreen diff the root holds only `render_fullscreen_diff`; otherwise titlebar, remote progress banner, then either the welcome screen (`ready && repos empty`) or `navigation(...)`, then status bar.
- L4228-4240 while sidebar, file column or history dock is dragging, an absolute full-size occluding layer with `ResizeLeftRight` cursor captures mouse-move (`move_column_resize`).
- L4241-4243 Linux resize handles; L4243 `render_overlay` (overlay layer, see `overlay.rs`).
- L4247-4253 `format_sync_badge_count`: 0 hidden, 1-999 as is, above 999 shows "999+".
- L4255-4297 `format_remote_action_tip(op, ...)`: tooltip text for Pull (shortcut mod+T) and Push (shortcut mod+shift+K), including branch name, progress text, "up to date" / "nothing to push" suffix, count, and cached (historical) wording.
- L4299-4405 unit tests (`#[cfg(test)]`): close action ordering, sync badge caps, focus return pairing, activation reload cooldown/suppression. Tests only; no runtime effect.

#### 2.1a Key bindings registered in ui.rs `bind_keys` (L274-371)

Mod key is Cmd on macOS and Ctrl on other platforms (L278-282). "Ctx" is the GPUI key context
the binding needs. "Global" means no context (quit).

| Key | Action | Ctx | Where |
|---|---|---|---|
| Escape | Dismiss | GitClient | L284 |
| Up / Down | PaletteUp / PaletteDown | CommitRefList | L285-286 |
| Enter | Confirm | CommitRefList | L287 |
| Enter / Up / Down | Confirm / PaletteUp / PaletteDown | CrossHistory | L288-290 |
| Enter | Confirm | GroupNameDialog | L291 |
| mod-Enter | Confirm | RepositoryNote | L292 |
| Enter | Confirm | StashForm | L293 |
| Enter / Up / Down | Confirm / PaletteUp / PaletteDown | ToolbarPicker > TextField | L294-296 |
| Enter / Up / Down | same | ProjectSearch > TextField | L297-299 |
| Enter / Up / Down | same | RepositorySearch > TextField | L300-302 |
| Tab | FocusNext | GitClient | L303 |
| Shift-Tab | FocusPrevious | GitClient | L304 |
| mod-Shift-P | OpenCommandPalette | GitClient | L305-309 |
| mod-K | OpenCommit | GitClient | L310 |
| mod-Shift-K | TriggerPush | GitClient | L311-315 |
| mod-T | TriggerPull | GitClient | L316 |
| mod-L | FocusSearch | GitClient | L317 |
| mod-B | ToggleBranches | GitClient | L318 |
| mod-S | SaveFile | GitClient | L319 |
| mod-Enter | CommitNow | CommitMessageInput | L320-324 |
| mod-Shift-Enter | CommitAndPushNow | CommitMessageInput | L325-329 |
| F2 | RenameSelectedBranch | BranchesTree | L330 |
| Backspace | DeleteSelectedBranch | BranchesTree | L331 |
| Delete | DeleteSelectedBranch | BranchesTree | L332 |
| Up / Down | LogSelectPrev / LogSelectNext | CommitLog | L333-334 |
| Shift-Up / Shift-Down | LogExtendPrev / LogExtendNext | CommitLog | L335-336 |
| mod-A | LogSelectAll | CommitLog | L337 |
| mod-C | LogCopyHashes | CommitLog | L338 |
| mod-Shift-C | LogCopyShortHashes | CommitLog | L339-343 |
| mod-D | ShowSelectedDiff | GitClient | L344 |
| mod-Down | EditSelectedSource | GitClient | L345-349 |
| mod-Shift-V | ToggleMarkdownPreview | GitClient | L350-354 |
| mod-C | app_menu::MenuCopy | MarkdownPreview | L355-359 |
| mod-A | app_menu::MenuSelectAll | MarkdownPreview | L360-364 |
| mod-C | DiffCopy | GitClient | L365 |
| mod-A | DiffSelectAll | GitClient | L366 |
| mod-Q | Quit | none (global) | L367, handler L369 |

Notes on the table:
- `mod-c` and `mod-a` are bound three times each (CommitLog, MarkdownPreview, GitClient). GPUI picks the deepest matching context; the handlers themselves check focus or overlay state (see L4099-4108). Reviewed, not verified at runtime.
- Escape and the other GitClient keys are handled in the root handler (L4000-4082) with a fixed priority list (see feature 06-001 in section 3).
- `bind_keys` also calls `text_field::bind_keys`, `code_editor::bind_keys`, `app_menu::bind_keys` (L275-277). Those key tables belong to other slices, but app_menu's are in this slice (section 2.2).
- At L370 the app menus are set to the default state.

### 2.2 client/src/ui/app_menu.rs (1147 lines) - native menu bar and menu actions

Purpose: defines the OS menu bar (GitHalo, File, Edit, View, Git, Window, Help), the
`AppMenuState` that decides checkmarks, the menu-only key bindings, and the
`DesktopView` handlers for every menu action.

- L1-20 imports; L22-24 constants: `GITHUB_URL` = https://github.com/chobitsX/githalo, `RELEASES_URL`, `ISSUES_URL` (hardcoded fork URLs).
- L26-111 `actions!(app_menu, [...])`: about 80 menu actions grouped as Application (OpenAbout, CheckForUpdates, OpenSettings, HideApp, HideOtherApps, ShowAllApps), File (NewFile, NewFolder, NewGroup, InitRepo, CloneRepo, AddLocalRepo, ReloadFromDisk, CloseActiveTab, RevealActiveRepo), Edit (MenuUndo, MenuRedo, MenuCut, MenuCopy, MenuPaste, MenuSelectAll, MenuFind, MenuReplace, MenuGotoLine), View (ToggleSidebar, ToggleCommitDetails, SetCommitDetailsRight/Bottom, ShowPanelRepos/Files/Commit/Worktrees/Stash, SetDiffSideBySide/Unified, SetThemeSystem/Light/Dark, ZoomIn/Out/Reset, SetZoom90..130, CodeFontIncrease/Decrease/Reset, SetCodeFont12..18, ToggleDiffIgnoreWhitespace, ToggleDiffShowWhitespace, OpenCodeDiffSettings), Git (TriggerFetch, FetchAllRepositories, MenuNewBranch, MenuManageRemotes, MenuConfigureProxy, MenuManageWorktrees, MenuManageTags, MenuCreateTag, MenuOpenStash, MenuOpenShelf, MenuScanNested), Window (MinimizeWindow, ZoomWindow, ToggleFullScreen), Help (OpenShortcuts, OpenGitHub, OpenReleases, ReportIssue).
- L113-115 `SetLanguage(LanguagePreference)` action (no JSON).
- L117-131 `AppMenuState` (Copy, Eq): sidebar visible, branches panel, commit details shown and position, side-by-side, theme, language, UI scale, code font size, ignore/show whitespace, active panel. Used to decide whether to rebuild the menu.
- L133-150 `Default` for `AppMenuState`: sidebar on, branches off, details on (right), side-by-side on, System theme, System language, scale 100, code font default, panel Repositories.
- L152-229 `bind_keys` (menu keys, see table 2.3).
- L231-436 `set_menus(cx, state)`: builds the menus with `cx.set_menus`:
  - "GitHalo" (L238-257): About, Check for updates, Settings, (macOS: Services, Hide, Hide others, Show all), Quit.
  - File (L259-275): New submenu (New file, New folder, New group, Initialize repository, Clone repository), Add local repository, Save, Reload all from disk, Close active tab, Reveal repository (Finder on macOS, file manager elsewhere).
  - Edit (L277-290): Undo, Redo, Cut, Copy, Paste, Select all (OS actions), Find file, Replace file, Go to line, Search commit log (FocusSearch).
  - View (L292-387): Command palette (OpenCommandPalette), Sidebar (checked), Standalone branches column (checked), Commit details (checked), Commit details position submenu (Right / Bottom), Sidebar panels submenu (Repositories, Project files, Commit, Worktree, "Stash / Shelf"), Diff layout submenu (Side by side, Unified, Ignore whitespace, Show whitespace), Appearance submenu (Follow system, Light, Dark), Interface scale submenu (Zoom in, out, actual size, 90/100/110/120/130%), Code font size submenu (increase, decrease, reset, 12/14/16/18 px, Code and diff settings), Language submenu (all `LanguagePreference::ALL`), Toggle full screen.
  - Git (L389-410): Commit, Pull, Push, Fetch, Fetch all repositories, New branch, New tag, Manage tags, Manage remotes, Configure repository proxy, Manage worktrees, Stash changes, Shelve changes, Scan nested repositories. The title "Git" is not translated.
  - Window (L412-417): Minimize, Zoom, Toggle full screen.
  - Help (L419-425): Keyboard shortcuts, GitHalo GitHub, Releases and changelog, Report an issue.
- L438-454 `DesktopView::menu_state()` builds the state; `sidebar_visible` uses `board_visible()`.
- L456-464 `refresh_app_menus(cx)`: rebuilds the native menu only when `AppMenuState` changed (cached in `installed_menu`). Comment at L457-458 explains the cost.
- L466-884 `attach_menu_actions(root)`: one `on_action` handler per menu action on the root element. Behaviour, in order:
  - OpenAbout (L471): opens About dialog if no overlay. CheckForUpdates (L476): update dialog. OpenSettings (L481): settings dialog. OpenShortcuts (L486): shortcuts dialog.
  - NewFile / NewFolder (L492-513): project entry form (New file / New directory) at repo root, requires an active worktree and no overlay.
  - NewGroup (L514): group name dialog. InitRepo (L519), CloneRepo (L524), AddLocalRepo (L529): select path (Add).
  - ReloadFromDisk (L534-548): if the active file is dirty, asks to reload; otherwise `Action::Reload` and force-reloads the active file.
  - CloseActiveTab (L549-569): precedence: popup, overlay, custom tab, working patch, stash patch, shelf patch, expanded commit diff, else request close of the active project file (asks if dirty).
  - RevealActiveRepo (L570-578): `reveal_in_file_manager` on the active worktree root; error goes to `notice`.
  - MenuUndo / MenuRedo / MenuCut / MenuPaste / MenuCopy / MenuSelectAll (L580-627): route to the code editor, or the log, or the diff, or the text field, based on focus. MenuCopy order: code editor, log focus (copy hashes), diff selection (if shell focused), text field. MenuSelectAll order: code editor, log (select all), diff (shell focused), text field.
  - MenuFind (L628-637): overlay open -> nothing; active project file -> editor find bar; else focus main search.
  - MenuReplace (L638-642) and MenuGotoLine (L643-647): editor replace / goto bars for an active open file.
  - ToggleSidebar (L649-655): `toggle_library`. ToggleCommitDetails (L656-663): flips and saves. SetCommitDetailsRight / Bottom (L664-673).
  - ShowPanelRepos (L674-681): shows sidebar, opens Repositories panel, opens drawer if narrow. ShowPanelFiles / Commit / Worktrees (L682-699). ShowPanelStash (L700-704): `open_stash_panel(None)`.
  - SetDiffSideBySide / SetDiffUnified (L705-712). SetThemeSystem / Light / Dark (L713-721). SetLanguage (L722-724).
  - ZoomIn / ZoomOut (L725-730): UI scale plus or minus 10 (clamped 90..130 in `step_ui_scale`). ZoomReset and SetZoom90..130 (L731-748): set exact scale. Note: ZoomIn and ZoomOut are not guarded by overlay check.
  - CodeFontIncrease / Decrease (L749-754): +/-1 px. CodeFontReset and SetCodeFont12..18 (L755-769).
  - ToggleDiffIgnoreWhitespace / ToggleDiffShowWhitespace (L770-775): not guarded by overlay check.
  - OpenCodeDiffSettings (L776-780): settings dialog page for code and diff.
  - TriggerFetch (L782-788): `FetchRepo(selected)` if no overlay.
  - FetchAllRepositories (L791-800): only registered while no overlay and `workspace.can_fetch_all_repositories()`; comment L789-790 explains GPUI validates native menu commands against the dispatch tree.
  - MenuNewBranch (L801-811): branch form for active branch snapshot, else set `pending_open_new_branch` and load branches.
  - MenuCreateTag (L812-822): create tag dialog on the selected commit (or first commit). MenuManageTags (L823-829): tags dialog. MenuManageRemotes (L830-836): remotes dialog. MenuConfigureProxy (L837-846): proxy dialog for the selected repo.
  - MenuManageWorktrees (L847-852): Worktrees panel. MenuOpenStash (L853-859): Stash sub-tab; sets `pending_open_stash_save`. MenuOpenShelf (L860-866): Shelf sub-tab and shelve dialog.
  - MenuScanNested (L867-873): `ScanNested(selected)`.
  - MinimizeWindow, ZoomWindow, ToggleFullScreen (L875-883): window calls.
- L886-889 `code_editor_is_focused`.
- L891-981 `about_dialog`: "GitHalo", version pill (from `CARGO_PKG_VERSION`), short description, engine line "Rust 2024 + GPUI + syntect", platform line, "License: Apache License 2.0"; buttons "Copy version info" (writes diagnostic text, sets notice), "Check for updates", "GitHub" (opens GITHUB_URL), "Close".
- L983-1127 `shortcuts_dialog`: keyboard reference grouped in three sections: General and layout, Git workflows, Code editor. Keys are rendered in a mono pill, with platform-specific glyphs (⌘ ⇧ ⌥ on macOS, Ctrl+ Shift Alt+ elsewhere). Scrollable list (`shortcuts-list`, max height 420 px) and Close button (`shortcuts-close`). The list is a hand-written copy of the bindings, not generated from the keymap (see Suspicions).
- L1130-1147 unit test for the default menu state.

### 2.3 Menu key bindings (app_menu.rs `bind_keys`, L152-229)

| Key | Action | Ctx | Where |
|---|---|---|---|
| mod-, | OpenSettings | GitClient | L159 |
| mod-O | AddLocalRepo | GitClient | L160 |
| alt-mod-Y | ReloadFromDisk | GitClient | L161-165 |
| mod-W | CloseActiveTab | GitClient | L166 |
| mod-\ | ToggleSidebar | GitClient | L167 |
| mod-1 | ShowPanelRepos | GitClient | L168 |
| mod-2 | ShowPanelFiles | GitClient | L169 |
| mod-3 | ShowPanelCommit | GitClient | L170 |
| mod-4 | ShowPanelWorktrees | GitClient | L171-175 |
| mod-5 | ShowPanelStash | GitClient | L176 |
| mod-Shift-T | TriggerFetch | GitClient | L177-181 |
| mod-F | MenuFind | GitClient | L182 |
| alt-mod-F | MenuReplace | GitClient | L183 |
| mod-G | MenuGotoLine | GitClient | L184 |
| mod-= | ZoomIn | GitClient | L185 |
| mod-+ | ZoomIn | GitClient | L186 |
| mod-- | ZoomOut | GitClient | L187 |
| mod-0 | ZoomReset | GitClient | L188 |
| alt-mod-= | CodeFontIncrease | GitClient | L189-193 |
| alt-mod-+ | CodeFontIncrease | GitClient | L194-198 |
| alt-mod-- | CodeFontDecrease | GitClient | L199-203 |
| alt-mod-0 | CodeFontReset | GitClient | L204-208 |
| mod-M | MinimizeWindow | GitClient | L209 |
| cmd-H (macOS only) | HideApp | none | L213 |
| alt-cmd-H (macOS only) | HideOtherApps | none | L214 |
| ctrl-cmd-F (macOS only) | ToggleFullScreen | GitClient | L215 |
| F11 (non-macOS only) | ToggleFullScreen | GitClient | L218 |

Notes:
- `cmd-h` and `alt-cmd-h` are hard-coded to macOS. `mod-m`, `mod-,`, etc. are platform-mod.
- `mod-W` shows in the shortcuts dialog as Close active tab (dialog L1010).
- `alt-mod-Y` (reload) is not shown in the shortcuts dialog.
- `mod-shift-t` (fetch) is shown in the dialog as part of "Pull / Fetch".
- Mod-+ and mod-= both zoom in; mod-- zooms out.

### 2.4 client/src/ui/linux_window.rs (269 lines) - Linux client-side title bar and resize frame

Purpose: draws window control buttons and resize edges only when the compositor delegated
decorations to the app (client-side decorations). The compositor still owns movement and resizing.

- L12-13 `BUTTON` 26 px, `GAP` 6 px.
- L15-21 `WindowFrame` state: `buttons` (layout), `maximized`, `resize` (tiling), `drag_origin` (shared cell for drag detection).
- L24-53 `update(window, cx)`: per frame. Clears state; returns early unless decorations are client-side, or the window is fullscreen. Reads the desktop button layout (`cx.button_layout()` or the Linux default) and removes Minimize when the compositor disallows it or the window is not minimizable, and Maximize when not maximizable or not resizable. Resize handles enabled only when not maximized and resizable.
- L55-106 `titlebar(bar, cx)`: places buttons left and right of the title bar with padding equal to button space. Icons and tooltips: Minimize (`COMMON_MINIMIZE`), Maximize or Restore, Close. Clicks: minimize, zoom (maximize toggle), or close (asks `should_close_window`, then `remove_window`). Each button stops mouse-down propagation so it does not start a drag.
- L108-134 `drag_region(area)`: left press starts a tracked origin; double-click toggles maximize (only when allowed); mouse-up or mouse-down-outside clears; right-click opens the native window menu (`show_window_menu`) when the compositor supports it.
- L136-147 `handle_drag(event, window)`: after the origin is set, if the pointer moved 3 px or more with the left button still pressed, calls `start_window_move` (compositor takes over). Comment at L137-138 notes a compositor grab on first press can swallow the second click.
- L149-156 `with_resize_handles(root)`: adds the hit regions for the untiled edges.
- L159-164 `moved_past_threshold` (3 px, Chebyshev distance).
- L166-180 `resize_edges(tiling)`: lists edges and corners that are not tiled.
- L182-240 `resize_handle(edge)`: absolute, occluding div, 4 px edges and 11 px corners, with resize cursors. Mouse-down calls `start_window_resize(edge)` and stops propagation.
- L242-269 unit tests: drag threshold jitter, tiled edges never intercept.

### 2.5 client/src/ui/navigation.rs (719 lines) - layout geometry, branch placement, sidebar and task columns

Purpose: the main body layout of the shell: repository sidebar width and drawer mode, task
column width (Commit / Project files), where the branch tree sits (below, beside, off),
column drag state, and the body composition.

- L6 `FILE_SASH_WIDTH` = 6 px.
- L8-10 `uses_drawer(viewport, scale)`: true below 1080 px times scale (sidebar becomes an overlay drawer).
- L12-29 `repository_width(viewport, scale, preferred)`: drawer width `340*scale` capped at 75% of viewport. Automatic width `viewport*0.225` clamped to 216..352 px (scaled) when no preference. With a preference, clamps to [216*scale, viewport - sash - side-by-side minimum] and 2/3 of viewport. Display-only clamp; the saved value is kept.
- L31-35 `FileColumnDrag { panel, drag, editor }`; L37-60 `ColumnDrag` (origin, initial, current; `requested` rounds; `changed_width` returns Some only if the rounded width changed).
- L62-93 `task_width(panel, available, scale, preferred)`: Repositories gives 0. Project files: saved width clamped between min(180*scale, 44% of available) and a max. Commit: saved width clamped with a 360*scale preview reservation. Otherwise automatic `available*0.265` clamped to [224*scale, 312*scale].
- L95-116 `Placement` enum (Below, Beside, Hidden) with `next(reverse)` cycling and labels (NAV_BELOW, NAV_BESIDE, NAV_OFF).
- L118-147 `placement_icon(mode)`: 20-unit paint-canvas icon showing the layout.
- L149-158 `placement()`: Below if the branch drawer is on and the panel is not the branch column and the board is visible; Beside if the branch column is visible; else Hidden.
- L159-169 `board_visible()` (drawer state in narrow mode, else sidebar_visible); `branch_column_visible()` (panel is Repositories and branches panel or drawer-when-board-hidden).
- L170-194 `set_branch_preference` (no reveal), `set_placement` (reveal), `apply_placement`: sets drawer/panel flags, reveals Repositories panel when placing beside, saves prefs and refreshes menus.
- L195-206 `dock_branch_tree` (to Below), `swap_branch_position` (toggle Below/Beside; Hidden picks by `prefer_column`).
- L207-250 `branch_placement_button()` (`branch-location`): icon button; click cycles placement (Shift reverses); Down key opens `BranchPlacement` menu at the button; right-click opens the same menu.
- L251-268 `placement_menu()`: three checked options Below, Beside, Off, each closes the overlay and applies the placement.
- L269-277 `toggle_library()`: narrow -> toggles drawer; wide -> toggles sidebar. Used by View > Sidebar (mod-backslash).
- L278-298 `show_repo_view(panel)`: closes drawer and expanded commit diff, clears custom tab, deactivates project file (unless Project files), routes Stash through `open_stash_panel`, else `ShowPanel`. Syncs the tree selection path for Project files.
- L300-320 `task_layout(project)`: returns (task column width, history width) including a 6 px sash for Commit. Uses an in-progress drag width if one exists for the same panel.
- L322-332 `set_file_column_width(panel, width)`: saves only for Project files and Commit.
- L334-373 `file_column_sash(width)`: sash ids `project-files-sash` or `commit-files-sash`. Mouse down ends any drag, double-click resets the saved width, otherwise starts a drag. On Project files, it also puts the active code editor in column-resizing mode.
- L375-426 `move_column_resize(event)`: a move without the left button finishes all drags (handles a release outside the window). Updates history dock width, sidebar width (cancels if the sidebar is hidden or in drawer mode), or file-column width (cancels if the panel changed).
- L428-441 `finish_file_column_drag`: clears editor resizing, saves width if it changed.
- L443-595 `navigation(viewport, height, counts)`: the body. Updates the narrow flag (resets drawer when it changes). Center column: repo tab strip, local bar (when a repo is selected), a restore-location bar (`back-to-cross` "back" to cross search, `back-to-repo` "restore"), then the task column (`task_sidebar`), file sash (Commit or Project files), history view. With no repo selected, an empty state with an "open" button (`tab-open-empty`, opens Repositories picker). Body: repository board plus sash when sidebar visible and not narrow. In narrow drawer mode a dimmed backdrop (`dismiss-library`, click closes) and a left drawer 'repository_board' are overlaid.
- L598-719 unit tests: repository width at several viewports and scales, drawer restore, file column widths, project-files and commit width recovery, click-jitter drag, placement cycling.

### 2.6 client/src/ui/toolbar.rs (676 lines) - title bar popovers: repository switcher and action palette

Purpose: the searchable popover opened from the title bar (repository picker, open tabs
picker, "more actions" palette). Holds the row model and the matching logic.

- L3-5 submodules `actions` (command list) and `sync_hover` (sync button hover animation, re-exports `SyncAction`, `SyncHover`).
- L21 `TITLEBAR_HEIGHT` = 2.625 rem. L22 `TITLEBAR_LEFT` = 80 px on macOS (traffic lights), else 12 px. L23 `TITLEBAR_RIGHT` = 10 px.
- L25-30 `PickerKind`: Repositories, OpenTabs, Actions.
- L32-38 `ToolbarPicker` state: kind, text field, selected index, scroll handle, cached repo results (`RefCell`).
- L40-45 `RepoResults` cache keyed by query, board version, selected repo.
- L47-64 `PickerRow`: Repository(id) or Action{command, label, icon, shortcut}; `command()` maps to `ToolbarAction`.
- L66-72 `more_actions_tooltip()`: "Cmd+Shift+P"-style hint (macOS `P` form; else Ctrl+Shift+P).
- L74-86 `remember_repo_switch(previous, current)`: recent repository list (most recent first, limit `RECENT_REPO_LIMIT`), saves prefs.
- L88-103 `toolbar_picker_open(kind)`, `toggle_toolbar_picker(kind)` (second click on the same button closes).
- L105-147 `open_toolbar_picker(kind)`: refuses if a dialog is open; re-focuses if already open; remembers focus, closes popup menu; creates the search field (placeholder per kind) and subscribes to changes to reset selection to the first row.
- L149-172 `repo_picker_rows(picker, query)`: cached row list; OpenTabs shows only repos in tabs.
- L176-221 `matching_repos(workspace, recent, query)`: empty query -> selected repo, then recent repos, then all others (complete registry, not the sidebar tree). Non-empty query: every whitespace token must match the repo name, the path, or the branch (case-insensitive). Tokens starting with `~/` expand to the home directory.
- L224-429 `toolbar_popover(picker, window, cx)`: the popover, `toolbar-popover` (role Dialog, key context `ToolbarPicker`, tab group, absolute under the title bar, left for repository picker, right for actions). Width 24 rem (repos) or 19 rem (actions), capped by viewport. List height is 8 rows max, then scrolls. Handles PaletteUp / PaletteDown (wrap-around), Confirm (runs selected command if the scope still matches). For repositories: header "Switch repository" or "Tabs", search field, list `toolbar-listbox` (ListBox role), footer hint "Esc close" or "Select / switch / Esc close" plus "Add repository" button (`picker-add-repo`). For actions: a scope label section, grouped rows with an "Application" divider before settings, or a filtered list when the query is non-empty. Empty states: "No repositories added yet", "No matching repositories", "No matching actions".
- L431-451 `step_toolbar_selection(down, count)`: wraps; scroll strategy top or bottom; ignored while IME composing.
- L453-596 `picker_row(entry, index, selected, show_recent, height)`: `toolbar-row-N` (role ListBoxOption for repos or MenuItem for actions). Click runs the command if scope unchanged. Repository row: repo icon (highlight if current), name, marker "current review" or "recent", branch label (middle-ellipsis, max 7 rem), tooltip with name, branch and full path. Action row: icon, label, shortcut text.
- L599-608 `section_label`.
- L610-676 unit tests: switcher finds repos beyond the first 60 and keeps recents first; action menu defaults and searchability (uses a temp dir for a sqlite workspace).

### 2.7 client/src/ui/toolbar/actions.rs (552 lines) - command list for the title bar palette

- L18-62 `ToolbarAction` enum (about 50 commands): SwitchRepo(id), ChooseRepository, ShowPanel(panel), Fetch, Pull, Push, NewBranch, CreateTag, ManageTags, ManageRemotes, ConfigureRepoProxy, ConfigureGlobalProxy, ManageWorktrees, StashSave, ShelveChanges, ScanNested, AddLocalRepo, CloneRepo, InitRepo, NewGroup, NewFile, RevealInFinder, ReloadAll, ToggleBranchesColumn, ToggleBranchesDrawer, ToggleCommitDetails, ToggleCommitDetailsPosition, ToggleDiffMode, ToggleDiffIgnoreWhitespace, ToggleDiffShowWhitespace, CodeFontIncrease/Decrease/Reset, OpenCodeDiffSettings, SetMarkdownViewMode(mode), ToggleMarkdownToc, ToggleTheme, SetTheme(pref), OpenSettings, OpenShortcuts, CheckForUpdates, OpenAbout.
- L65-241 `run_toolbar_action(cmd)`: first closes the overlay (keeps the repo picker "keep" flag for SwitchRepo so it can stay open). Each command routes to the same shell method used by menus and keys. Notable: `SwitchRepo` only if the repo still exists (`request_tab`); `Fetch` / `ScanNested` need a selected repo; `NewBranch` opens form or loads branches first; `CreateTag` uses selected commit or first commit; `ManageTags`, `ManageRemotes` need an active worktree; `ConfigureGlobalProxy` has no repo requirement; `ToggleBranchesDrawer` and `ToggleCommitDetails` save prefs.
- L243-249 `key_label(mac, other)` (shortcut text per platform).
- L251-552 `action_rows(query, has_repo, update_label)`: builds the palette rows. Without a query: a short default list (new branch, manage remotes, manage tags, worktrees if a repo is selected; add repo, clone, init if no repo; preferences; check for updates only when an update exists). With a query: matches over translated labels of every command (case-insensitive substring and byte-window match on every translation). Repo-scoped commands are only offered when a repo is active. Shortcut text shown next to: Worktrees ⌘4, Add repo ⌘O, Preferences ⌘,, Fetch ⇧⌘T, Pull ⌘T, Push ⇧⌘K, Commit panel ⌘K, Repositories ⌘1, Files ⌘2, Stash ⌘5, Branches column ⌘B, code font increase/decrease/reset ⌥⌘= / ⌥⌘- / ⌥⌘0, Reload all ⌥⌘Y. Theme toggle label flips with the current theme.
  - Note: "Show Worktrees" appears twice in searchable rows (ManageWorktrees and ShowPanel(Worktrees)) with the same shortcut; both are real rows.
  - Note: the `CheckForUpdates` label can be replaced by the live update label (e.g. version text) and is only matched through that label while searching.
  - Note: `ReloadAll` uses `Action::Reload`, same as the menu.

### 2.8 client/src/ui/toolbar/sync_hover.rs (163 lines) - hover fade for Fetch, Pull, Push

- L9-10 `ENTER` 100 ms, `EXIT` 80 ms fade durations.
- L12-17 `SyncAction` enum: Fetch, Pull, Push. `id()` returns `refresh-current`, `pull-current`, `push-current` (L56-62; the fetch id is named "refresh-current").
- L19-23 `SyncHover` (one hovered action plus three `HoverFade`s, one per action).
- L26-32 `update(action, over)`: out-of-order leave events cannot clear another button's hover.
- L34-39 `sample(enabled, animate, now)`: opacity per action, only animates when enabled and animations allowed.
- L41-52 `frame(enabled, animate, window)`: samples at `Instant::now()` and requests an animation frame only while a fade is running.
- L64-101 `style(button, opacity, enabled, cx)`: hover listener (ignored for touch input), enabled state adds tab index, pointer cursor, top-rounded corners, a vertical gradient background with the fade opacity (light or dark palette), focus ring colours, and active colour.
- L104-163 unit tests on fade timing, out-of-order leave, disabled and reduced-motion cases.

### 2.9 client/src/ui/overlay.rs (3422 lines) - overlay model, dialogs, popup menu window

Purpose: the single `Overlay` slot (one overlay at a time), the list of `Dialog` and `MenuKind`
variants the shell can open, the floating popup menu window (second OS window, `WindowKind::PopUp`),
and the common dialog and menu chrome. The bodies of most dialogs live in other slices' files.

- L61-120 `MenuKind` enum (popup menu contents): RepoTab(id), BranchPlacement, EditorTools, HistoryScope, HistoryHash, WorkingDiffActions, WorkingDiffView, CommitDiffOptions, StashActions, ShelfActions, DiffText{patch, side, clicked_row}, WorktreeItem, Branches, BranchActions{snapshot, reference, name, is_current, occupied}, BranchTreeItem, BranchTreeSettings, TagRemotes, ProjectEntry, EditorGutter{path, line_idx}, EditorBlameCommit{target, oid, path, line_idx}, WorkingChange, CommitViewOptions, CommitHistory, CommitOptions, Commit(oid), Commits(oids), CommitChangedFile, CommitChangedDir, Add, Group(id), Repository{id, group, nested_parent}, Membership{id, move_from}.
- L122-126 `PathOperation`: Add(optional group), Repair(id).
- L128-143 `PendingDirtyAction` (actions that wait for the unsaved-changes answer): CloseFile, ReloadFile, SwitchRepo, SwitchLinkedWorktree, SyncWorktree, CloseWindow, QuitApp, RestartUpdate.
- L145-154 `Overlay` enum (the one open overlay): HistoryDisplay(anchor), CommitRefs(popup), Menu{kind, anchor}, Dialog(Dialog), Toolbar(ToolbarPicker).
- L156-239 `Dialog` enum (about 75 variants): CrossHistory, GroupName, DeleteGroup, ClearGroup, RemoveRepository, NewBranch, SetUpstream, GitReview (picker, remote, kind, target), SaveStash, ReviewStash, CherryPick, BatchCherryPick, BatchRevert, AbortCherryPick, UndoCommit, Reset, Revert, Merge, AbortMerge, AbortRevert, CreateTag, DeleteTag, CreateBranchAt, RenameBranch, DeleteBranch, CheckoutRemote, DeleteRemoteBranch, CheckoutAndRebase, ProjectEntryName, DeleteProjectEntry, GutterHunkPreview, ResolveConflict, RollbackFile, AmendCommit, Rebase, InteractiveRebase, AbortRebase, Shelve, Unshelve, DeleteShelf, CloneRepo, RepositoryNote, InitRepo, Remotes, GitPathConfig, ProxyConfig, CreateWorktree, RemoveWorktree, SyncWorktree, FileInspect, CompareRevisions, Tags, AdoptNested, ExtractSelectedChanges, DropSelectedChanges, GetFromRevision, CreatePatch, Settings, About, Shortcuts, AppUpdate, CloseRepoTab, UnsavedChanges(PendingDirtyAction), ErrorDetail{title, content}.
- L241-247 thread-local `MENU_HEIGHT_ACC` and `record_menu_height` (accumulates measured menu heights; used by the popup sizing).
- L249-269 `menu_width_px(kind)`: fixed widths per menu: Branches 360, CommitHistory 360, BranchTreeItem 320, CommitChangedFile 308, Commits 292, CommitOptions 286, CommitChangedDir 300, WorktreeItem 280, Commit / Gutter / Group 272, DiffText 228, default 242.
- L276-317 `compute_popup_menu_bounds(parent_origin, anchor, menu_size, display_visible)`: places the floating menu at the cursor (+2 px x, +4 px y). Flips left or above when it would leave the visible display area; clamped to an 8 px margin on the display; minimum 160 x 120.
- L319-331 `menu_fits_in_parent_window`: test whether the menu stays inside the main window (4 px margin). Decides whether to use an in-window popover or the separate window.
- L337-574 `mac_popup` module (macOS only, raw Objective-C message sends via `objc_msgSend`): finds the popup NSPanel (level 101), disables its fade animation (`NSWindowAnimationBehaviorNone`), hides with `orderOut:`, and repositions and re-shows the same panel with `setFrame:display:` or `setFrameOrigin:` and `makeKeyAndOrderFront:`. Uses `objc_msgSend_stret` on x86_64. The module is `unsafe`-heavy; see Suspicions.
- L581-590 `PopupMenuWindow` struct: parent (weak view), kind, focus, scroll, ui scale, visible, seen_active, show sequence number. Comment L576-580 explains reuse on macOS for rapid right-clicks.
- L592- `PopupMenuWindow::new(...)` (continues in part 2).

- L600-625 `PopupMenuWindow::new`: takes focus, records whether the window was active, observes window activation.
- L627-684 `hide_or_close`: on macOS defers hiding the reused panel (`mac_popup::hide_window`) and suppresses activation reload for 1.5 s; elsewhere removes the window and clears `popup_menu` on the parent.
- L687-722 `Render for PopupMenuWindow`: returns nothing when hidden; closes itself when the parent is gone; sets rem size from the UI scale; rebuilds the menu items through `parent.menu_items(kind)` on every frame; `Dismiss` (Escape) closes; scrollable (`native-popup-menu`, role Menu, 4 px padding, rounded 8 px).
- L724-743 `PathPromptLaunchMode` and `path_prompt_launch_mode`: when the native folder picker opens immediately, later, or waits for the main window to be active again (after a popup window closes; Windows needs this).
- L745-777 `close_popup_menu`: bumps sequence, hides the popup (macOS: `orderOut`, marks the panel hidden; elsewhere: removes the window). Suppresses activation reload 1.5 s.
- L781-795 `destroy_popup_menu`: called when the main window closes so no popup is left alive.
- L799-836 `run_menu_action(event, clicked_window, run)`: runs a menu item on the main window even when the click came from the popup (deferred), then re-notifies the popup and re-activates the main window if no path prompt is open.
- L838-851 `measure_menu_size(kind)`: calls `menu_items` once to measure the height (accumulated in `MENU_HEIGHT_ACC`), then adds 14 px; width from `menu_width_px` scaled. Note: the whole menu is built twice on open (see Suspicions).
- L855-906 `check_menu_paths(kind)`: for commit changed file / directory menus, probes on a background thread whether the path exists (and whether the previous path exists), and writes the result into the menu's shared cell, then re-notifies. Result is discarded if the active repo changed.
- L908-1094 `open_menu(kind, anchor, window)`: the main menu opener.
  1. Closes any existing menu overlay; remembers focus.
  2. Measures the menu, computes the popup bounds on the display (L933-934).
  3. If the menu fits inside the main window (L936), sets `Overlay::Menu` in-window (no second OS window), focuses the overlay.
  4. Otherwise opens a floating `WindowKind::PopUp` window (L1022-1048; no titlebar, not movable, not resizable, not minimisable, transparent background). The open is deferred (L968) because GPUI draws the window synchronously. On macOS a previously created panel is reused and repositioned (L977-999).
  5. On success stores the handle and captures the NSPanel (L1050-1075). On failure falls back to an in-window overlay at the anchor plus (1, 9) px (L1076-1091).
- L1096-1155 `replace_menu(kind)`: swaps the contents of the open popup (or in-window overlay) and resizes or repositions it, clamped to the display.
- L1160-1172 `dismiss_overlay_after_submit`: closes without the cancel side-effects (keeps a just-dispatched preview alive).
- L1174-1220 `close_overlay(window, cx)`: closes popup and overlay, then performs cancel side-effects for a dismissed dialog: cross-history dismiss; GitReview cancel (`DailyAction::CancelReview`) if preparing or a review exists; CherryPick cancel preview; repo-op cancel preview for Reset, Revert, Merge, Rebase, InteractiveRebase; close conflict for ResolveConflict; clear container discovery for AdoptNested. Restores focus.
- L1222-1226 `remember_focus` (only when no overlay open).
- L1228-1241 `advance_focus(reverse)` (Tab and Shift-Tab): moves focus, and if the overlay is open but focus left it, returns focus into the overlay.
- L1243-1298+ `select_path(PathOperation)` (add repository and repair path): ignored if a path prompt is already open. Closes overlay or popup, suppresses activation reload for 2 s, clears notice, and launches the native folder picker: immediately, on the next frame, or after the main window becomes active (up to 16 attempts of 16 ms each; comment at L1280-1281 about Windows).

- L1299-1322 (end of `select_path`): waits up to 16 x 16 ms for the popup to close and the main window to be active; then launches the picker.
- L1325-1372 `launch_path_prompt(operation)`: native directory picker (`prompt_for_paths`, directories only; multiple when adding). Result: `AddRepos{paths, group}` for Add, `RepairRepo{id, path}` for relocate. Errors go to `notice` (picker failure text, or "directory picker closed, try again").
- L1374-1398 `open_group_name(group)`: group name field (rename or create). Blank name is rejected in `confirm_group_name` (L1413-1439) with `GROUP_NAME_REQUIRED`; Enter in this dialog confirms (keybinding table). Dispatches `RenameGroup` or `CreateGroup`.
- L1400-1411 `open_confirmation(dialog)`: generic way to open any dialog; closes popup, remembers focus, focuses overlay.
- L1441-1531 `render_overlay(window, cx)`: the single overlay layer, `deferred` with priority 2. A full-size backdrop (`occlude`) closes the overlay on left or right click. Renders by kind:
  - HistoryDisplay: `history_display_panel` anchored at the point.
  - CommitRefs: `popup.panel(...)`.
  - Menu: `popup-menu` anchored at the point, snapped to window with 8 px margin, width from `menu_width_px` times scale, max height viewport minus 24 px, scroll, 4 px padding, popup shadow, 85 ms opacity enter animation (0.82 to 1.0).
  - Toolbar: backdrop below the title bar, then `toolbar_popover`.
  - Dialog: centred, with a backdrop colour `backdrop_rgba` and `self.dialog(dialog, viewport)`.
- L1533-1998 `menu_items(kind)` (first part): builds the rows for each `MenuKind`. Notable items:
  - `Add` menu: Add local repository (`add_worktree`), Clone repository, Initialize repository, Create group.
  - `Group`: Add repository to group, "Search in group" (cross-history from group), group status items, Rename group, Reset sidebar group order (if custom), Clear group repositories (confirm), Delete group (confirm, `remove_repos: true`). Ungrouped: Clear ungrouped (confirm).
  - `Repository`: Fetch repository (`FetchRepo`), Pull (if `sidebar_pull` available), Fetch with nested repositories (`RefreshWithNested`, if batch allowed), Move to top (pin), Reset repository order (if custom), Scan nested repositories, Repository note (add or edit), Copy repository path (clipboard), Relocate repository path (`PathOperation::Repair`), Configure Git version (custom or default), Configure proxy (direct, custom or default), Detach from parent (nested only), Manage groups (membership sub-menu; only if groups exist), Move to another group (if in a group), Remove from group (`RemoveMember`), Remove repository (confirm dialog `RemoveRepository{remove_nested: true}` — removes nested children too).
  - `Membership`: lists groups with a check mark for membership (L1994-1998 ...).
  - `HistoryScope`: Current branch / All branches (sets branch filter to HEAD or none).

- L1984-2025 `Membership` menu: one row per group (not the ungrouped entry); checked rows show a tick. Click: when moving, `MoveMember{from, to}`; otherwise toggles `RemoveMember` / `AddMember`.
- L2029-2061 `dialog(dialog, viewport)`: common dialog container `dialog` (role Dialog, tab group, 364 px wide default, max height viewport minus 32 px (min 180), panel background, 12 px radius, popup shadow, 16 px padding, 13 px gap) with a Cancel button (`dialog-cancel`) on a right-aligned button row. Each dialog then sets its own width and body. The dialogs in this file are:
  - GroupName (L2063-2101): title "Rename group" or "New group"; text field; error line; Save or Create (`dialog-save`); key context `GroupNameDialog` with Enter confirm.
  - DeleteGroup (L2102-2292): two modes. If the group is empty or has no exclusive repos, a simple confirm (`dialog-delete-group`, red text) that calls `DeleteGroup`. Otherwise two selectable option cards (`delete-group-remove-repos`, default SELECTED = remove repos too; `delete-group-keep-repos`), with impact text (exclusive repos, nested repos, repos kept in other groups; "files on disk are untouched"). Confirm: `DeleteGroupWithRepos(id)` or `DeleteGroup(id)`.
  - ClearGroup (L2293-2370): summary of impact; confirm (`dialog-clear-group`, red) dispatches `ClearGroup(group)`. Ungrouped variant "Clear ungrouped".
  - RemoveRepository (L2371-2512): path shown; if the repo has exclusive nested repositories, a toggle card (`remove-repo-include-nested`, default on) that flips `remove_nested`. Confirm `dialog-remove-repo` (red text, label "Remove"): `RemoveRepoWithNested{id, remove_nested}` when nested exist, else `RemoveRepo(id)`. The note says files on disk are untouched.
  - NewBranch (L2513-2518), SetUpstream (L2519-2524), GitReview (L2525-2552; two variants: branch sync picker or remote review), SaveStash (L2553-2560), ReviewStash (L2561-2568), CherryPick (L2569-2574), BatchCherryPick, BatchRevert, AbortCherryPick, UndoCommit, Reset, Revert, Merge, AbortMerge, AbortRevert, CreateTag, DeleteTag, CreateBranchAt, RenameBranch, DeleteBranch, CheckoutRemote, DeleteRemoteBranch, CheckoutAndRebase, ProjectEntryName, DeleteProjectEntry, GutterHunkPreview (L2689-2694), ResolveConflict (L2695-) are dispatched to body functions in other slices; their widths are set here (L2513-2697).

- L2697-2951 rest of `dialog()`: widths and bodies for the remaining variants. Shell-owned ones: `ResolveConflict` (width min(viewport-48, 880)), `RollbackFile` 480, `AmendCommit` 500, `Rebase` 540, `InteractiveRebase` min(viewport-48, 780), `AbortRebase` 460, `Shelve` 480, `Unshelve` 480, `DeleteShelf` 440, `RepositoryNote` 440 (scrollable), `CloneRepo` 500, `InitRepo` 480, `Remotes` 560, `GitPathConfig` 520, `ProxyConfig` 540, `CreateWorktree` 520, `RemoveWorktree` 460, `SyncWorktree` 520, `FileInspect` min(viewport-48, 1080) max 1280, `CompareRevisions` min(viewport-48, 860), `Tags` 560, `AdoptNested` 580 (key context `GroupNameDialog`, Enter runs `submit_adopt_nested`), `ExtractSelectedChanges` 520, `DropSelectedChanges` 480, `GetFromRevision` 480, `CreatePatch` clamp(viewport-96, 560, 780).
  - `Settings` (L2857-2870): full-screen-like dialog, width clamp(viewport-32, 580, 856), height clamp(viewport-40, 360, 604), no padding, no gap, overflow hidden.
  - `About` 460, `Shortcuts` 560, `AppUpdate` 500 (`app_update_dialog`).
  - `CrossHistory` (L2889-2900): nearly full window, width min(viewport-28, 1170*scale), height min(viewport-38, 715*scale), background sidebar colour, no padding.
  - `CloseRepoTab` (L2901-2936): confirm close of a repo tab: Cancel (`close-tab-cancel`) and "Close" (`close-tab-ok`, `NAV_CONFIRM_CLOSE`), which calls `close_repo_tab(id, true)` only if the target still matches.
  - `UnsavedChanges` 480; `ErrorDetail` min(viewport-48, 580).
- L2954-2991 `menu_item(id, label, subtitle, cx, run)`: menu row (role MenuItem, tab index 0, min height 27 px, hover and focus background). Click stops propagation and runs through `run_menu_action`. It also records the row height for measurement.
- L2993-3003 `add_worktree(group)`: "Add local repository" row (`add-worktree`), calls `select_path(Add(group))`.
- L3005-3013 `menu_rule()` separator (records 7 px).
- L3015-3133 `diff_text_menu_items(patch, side, clicked_row)`: diff text context menu. Items in order: Copy selection (label shows Ctrl/Cmd+C, only with a selection), Copy line (clicked line), separator, Select all left / right (split view) or Select all code (unified) with Ctrl/Cmd+A hint, Clear selection (only with a selection, after a separator).
- L3135-3143 `popup_shadow()`: one shadow (offset 7 px, blur 20 px, spread 1 px).
- L3145-3150 `dialog_heading(title)`: 16 px semibold heading.
- L3152-3297 test `native_repo_picker_survives_popup_dismissal` (`#[ignore]`, Windows only, needs an interactive desktop): opens the main view four times and checks the native folder picker keeps its owner after the popup closes.
- L3299-3334 test: popup bounds extend beyond the window and clamp to the visible display.
- L3336-3397 test: in-window vs floating popup decision.
- L3399-3421 test: `path_prompt_launch_mode` cases.

Overlay file coverage: all 3422 lines read.

## 3. Features (checklist)

Key bindings are listed first (06-001 to 06-075), then behaviour. Keys 06-044 to 06-045 are menu-only overrides in the markdown preview. Each line is one behaviour.

### 3.1 Key bindings (ui.rs `bind_keys` L274-371; app_menu.rs `bind_keys` L152-229)

- [ ] 06-001 Escape: unwinds the topmost thing: overlay or popup, tree filter, drawer, fullscreen diff, search fields, group inspection, preview, editor bars, custom tab, composer, patch, selection (GitClient context) (ui.rs:284, 4000-4082)
- [ ] 06-002 Up in commit ref popup: previous row (CommitRefList) (ui.rs:285)
- [ ] 06-003 Down in commit ref popup: next row (CommitRefList) (ui.rs:286)
- [ ] 06-004 Enter in commit ref popup: confirm (CommitRefList) (ui.rs:287)
- [ ] 06-005 Enter in cross history: confirm (CrossHistory) (ui.rs:288)
- [ ] 06-006 Up in cross history: previous (ui.rs:289)
- [ ] 06-007 Down in cross history: next (ui.rs:290)
- [ ] 06-008 Enter in group name dialog: save or create (GroupNameDialog) (ui.rs:291; overlay.rs:2077)
- [ ] 06-009 Cmd/Ctrl+Enter in repository note: save note (RepositoryNote) (ui.rs:292)
- [ ] 06-010 Enter in stash form: confirm (StashForm) (ui.rs:293)
- [ ] 06-011 Enter in toolbar picker search: run selected row (ToolbarPicker > TextField) (ui.rs:294; toolbar.rs:295-303)
- [ ] 06-012 Up in toolbar picker search: previous row (ui.rs:295; toolbar.rs:431-451)
- [ ] 06-013 Down in toolbar picker search: next row, wraps (ui.rs:296)
- [ ] 06-014 Enter in project search: confirm (ProjectSearch > TextField) (ui.rs:297)
- [ ] 06-015 Up in project search: previous (ui.rs:298)
- [ ] 06-016 Down in project search: next (ui.rs:299)
- [ ] 06-017 Enter in repository search: confirm (RepositorySearch > TextField) (ui.rs:300)
- [ ] 06-018 Up in repository search: previous (ui.rs:301)
- [ ] 06-019 Down in repository search: next (ui.rs:302)
- [ ] 06-020 Tab: focus next control (GitClient) (ui.rs:303; advance_focus overlay.rs:1228-1241)
- [ ] 06-021 Shift+Tab: focus previous control (ui.rs:304)
- [ ] 06-022 Cmd/Ctrl+Shift+P: open the actions palette (ui.rs:305-309; toolbar.rs:105)
- [ ] 06-023 Cmd/Ctrl+K: show Commit panel and focus message box (ui.rs:310; 4112-4118)
- [ ] 06-024 Cmd/Ctrl+Shift+K: push current branch (ui.rs:311-315; 4127-4131)
- [ ] 06-025 Cmd/Ctrl+T: pull current branch (ui.rs:316; 4122-4126)
- [ ] 06-026 Cmd/Ctrl+L: focus the commit search box (ui.rs:317; 4132-4136)
- [ ] 06-027 Cmd/Ctrl+B: toggle standalone branches column (ui.rs:318; 4137-4142)
- [ ] 06-028 Cmd/Ctrl+S: save active project file (ui.rs:319; 4143-4147)
- [ ] 06-029 Cmd/Ctrl+Enter in commit message: commit now (CommitMessageInput) (ui.rs:320-324)
- [ ] 06-030 Cmd/Ctrl+Shift+Enter in commit message: commit and push (ui.rs:325-329)
- [ ] 06-031 F2 in branches tree: rename selected branch (BranchesTree) (ui.rs:330)
- [ ] 06-032 Backspace in branches tree: delete selected branch (ui.rs:331)
- [ ] 06-033 Delete in branches tree: delete selected branch (ui.rs:332)
- [ ] 06-034 Up in commit log: select previous commit (CommitLog) (ui.rs:333)
- [ ] 06-035 Down in commit log: select next commit (ui.rs:334)
- [ ] 06-036 Shift+Up in commit log: extend selection up (ui.rs:335)
- [ ] 06-037 Shift+Down in commit log: extend selection down (ui.rs:336)
- [ ] 06-038 Cmd/Ctrl+A in commit log: select all commits (ui.rs:337)
- [ ] 06-039 Cmd/Ctrl+C in commit log: copy full hashes (ui.rs:338)
- [ ] 06-040 Cmd/Ctrl+Shift+C in commit log: copy short hashes (ui.rs:339-343)
- [ ] 06-041 Cmd/Ctrl+D: show selected change as diff (ui.rs:344; 4089-4093)
- [ ] 06-042 Cmd/Ctrl+Down: edit selected change's source (ui.rs:345-349; 4094-4098)
- [ ] 06-043 Cmd/Ctrl+Shift+V: toggle markdown split/preview (ui.rs:350-354; 1618-1632)
- [ ] 06-044 Cmd/Ctrl+C in markdown preview: copy (app_menu::MenuCopy) (ui.rs:355-359; app_menu.rs:601-610)
- [ ] 06-045 Cmd/Ctrl+A in markdown preview: select all (ui.rs:360-364; app_menu.rs:618-627)
- [ ] 06-046 Cmd/Ctrl+C in shell: copy diff selection or caret line (ui.rs:365; 4099-4103; 2266-2281)
- [ ] 06-047 Cmd/Ctrl+A in shell: select all diff (ui.rs:366; 4104-4108; 2283-2323)
- [ ] 06-048 Cmd/Ctrl+Q: quit, with unsaved-changes check (ui.rs:367, 369; 4119-4121; 2722-2732)
- [ ] 06-049 Cmd/Ctrl+Comma: open preferences (app_menu.rs:159)
- [ ] 06-050 Cmd/Ctrl+O: add local repository (app_menu.rs:160; 529-533)
- [ ] 06-051 Alt+Cmd/Ctrl+Y: reload all from disk (app_menu.rs:161-165; 534-548)
- [ ] 06-052 Cmd/Ctrl+W: close active tab (overlay, custom tab, patch, or file) (app_menu.rs:166; 549-569)
- [ ] 06-053 Cmd/Ctrl+Backslash: toggle sidebar (app_menu.rs:167; 649-655)
- [ ] 06-054 Cmd/Ctrl+1: show Repositories panel (app_menu.rs:168; 674-681)
- [ ] 06-055 Cmd/Ctrl+2: show Project files panel (app_menu.rs:169; 682-687)
- [ ] 06-056 Cmd/Ctrl+3: show Commit panel (app_menu.rs:170; 688-693)
- [ ] 06-057 Cmd/Ctrl+4: show Worktrees panel (app_menu.rs:171-175; 694-699)
- [ ] 06-058 Cmd/Ctrl+5: show Stash/Shelf panel (app_menu.rs:176; 700-704)
- [ ] 06-059 Cmd/Ctrl+Shift+T: fetch selected repository (app_menu.rs:177-181; 782-788)
- [ ] 06-060 Cmd/Ctrl+F: find (editor find bar or focus search) (app_menu.rs:182; 628-637)
- [ ] 06-061 Alt+Cmd/Ctrl+F: replace in open file (app_menu.rs:183; 638-642)
- [ ] 06-062 Cmd/Ctrl+G: go to line in open file (app_menu.rs:184; 643-647)
- [ ] 06-063 Cmd/Ctrl+= and Cmd/Ctrl+Plus: UI zoom in 10 percent (app_menu.rs:185-186; 725-730)
- [ ] 06-064 Cmd/Ctrl+Minus: UI zoom out 10 percent (app_menu.rs:187)
- [ ] 06-065 Cmd/Ctrl+0: UI zoom reset to 100 percent (app_menu.rs:188; 731-733)
- [ ] 06-066 Alt+Cmd/Ctrl+= and +: increase code font 1 px (app_menu.rs:189-198; 749-751)
- [ ] 06-067 Alt+Cmd/Ctrl+Minus: decrease code font 1 px (app_menu.rs:199-203; 752-754)
- [ ] 06-068 Alt+Cmd/Ctrl+0: reset code font to default (app_menu.rs:204-208; 755-757)
- [ ] 06-069 Cmd/Ctrl+M: minimize window (app_menu.rs:209; 875-877)
- [ ] 06-070 Cmd+H (macOS): hide app, global (app_menu.rs:213; 223)
- [ ] 06-071 Alt+Cmd+H (macOS): hide other apps, global (app_menu.rs:214; 224)
- [ ] 06-072 Ctrl+Cmd+F (macOS): toggle full screen (app_menu.rs:215; 881-883)
- [ ] 06-073 F11 (Windows and Linux): toggle full screen (app_menu.rs:218)
- [ ] 06-074 Escape in diff text menu/popup: close popup (ui.rs:4004-4007; popup Dismiss overlay.rs:704-706)
- [ ] 06-075 Shortcuts reference dialog: lists keys (not generated from bindings) (app_menu.rs:983-1127)

### 3.2 Window and shell

- [ ] 06-076 Start the app: create shell with saved prefs, theme, UI scale, code style, open tabs (ui.rs:619-1014)
- [ ] 06-077 Theme follows system or fixed light/dark; GITHALO_THEME env hint for System at start (ui.rs:633-641, 2349-2379)
- [ ] 06-078 Switch theme from menu, toolbar or palette; System on macOS reads OS theme synchronously (ui.rs:2349-2388; app_menu.rs:713-721)
- [ ] 06-079 Respond to OS appearance change when theme is System (ui.rs:793-800)
- [ ] 06-080 UI zoom 90 to 130 percent, step and presets (ui.rs:1332-1353; app_menu.rs:725-748)
- [ ] 06-081 Code font size 8 to max (clamped), presets 12/14/16/18 px, reset (ui.rs:1408-1424, 1459-1473; app_menu.rs:749-769)
- [ ] 06-082 Code font family (trimmed) and line height settings (ui.rs:1426-1445)
- [ ] 06-083 Tab size for code (rebuilds diff patches) (ui.rs:1447-1481)
- [ ] 06-084 Monospace font list built once in background (ui.rs:1384-1406)
- [ ] 06-085 Language switch; rebuilds menus and status (ui.rs:2416-2426; app_menu.rs:376-383)
- [ ] 06-086 Unified vs side-by-side diff toggle (ui.rs:1355-1362, 1642-1705; app_menu.rs:705-712)
- [ ] 06-087 Ignore whitespace changes toggle, with empty state "Show all changes" (ui.rs:1483-1492, 1911-1941)
- [ ] 06-088 Show whitespace characters toggle (ui.rs:1494-1503, 1807-1881)
- [ ] 06-089 Full file vs changes-only context toggle (3 lines) with disabled state tip (ui.rs:1707-1805)
- [ ] 06-090 Editor defaults: soft wrap, line numbers, git markers, inline blame; apply to open editors (ui.rs:1505-1591)
- [ ] 06-091 Inline blame turned on loads blame for open files (ui.rs:1570-1591)
- [ ] 06-092 Markdown view mode Source, Split, Preview, with focus and bar reset (ui.rs:1593-1616)
- [ ] 06-093 Markdown outline (TOC) toggle (ui.rs:1634-1640)
- [ ] 06-094 Commit details pane on right or bottom, with show/hide (ui.rs:1169-1180; app_menu.rs:656-673; toolbar/actions.rs:191-206)
- [ ] 06-095 Commit details bottom pane drag, clamped 180 to max px (ui.rs:4177-4182)
- [ ] 06-096 Commit time format: absolute or relative, with 60 s ticker (ui.rs:1252-1297)
- [ ] 06-097 Sidebar show/hide; drawer mode below 1080 px (scaled) (navigation.rs:8-10, 269-277; ui.rs:3611-3617)
- [ ] 06-098 Sidebar width drag, double-click reset, remember width option (ui.rs:3609-3688; navigation.rs:12-29)
- [ ] 06-099 Branch tree placement: below, beside, off; cycle by click, reverse with Shift, menu on Down or right-click (navigation.rs:118-268)
- [ ] 06-100 Branch drawer height drag, clamped 140 to 460 px (ui.rs:4162-4166)
- [ ] 06-101 Branches column width drag (ui.rs:4159-4161)
- [ ] 06-102 Project files column width drag, double-click reset (navigation.rs:322-373, 428-441)
- [ ] 06-103 Commit files column width drag, double-click reset (navigation.rs:334-373)
- [ ] 06-104 Markdown split width drag (ui.rs:4185-4188)
- [ ] 06-105 Commit draft (composer) height drag, clamped 64 to 260 px (ui.rs:4167-4171)
- [ ] 06-106 Multi-commit details height drag, clamped 120 to 520 px (ui.rs:4172-4176)
- [ ] 06-107 Column drags end on mouse release, including release outside window (ui.rs:4200-4211; navigation.rs:382-384)
- [ ] 06-108 Repository tab/drawer close on narrow layout by clicking backdrop (navigation.rs:560-593)
- [ ] 06-109 Welcome screen with open, clone, init, and drop-folder-to-add (ui.rs:3534-3607)
- [ ] 06-110 Empty state: "open" button opens repository picker (navigation.rs:529-544)
- [ ] 06-111 Full-window fullscreen diff view with back button (ui.rs:1980-1987, 2013-2044, 2085-2123)
- [ ] 06-112 Restore location bar: back to cross search, restore repo location (navigation.rs:471-506)
- [ ] 06-113 Remote progress banner for pull or push with percent (ui.rs:3690-3804)
- [ ] 06-114 Status bar: state text (Ready, Pulling, Pushing, Committing, Busy) (ui.rs:3806-3869)
- [ ] 06-115 Status bar message: first line, click for full details dialog, dismissable (ui.rs:3871-3923)
- [ ] 06-116 Status bar hover hint and copy feedback (ui.rs:149-242, 3871)
- [ ] 06-117 Status bar shows project-file path fallback and git-ignored hint (ui.rs:178-198, 3977-3983)
- [ ] 06-118 Update pill in status bar (rendered in updater_ui; shell hook ui.rs:3924)
- [ ] 06-119 Window close: exit fullscreen first, then ask about unsaved editors, then close (ui.rs:557-573, 1943-1964)
- [ ] 06-120 macOS close quits app (ui.rs:566-569)
- [ ] 06-121 Quit from menu or key with unsaved-changes check (ui.rs:2722-2740)
- [ ] 06-122 Restart to install prepared update with unsaved check (ui.rs:2742-2761)
- [ ] 06-123 Window activation: reload active repo on return, at most once per 3 s, suppressed during pickers and popups (ui.rs:595-609, 752-785)
- [ ] 06-124 Focus-return auto fetch when window regains focus after leaving the app (ui.rs:1182-1208; 1210-1218)
- [ ] 06-125 Auto fetch loop: first check at 5 s, then every 60 s (ui.rs:1220-1250)
- [ ] 06-126 Auto fetch settings: interval, scope, background, on focus (ui.rs:1299-1330)
- [ ] 06-127 Auto update check loop and manual check (ui.rs:1001, 774; app_menu.rs:476-480; toolbar/actions.rs:238)
- [ ] 06-128 Preferences persisted on a background thread, latest state wins (ui.rs:245-269, 1084-1167)
- [ ] 06-129 Settings dialog: sections, search filter, shortcut filter (ui.rs:818-825; overlay.rs:2857-2870)
- [ ] 06-130 Keyboard shortcut reference dialog (app_menu.rs:983-1127; overlay.rs:2877-2882)
- [ ] 06-131 About dialog: version, platform, license, copy version info, check updates, GitHub link (app_menu.rs:891-981)
- [ ] 06-132 Native application menu: GitHalo, File, Edit, View, Git, Window, Help (app_menu.rs:231-436)
- [ ] 06-133 Menu checkmarks reflect live state, rebuilt only on change (app_menu.rs:118-150, 456-464)
- [ ] 06-134 Help menu links: GitHub, releases and changelog, report issue (app_menu.rs:226-228, 422-424)
- [ ] 06-135 Reveal active repository in Finder or file manager (app_menu.rs:570-578; toolbar/actions.rs:170-177)
- [ ] 06-136 Edit menu routes undo, redo, cut, copy, paste, select all to focused editor, log, diff, or text field (app_menu.rs:580-627)
- [ ] 06-137 Window menu: minimize, zoom, toggle full screen (app_menu.rs:875-883)
- [ ] 06-138 Linux custom title bar: min, max/restore, close buttons per compositor layout (linux_window.rs:24-106)
- [ ] 06-139 Linux title bar drag and double-click to maximize (linux_window.rs:108-147)
- [ ] 06-140 Linux right-click title bar: native window menu (linux_window.rs:129-133)
- [ ] 06-141 Linux resize edges and corners (linux_window.rs:149-240)
- [ ] 06-142 macOS title bar drag, double-click titlebar action (ui.rs:1989-2002)

### 3.3 Toolbar (title bar)

- [ ] 06-143 Title bar with current repository name and picker button (ui.rs:3378-3448)
- [ ] 06-144 Repository picker popover: search by name, path, branch; recent first; open-tabs mode (toolbar.rs:105-221, 224-429)
- [ ] 06-145 Repository picker: Up/Down/Enter/Esc, add repository button (toolbar.rs:289-303, 422-424)
- [ ] 06-146 Repository row shows name, current or recent marker, branch, path tooltip (toolbar.rs:510-552)
- [ ] 06-147 Switch repository from picker (toolbar/actions.rs:74-78; request_tab)
- [ ] 06-148 Active linked worktree pill: opens Worktrees panel and returns to main repo (ui.rs:3449-3495)
- [ ] 06-149 Current branch button opens Branches menu (writable only) (ui.rs:3083-3135)
- [ ] 06-150 Fetch segment with progress and disabled state while fetching (ui.rs:3140-3376)
- [ ] 06-151 Pull segment: behind-count badge (999+ cap), progress, tooltip with shortcut (ui.rs:3163-3209, 4247-4297)
- [ ] 06-152 Push segment: ahead-count badge, progress, tooltip with shortcut (ui.rs:3173-3216)
- [ ] 06-153 Pull and push disabled when repo is read only or historical (ui.rs:3251, 3351-3373)
- [ ] 06-154 Sync buttons hover fade, focus ring, and press state (toolbar/sync_hover.rs:1-102)
- [ ] 06-155 Preferences icon button (ui.rs:3500-3508)
- [ ] 06-156 More actions button with update-available dot (ui.rs:3509-3531)
- [ ] 06-157 Actions palette: search translated command names (toolbar/actions.rs:251-552)
- [ ] 06-158 Actions palette: scoped commands (repo-only and no-repo variants) (toolbar/actions.rs:294-331)
- [ ] 06-159 Actions palette: check for updates appears when available or when searching (toolbar/actions.rs:321-328)
- [ ] 06-160 Empty repository list: "GitHalo" brand mark (ui.rs:3391-3403)
- [ ] 06-161 Click in title bar empty area closes toolbar popover (ui.rs:3382-3389)
- [ ] 06-162 Toolbar popover list virtualised, up to 8 rows visible (toolbar.rs:359-381)

### 3.4 Overlays, popup menus, dialogs

- [ ] 06-163 One overlay at a time: menu, toolbar, dialog, history display, commit refs (overlay.rs:145-154, 1441-1531)
- [ ] 06-164 Click or right-click outside closes overlay (overlay.rs:1447-1462)
- [ ] 06-165 Dialogs open centred with dim backdrop and Cancel (overlay.rs:2029-2061)
- [ ] 06-166 Context menus open in-window if they fit, else as separate native popup window (overlay.rs:908-1094)
- [ ] 06-167 Native popup flips or clamps to display bounds (overlay.rs:276-317)
- [ ] 06-168 Popup closes when its window loses focus (overlay.rs:604-614, 627-684)
- [ ] 06-169 Popup reused on macOS for fast reopening (overlay.rs:337-574, 977-999)
- [ ] 06-170 Menu actions run on the main window even when clicked in the popup (overlay.rs:799-836)
- [ ] 06-171 Menu opening animation (85 ms fade) (overlay.rs:1505-1509)
- [ ] 06-172 Menu contents swap without closing (replace menu) (overlay.rs:1096-1155)
- [ ] 06-173 Focus restore when overlay closes (overlay.rs:1174-1220, 1222-1226)
- [ ] 06-174 Tab cycles focus and keeps it inside an open overlay (overlay.rs:1228-1241)
- [ ] 06-175 Escape closes top overlay; admin removal cancel handled first (ui.rs:4000-4010)
- [ ] 06-176 Cancel side effects when closing a preview dialog (cross, review, cherry-pick, repo op, conflict, adopt) (overlay.rs:1174-1214)
- [ ] 06-177 Submit-then-dismiss does not cancel dispatched preview (overlay.rs:1160-1172)
- [ ] 06-178 Unsaved changes dialog: discard, save and continue, cancel (ui.rs:2880-3013)
- [ ] 06-179 Unsaved changes list shows up to 8 paths plus count (ui.rs:2913-2956)
- [ ] 06-180 Save then continue waits for save, re-checks dirty before action (ui.rs:2800-2878)
- [ ] 06-181 Error detail dialog with copy details (ui.rs:3015-3064)
- [ ] 06-182 Native folder picker for add repository and relocate (overlay.rs:1243-1372)
- [ ] 06-183 Group name dialog: create or rename, blank name rejected (overlay.rs:1374-1439, 2063-2101)
- [ ] 06-184 Delete group dialog: option to remove repos or keep them (default remove) (overlay.rs:2102-2292)
- [ ] 06-185 Clear group and clear ungrouped confirm with impact summary (overlay.rs:2293-2370)
- [ ] 06-186 Remove repository confirm with option to remove exclusive nested repos (default on) (overlay.rs:2371-2512)
- [ ] 06-187 Repository context menu: fetch, pull, fetch with nested, pin top, reset order, scan nested, note, copy path, relocate, git version, proxy, detach, groups, remove (overlay.rs:1715-1983)
- [ ] 06-188 Group context menu: add repo, search in group, rename, reset sidebar order, clear, delete (overlay.rs:1630-1714)
- [ ] 06-189 Membership menu: add, remove, or move between groups (overlay.rs:1984-2025)
- [ ] 06-190 Add menu: add local repo, clone, init, create group (overlay.rs:1599-1629)
- [ ] 06-191 Commit-changed-file and directory menus probe whether the path exists (overlay.rs:855-906)
- [ ] 06-192 History scope menu: current branch or all branches (overlay.rs:1538-1557)
- [ ] 06-193 Branch placement menu: below, beside, off (navigation.rs:251-268)
- [ ] 06-194 Diff text context menu: copy selection, copy line, select all (side or code), clear selection (overlay.rs:3016-3132)
- [ ] 06-195 Clone, init, and git version dialogs open from menus and palette (toolbar/actions.rs:156-157, 121-132)
- [ ] 06-196 Dialog widths responsive to viewport (overlay.rs:2029-2951)
- [ ] 06-197 Settings dialog fills viewport within bounds (overlay.rs:2857-2870)
- [ ] 06-198 Close-tab confirmation dialog for repo tabs (overlay.rs:2901-2936)
- [ ] 06-199 Sync-worktree and switch-repo unsaved prompts (overlay.rs:1374-1439; ui.rs:2776-2784)
- [ ] 06-200 Pending new branch form and stash save form open after loads finish (ui.rs:3066-3081)
- [ ] 06-201 Conflict attention switches to Commit panel when merge conflict appears (ui.rs:2502-2526)
- [ ] 06-202 Auto-open first task file (conflict first) in Commit and Stash views (ui.rs:2528-2602)
- [ ] 06-203 Escape in search: clears text, then focus returns to shell (ui.rs:2632-2646)

### 3.5 Empty, loading, and error states in this slice

- [ ] 06-204 Welcome screen when workspace ready and no repos (ui.rs:4218-4219, 3534-3607)
- [ ] 06-205 "Select repository" title when none selected (ui.rs:3093)
- [ ] 06-206 "Pulling..." / "Pushing..." / "Committing..." status (ui.rs:3855-3869)
- [ ] 06-207 Picker empty states: no repositories, no matching repositories, no matching actions (toolbar.rs:341-353)
- [ ] 06-208 Diff whitespace-only empty state (ui.rs:1911-1941)
- [ ] 06-209 Repo error shown in status bar in red, dismissable (ui.rs:3822-3827, 3913-3922)
- [ ] 06-210 Failed folder picker sets notice (overlay.rs:1360-1366)
- [ ] 06-211 Failed save shows error dialog (ui.rs:2847-2860)
- [ ] 06-212 Copied feedback in status bar and version info (ui.rs:2255-2264; overlay/app_menu.rs:956-958)
- [ ] 06-213 Empty repository list in picker shows empty actions (toolbar.rs:341-347)
- [ ] 06-214 Repo removed under an open menu: menu returns no items (overlay.rs:1720-1722)
- [ ] 06-215 Missing repo in switch returns without change (toolbar/actions.rs:74-78)

Note: 06-200 through 06-215 are small, grouped behaviours. Each has the file:line given.

## 4. UI

Each view, pane, dialog, menu and state in this slice.

- Main window (`main-window`, ui.rs:3987-4244). Layout top to bottom: title bar (height 2.625 rem, ui.rs:3381; 42 px at 100 percent UI scale), remote progress banner (28 px, shown only during pull or push, ui.rs:3690-3804), body, status bar (26 px, ui.rs:3837-3838). Body is `navigation`: repository board (left, width from `repository_width`, sidebar sash 4 px), centre column with repo tab strip, local bar, optional restore bar (2 rem), then task column and history. Narrow (< 1080 px times scale) switches the board into a left drawer over a dimmed backdrop (navigation.rs:554-593).
- Title bar (ui.rs:3083-3532): left to right: optional macOS traffic-light space (80 px on macOS, 12 px elsewhere, toolbar.rs:22), repository picker button (min 96 px, max 260 px), linked-worktree pill, divider, current branch button (max 280 px), drag region, Fetch | Pull | Push segmented group (each 1.75 rem tall), Preferences icon, More icon. Linux adds window buttons (linux_window.rs).
- Status bar (ui.rs:3806-3925): dot and state label, hover hint, message (max 620 px), update pill.
- Welcome (ui.rs:3534-3607): centred 76 px app mark, heading, sub-text, "Add local repository" (primary), "Clone repository", "Initialize new repository" link. Whole view accepts dropped folders.
- Fullscreen diff header (ui.rs:1980-1987): title bar with back pill (23 px tall) and divider.
- Overlay layer (overlay.rs:1441-1531): deferred, priority 2, full-size backdrop, content centred for dialogs, anchored for menus and history display, below title bar for toolbar popover.
- Toolbar popover (toolbar.rs:224-429): repositories 24 rem wide anchored left under title bar; actions 19 rem wide anchored right. Header, search field, list (8 rows max, 2.875 rem rows for repos, 1.875 rem for actions), footer hint with Add repository (repos only).
- Popup menu (in-window overlay or native popup window, overlay.rs:687-722): rounded 8 px, 4 px padding, popup shadow, width per kind (overlay.rs:249-269), max height viewport - 24 px, scrollable.
- Dialog container (overlay.rs:2029-2061): role Dialog, 364 px default width, panel background, 12 px radius, 16 px padding, Cancel button bottom-right.
- Dialogs and their sizes: see overlay.rs:2063-2951 (listed in section 2.9).
- Settings dialog (overlay.rs:2857-2870): width 580 to 856 px, height 360 to 604 px, no padding; section list and filter inside `settings_dialog` (admin.rs, other slice).
- Shortcuts dialog (app_menu.rs:983-1127): 560 px; three titled groups; key pills in mono font; list max height 420 px.
- About dialog (app_menu.rs:891-981): 460 px; title with version pill; description; engine and license lines; four buttons.
- Unsaved changes dialog (ui.rs:2880-3013): 480 px; heading, description, up to 8 paths in a box, buttons.
- Error detail dialog (ui.rs:3015-3064): 580 px max; mono scroll body (140 to 360 px tall); copy and close buttons.
- Group delete dialog (overlay.rs:2102-2292): 436 px with two option cards.
- Remove repo dialog (overlay.rs:2371-2512): 416 px when nested repos exist, else 364 px; optional card.
- Cross history dialog (overlay.rs:2889-2900): near full window; background sidebar colour.
- Diff text context menu (overlay.rs:3016-3132): 228 px.
- Branch placement menu (navigation.rs:251-268): three checked items.
- Empty states and loading states: see 06-204 to 06-215.

Interaction rules that apply everywhere in this slice:
- Dialogs and popups close on Escape (ui.rs:4000-4010; overlay.rs:704-706) and on outside click (overlay.rs:1447-1462).
- Overlay opens only when no other overlay is open (most `on_action` handlers check `overlay.is_none()`, app_menu.rs:471-873).
- Menu and popup items run through `run_menu_action` (overlay.rs:799-836).

## 5. Child processes and network

No child process is spawned directly by the files in this slice. The points below are where the shell reaches the outside world.

| Where | What | Args / limits | Cancel | Untrusted input |
|---|---|---|---|---|
| ui.rs:245-269 | Preferences writer thread `githalo-prefs-writer` (file write, no process) | Writes `AppPreferences::default_path()`; coalesces queued saves | Thread lives for app life | Preference values come from settings UI |
| ui.rs:645 | `Workspace::new(database_path())`: opens the workspace database; background updates | Channel drained up to 128 per batch (ui.rs:693) | Dropped with view | Repo paths from DB |
| ui.rs:1004 | `githalo::platform::reduced_motion()` on background executor | none | Task drop | none |
| ui.rs:1390-1392 | `filter_monospace_fonts(all_font_names())` on background executor (system font enumeration) | none | Guarded by `fonts_loading` | none |
| ui.rs:1197-1207 | Focus-return fetch: 600 ms timer, then `start_focus_fetch(visible repos)` (network fetch, implemented in workspace) | 600 ms delay | Dropped when focus lost (ui.rs:1190, 1213-1214) | Repo list |
| ui.rs:1220-1250 | Auto-fetch loop: first check after 5 s, then every 60 s, `check_due_auto_fetches()` (network fetch, implemented in workspace) | interval 5 s, 60 s | generation counter (ui.rs:1221-1236) | Repo list |
| ui.rs:1001, 774 | Auto update loop and `maybe_auto_check_updates` (network update check, implemented in updater_ui) | not read in this slice | Unclear | Unclear |
| ui.rs:1283-1286 | Relative-time ticker, 60 s timer, no I/O | 3720 s window | Task drop | none |
| app_menu.rs:226-228, 971 | `cx.open_url` to GitHub, Releases, Issues (opens system browser; no fetch from this code) | hard-coded URLs | none | none |
| overlay.rs:1325-1372 | Native folder picker `prompt_for_paths` (OS dialog) | directories only; multiple for Add | User closes dialog | Picker result paths go to `AddRepos` / `RepairRepo` |
| overlay.rs:855-906 | Background `is_file`/`is_dir` probes on commit file paths | none | Result discarded if repo changed (overlay.rs:887) | Paths from commit diffs |
| overlay.rs:337-574 | macOS Objective-C runtime calls via `objc_msgSend` FFI (window control) | no network | none | none |
| ui.rs:634 | Env var `GITHALO_THEME` read at startup | parsed by `parse_theme_hint` | none | Environment |
| ui.rs:3932-3942 (also toolbar.rs:181) | Env var `HOME` read once (cached) for `~` path shortening | none | none | Environment |
| app_menu.rs:570-578 (also toolbar/actions.rs:170-177) | `reveal_in_file_manager(root)` (opens OS file manager) | Called from here; implementation in file_viewer.rs (other slice), not read | Unclear | Repo root path |

Timeouts and output caps: none in this slice. Error messages shown in the status bar are capped to 180 characters for the first line (ui.rs:3874-3878).

## 6. State, threads, caches and files on disk

- `DesktopView` (ui.rs:382-547): the shell's state. About 200 fields in one struct, owned by the GPUI entity. Holds the `Workspace` model, focus handles, text fields, scroll handles, overlay slot, popup window handle, and a mirror of every saved preference.
- `Overlay` slot (overlay.rs:145-154): one value. Owner: DesktopView.
- Popup menu state: `popup_menu` window handle, `popup_menu_visible`, `popup_menu_seq` (wrapping counter that invalidates stale callbacks), `popup_ns_window` (macOS raw pointer stored as `usize`, ui.rs:406-413). Owner: DesktopView. Cap: one popup at a time.
- `PopupMenuWindow` (overlay.rs:581-590): one per native popup window.
- Thread-local `MENU_HEIGHT_ACC` (overlay.rs:241-247): accumulates menu heights during a measure pass; reset each measure. Owner: the UI thread.
- `installed_menu` (ui.rs:408): last `AppMenuState` pushed to the native menu bar. Owner: DesktopView. Prevents rebuilds.
- Toolbar picker: row cache `RefCell<Option<RepoResults>>` keyed by query, board version and selected repo (toolbar.rs:37, 149-172). Owner: the picker overlay.
- Monospace font cache: `monospace_fonts_cache: Option<Vec<String>>` (ui.rs:463), computed once; `fonts_loading` guard.
- Sidebar caches: `sidebar_board_cache`, `nested_visible_limits` (ui.rs:392, 400), `nested_limits_version`.
- Relative time ticker task (ui.rs:468, 1267-1296): dropped when format is absolute.
- Auto-fetch: `auto_fetch_generation` (ui.rs:522), `focus_fetch_delay` task (ui.rs:520), `window_active` (ui.rs:521).
- Update timers: `auto_update_generation` (ui.rs:543), `last_update_check_epoch` (ui.rs:540), `skipped_update_version` (ui.rs:541), `app_update` state (ui.rs:542).
- Activation reload throttle: `last_activation_reload` (ui.rs:544), `suppress_activation_reload_until` (ui.rs:545). Reload at most every 3 s (ui.rs:608).
- Notice and status: `notice` (ui.rs:415), `HoveredHintBar.feedback` task (ui.rs:154).
- Sync hover fades: `SyncHover` (toolbar/sync_hover.rs:19-23), three `HoverFade`s.
- Preferences file: `AppPreferences::default_path()` (ui.rs:252). Written in full, about 80 keys (ui.rs:1089-1164). Writes are coalesced: only the newest snapshot reaches disk (ui.rs:255-263).
- Workspace database: `database_path()` (ui.rs:645; path defined in workspace, other slice). Test-only path `workspace.sqlite3` in a temp dir (toolbar.rs:619).
- Caps in this slice: recent repos list limited to `i18n::RECENT_REPO_LIMIT` (toolbar.rs:84; value not read here); update batch 128 (ui.rs:693); dirty file list 8 (ui.rs:2915); status message first line 180 chars (ui.rs:3878); repo picker shows 8 rows (toolbar.rs:254); popup menu content height limited to viewport minus 24 px (overlay.rs:1496); "999+" badge cap (ui.rs:4250-4251); recent-commit window 3720 s over first 32 commits (ui.rs:1283-1285); UI scale 90 to 130 (ui.rs:1351); code font size MIN to MAX (ui.rs:1421-1422); branches drawer 140 to 460 px (ui.rs:4164); draft height 64 to 260 px (ui.rs:4168).

## 7. Suspicions (unverified: read while surveying; not run)

1. ui.rs:720-722 and 681-746: when a background update batch changes repo order, the whole preference record is cloned and sent to the writer (about 80 fields). Then every panel sync runs (ui.rs:723-738) for each batch. Could be heavy on busy repos. Unverified.
2. ui.rs:1322-1328: `apply_auto_fetch_settings` calls `check_due_auto_fetches()` on the UI thread. If that does work (not just scheduling), it stalls input. The comment at ui.rs:1238 says scheduling does not change the workspace. Unverified.
3. ui.rs:2827-2878: `save_editor_changes` waits for a reply on `reply.recv()`. If the workspace never replies, the pending close/switch is never run and no message appears. Unverified.
4. ui.rs:3979 and 3450: `abbreviate_home_path` allocates a new string every frame (titlebar and status bar). Minor. Also `sidebar_badge_counts` each frame (ui.rs:3986).
5. ui.rs:3083-3532: `titlebar()` rebuilds the whole action group and formats tooltips on every render, including `format_remote_action_tip` (ui.rs:4255-4297). Minor per-frame cost.
6. overlay.rs:1478 and 699: `Overlay::Menu` and `PopupMenuWindow::render` call `menu_items(kind)` on every frame, which builds every row (including branch lists). Large branch or commit menus rebuild on every repaint. Unverified cost.
7. overlay.rs:838-851: `measure_menu_size` builds the whole menu once just to measure it, before the real build. Doubles the cost of each open. Unverified.
8. overlay.rs:1305-1318: after 16 polls (about 256 ms) the folder picker is launched even if the main window is still not active. The comment at overlay.rs:1280-1281 says a non-foreground owner can make the native picker fail on Windows. Unverified.
9. overlay.rs:604-614 and 627-684: activation-driven closing of popups races with `popup_menu_seq`. Reviewed logic only. Unverified.
10. overlay.rs:337-574 (macOS `mac_popup`): many `unsafe` calls through `objc_msgSend` cast to function pointers with fixed signatures; `msg_rect` uses `objc_msgSend_stret` on x86_64 only and a direct `objc_msgSend` on aarch64. Correctness depends on the platform ABI for each signature. Not run on macOS. Unverified.
11. overlay.rs:1000-1005 and 1007-1020: a stale popup handle is removed in two places; a closed window could still be used if `popup_ns_window` is stale. Unverified.
12. ui.rs:4000-4082: Escape has a long ordered chain. Adding a new overlay type requires editing this chain; easy to get wrong. Maintenance risk.
13. app_menu.rs:1000-1051 and app_menu.rs:983-1127: the shortcuts dialog is hand-written and can drift from `bind_keys`. For example, Ctrl+Alt+Y (reload) is not listed. Maintenance risk.
14. app_menu.rs:319, 357-361, 368-371, 389, 938-945: several menu and dialog strings are hard-coded English (for example "Stash / Shelf", "90%", "Git", "Rust 2024 + GPUI + syntect", "Apache License 2.0"). Bypasses the i18n table. Confirmed in source, not a runtime bug.
15. app_menu.rs:226-228 and 971: external URLs are hard-coded to the upstream fork. Confirmed in source.
16. app_menu.rs:153-157 and ui.rs:278-282: mod key is chosen at compile time from `cfg!`. On macOS `cmd-h` and `alt-cmd-h` (app_menu.rs:213-214) are not mod-based; intentional.
17. ui.rs:367 and app_menu.rs:213: `Quit` on mod-Q has no context (global), so it runs even while a text field has focus. Reviewed, intended, but worth noting.
18. ui.rs:306-311 and app_menu.rs:182: several keys are bound in more than one context (mod-C, mod-A, mod-F). Ambiguous if the context order changes. Unverified.
19. overlay.rs:2102-2292 and overlay.rs:1692: the delete-group dialog defaults to "remove repositories" (`remove_repos: true`). The remove-repository dialog defaults to removing exclusive nested repositories (`remove_nested: true`, overlay.rs:1974). A user who confirms quickly removes more than the top repo. Labelled UX risk; the dialog text says files on disk are untouched.
20. toolbar.rs:249-253: width computed as `viewport.width - px(...)` could go negative on very small windows, and `max_list_height` is clamped only at the bottom. Unverified.
21. toolbar.rs:197-205: `ids[..prefix].contains` in a loop is O(n^2) over all repos on an empty query. Cached per board version. Fine for tens of repos, slow for thousands. Unverified.
22. toolbar/actions.rs:267-292: every keystroke checks every translation of every command (about 60 commands times all languages). Small, but avoidable.
23. navigation.rs:24-28: `width.clamp(216*scale, limit)` has a fixed minimum and a computed maximum. If the maximum falls below the minimum, the clamp result depends on the `clamp` implementation (std clamp panics). The maximum depends on `history::SIDE_BY_SIDE_MIN_WIDTH` (not read here). Unverified for very small windows.
24. ui.rs:1344-1353 (`step_ui_scale`) and navigation.rs:444-461: scale is applied to the rem size on every change, and the whole sidebar is re-measured. Not a bug. Recorded for the perf budget.
25. linux_window.rs:48-52 and 150-156: resize handles are rebuilt every frame. Fine, but note the comment says fixed hit regions were chosen to avoid mouse-move invalidations.

## 8. Unclear

- `githalo::platform::reduced_motion()` and `display_path()`: implementation not in this slice.
- `reveal_in_file_manager` (file_viewer.rs): whether it spawns a child process (for example `explorer`, `open`, `xdg-open`) and with which arguments. Not read.
- `updater_ui` update checks: endpoint, timeout and whether it uses the network directly. Not read.
- `check_due_auto_fetches`, `start_focus_fetch`, `FetchRepo`, `FetchAllRepositories`, and `Workspace::new`: the actual network and process behaviour is in the workspace crate (other slice).
- `AppPreferences` fields and whether proxy URLs with credentials are stored in plain text in the preference file (ui.rs:1160-1163, 975-977). Storage format is in `i18n` (not read here).
- `i18n::RECENT_REPO_LIMIT` value (toolbar.rs:84).
- `history::SIDE_BY_SIDE_MIN_WIDTH` value (navigation.rs:25).
- `DesktopView::sidebar_badge_counts`, `sidebar_pull`, `can_extend_batch_fetch`, `can_fetch_all_repositories`: defined in other files.
- `menu_items` bodies for branch menus, commit menus, editor tools, working change menus (overlay.rs calls into other slices).
- `settings_dialog`, `repository_board`, `repo_tab_strip`, `local_bar`, `history`, `task_sidebar`, `cross_dialog`, `history_display_panel`, `update_menu_label`: defined in other files.
- `LanguagePreference::label()` (app_menu.rs:380): whether the language names are localised.
- The purpose of `SyncAction::id()` returning "refresh-current" for Fetch (toolbar/sync_hover.rs:58): probably a leftover name; affects only the element id.
- Whether macOS `objc_msgSend` casts (overlay.rs:385-453) are valid for all macOS versions; not run.

## 9. Coverage

Every manifest file, with line count and last line read in full:

| File | Lines | Last line read | Status |
|---|---|---|---|
| client/src/ui.rs | 4405 | 4405 (end) | Read in full, 7 chunks |
| client/src/ui/app_menu.rs | 1147 | 1147 (end) | Read in full, 2 chunks |
| client/src/ui/linux_window.rs | 269 | 269 (end) | Read in full |
| client/src/ui/navigation.rs | 719 | 719 (end) | Read in full, 2 chunks |
| client/src/ui/overlay.rs | 3422 | 3422 (end) | Read in full, 6 chunks |
| client/src/ui/toolbar.rs | 676 | 676 (end) | Read in full |
| client/src/ui/toolbar/actions.rs | 552 | 552 (end) | Read in full |
| client/src/ui/toolbar/sync_hover.rs | 163 | 163 (end) | Read in full |

Total: 11,353 lines, all read. Nothing skipped. The "Unclear" section (8) lists behaviour that lives in other files and was not followed, by design of this slice.







