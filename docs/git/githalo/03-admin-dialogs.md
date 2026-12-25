# Survey 03: admin dialogs (clone, init, remotes, tags, preferences, updater)

Source root: `C:/Users/v3dqn/Work/0901/githalo`. All paths are relative to it unless absolute. Line numbers are from the files as read.

Manifest (3 files): `client/src/ui/admin.rs` (7371 lines), `client/src/ui/admin/preferences.rs` (601 lines), `client/src/ui/updater_ui.rs` (1289 lines).

Status: COMPLETE. All three manifest files were read in full. Feature count 100 (03-001 to 03-100).

## 1. What this slice does

These files hold the desktop "admin" dialogs of GitHalo's GPUI front end. They are overlays opened from the sidebar, the top bar and the settings screen. They do the following:

- Clone a remote repository into a chosen directory, with an optional branch and a per-repo proxy choice.
- Initialise a new repository in a chosen directory.
- List, add, rename and remove remotes of a worktree.
- Show and manage tags, including the tag list per remote.
- Edit application preferences (appearance, code and diff, general, network proxy, updates, workspace, shortcuts), and per-project Git binary and proxy configuration.
- Show the self-updater state and actions.

Most dialogs are built on `Dialog` / `Overlay` from `client/src/ui/overlay.rs` and call `dispatch_repo_op` with a `RepoOpAction`, so the real Git work happens in the `githalo` library crate (`repo_admin`, `branch_ops`, `proxy`, `git_env`), not in these files.

```mermaid
flowchart TD
  A[admin.rs: DesktopView dialog openers] --> B[Clone form]
  A --> C[Init form]
  A --> D[Remotes dialog]
  A --> E[Tags dialog]
  A --> F[Compare revisions and file inspect]
  A --> G[Git path and proxy dialogs]
  P[admin/preferences.rs: settings sections] --> G
  P --> H[Appearance, code and diff, general, workspace, shortcuts]
  U[updater_ui.rs: updater panel] --> I[Update check, download, install]
  B --> J[githalo::repo_admin]
  C --> J
  D --> J
  E --> J
  G --> K[githalo::git_env and githalo::proxy]
  F --> L[githalo::history and blame data]
  B --> M[dispatch_repo_op via RepoOpAction]
  D --> M
```

## 2. Files

### 2.1 `client/src/ui/admin.rs` (7371 lines)

Purpose: the main admin dialog file. It defines the dialog state structs, the blame and history file-inspect view with its cache, the compare-revisions view, the clone and init forms, the remotes manager, and the `DesktopView` methods that open them, submit them and render them.

Main types (all `pub(super)` unless noted):
- `SettingsSection` (enum, L54-64): Appearance, CodeAndDiff, General, NetworkProxy, Updates, Workspace, Shortcuts. Default Appearance.
- `CloneProxyMode` (L66-72): Inherit (default), Direct, Custom.
- `CloneRepoForm` (L74-88): group, url, destination, branch and optional note inputs, proxy mode and proxy URL input, save-proxy flag, `last_auto_dest`, `dest_customized`, error.
- `InitRepoForm` (L90-95): group, directory and branch inputs, error.
- `RemotesDialog` (L97-103): `pending_remove` (private), target, name and URL inputs, error.
- `GitPathConfigDialog` (L106-114): repo scope, return-to-settings flag, path input, probe sequence, probing flag, probe result, error.
- `ProxyDialogMode` (L116-122): Default, Direct, Custom.
- `ProxyConfigDialog` (L125-136) with `impl` L138-144 `cancel_probe` and `Drop` L146-150 that sets the cancel flag on the in-flight probe.
- `PrecomputedBlameRow` (L152-162), `BlameCommitSummary` (L164-170): cached per-line and per-commit display data.
- `FileInspectFilterCache` (L172-178), `FileInspectViewCache` (L180-188): cache of rows, commit summaries, syntax spans, filter results.
- `FileInspectDialog` (L410-420): target, revision, path, blame-or-history flag, filter input, selected OID, two scroll handles, shared cache.
- `CompareDiffLineKind` (L422-429), `CompareDiffLine` (L431-434), `CompareDiffLinesCache` (L464-469).
- `CompareRevisionsDialog` (L471-481): target, from and to OIDs, optional labels, working-tree flag, two scroll handles, diff cache.
- `TagsDialog` (L483-488): target, highlighted tag, selected remote, scroll handle. Used by `open_tags_dialog` (L2981) and `tags_dialog` (L3007).

Functions:
- `format_blame_display_line(raw)` (L192-217): cuts a line at 4096 bytes on a char boundary, turns tabs into four spaces, adds " …" when cut.
- `blame_author_initials(name)` (L219-236): two initials, or the first two chars.
- `blame_avatar_color(name)` (L238-244): djb2-style hash into `theme().avatar_palette`.
- `FileInspectViewCache::prepare(data)` (L253-336): builds the rows, the commit map and the highlight input. Age bucket 0 (newest) to 5 (oldest) per distinct date.
- `FileInspectViewCache::ensure_filter(raw_query, data, blame_scroll)` (L338-407): `:N` jumps to line N and scrolls to it. Any other text filters blame rows (content, author, short OID, date) and history rows (subject, author, OID, date), matching case-insensitively, and caches the result by query.
- `compare_lines(diff)` (L436-462): classifies each diff line as hunk, add, delete, meta or context.
- `DesktopView::open_clone_dialog` (L491-566), `handle_clone_destination_edited` (L568-589), `sync_clone_destination_from_url` (L591-616), `browse_clone_destination` (L618-660), `browse_init_directory` (L662-693), `open_init_dialog` (L695-722), `open_remotes_dialog` (L724-758).
- `clone_repo_dialog` (L760-866): renders the clone form. `clone_proxy_section` (L868-982): proxy segmented control and save-for-repo checkbox.
- `submit_clone` (L984-1048): validates URL and destination, validates a custom proxy with `validate_proxy_url`, then dispatches `RepoOpAction::CloneRepository`.
- `init_repo_dialog` (L1050-1100), `submit_init` (L1102-1126): dispatches `RepoOpAction::InitRepository`.
- `cancel_admin_removal` (L1128-1137): clears a pending remote removal.
- `remotes_dialog` (L1139-1349): remote list, remove confirmation, add or update form.
- `submit_remote_upsert` (L1351-1387): dispatches `AddRemote` or `SetRemoteUrl`.
- `open_file_inspect_dialog` (L1389-1397) and `open_file_inspect_dialog_mode` (L1399-1445): dispatches `LoadFileInspect`.
- `open_compare_revisions_dialog` (L1447-1455), `open_compare_revisions_labeled` (L1457-1492): dispatches `LoadCompareRevisions`.
- `open_compare_working_tree_dialog` (L1494-1523): dispatches `LoadCompareWorkingTree`.
- `open_inspected_commit` (L1525-1550): with force-diff, opens a commit file diff tab; otherwise locates the file commit.
- `file_inspect_dialog` (L1552-2613): render of the blame and history view (see section 4).
- `compare_revisions_dialog` (L2615-2979, see 2.1a).

Callers (grep over `client/src`): the dialog openers are called from `ui.rs`, `ui/app_menu.rs`, `ui/toolbar/actions.rs`, `ui/branches.rs`, `ui/history.rs`, `ui/change_menu.rs`, `ui/cherry_pick.rs`, `ui/file_viewer.rs`, `ui/worktrees.rs`, `ui/overlay.rs` and `ui/repo_ops.rs`. Per-function caller lines are in sections 4 and 8.

### 2.2 `client/src/ui/admin/preferences.rs` (601 lines, read L1-601)

Purpose: helpers for the Settings dialog: theme and layout tiles drawn with a canvas, the auto-fetch settings card, and the monospace font picker. It is a child module of `admin.rs` (`mod preferences;` at admin.rs:1), so it uses `super::*`.

Types and functions:
- `enum Example` (L7-11): `Theme(ThemePreference)` or `Layout(Placement)`.
- `fn diagram(example)` (L13-93): a `canvas` that paints a miniature UI with `fill` quads. Layout examples paint a sidebar and a bottom bar, and mark the branch panel as below, beside or hidden. Theme examples paint a light and a dark palette (`LIGHT_PALETTE`, `DARK_PALETTE`), and the System example clips at the middle (L39-56). Fixed size 78 px high (L91).
- `fn tile(id, label, active, example)` (L95-142): a selectable card with role Button, `aria_selected`, tab stop, border and tooltip.
- `impl SettingsSection::matches(label, query)` (L144-207): section search. A section matches if its label or one of its option labels contains the query (query is already lower-cased by the caller, admin.rs:4794).
- `DesktopView::select_settings_section` (L210-228): sets the section, clears the settings filter, loads monospace fonts on Code and diff (L218-220), starts the global Git probe on General if none is cached and none is running (L221-226).
- `DesktopView::auto_fetch_settings` (L230-460): card with three parts: interval chips (`AUTO_FETCH_INTERVALS`, L238-283), scope radio rows (ActiveRepo, ActiveAndVisibleTopLevel, ActiveAndAllTopLevel, L233-237 and L301-386), a background toggle that calls `apply_auto_fetch_settings` (L387-436), and a focus-fetch toggle that calls `toggle_focus_fetch` (L437-447). Scope rows and background are dimmed and not clickable when the interval is Off (L330-339, L404-414). The scope title shows the count from `auto_fetch_scope_count()` (L295-300).
- `theme_choices` (L462-480): System, Light and Dark tiles that call `set_theme`.
- `layout_choices` (L482-507): Below, Beside and Hidden tiles. The current value is derived from `show_branches_panel` and `show_branches_drawer` (L488-494). Calls `set_branch_preference`.
- `font_picker` (L509-586): a "System default" row, a loading line while fonts load (L530-536), and a `uniform_list` of monospace font names, 28 px per row, shown at most 4 rows high (L582). Clicking a row calls `set_code_font_family`. Each row renders its name in that font (L564).
- Test `section_search_includes_options_and_empty_query_restores_navigation` (L589-601).

Callers: `auto_fetch_settings`, `theme_choices`, `layout_choices`, `font_picker` are called from `admin.rs` settings panes (L5125, L5726, L5794, L6011, L6726). `select_settings_section` is called from the settings nav (admin.rs:4898), the Confirm handler (admin.rs:5064) and the appearance link (admin.rs:5235).

### 2.3 `client/src/ui/updater_ui.rs` (1289 lines, read L1-1289)

Purpose: in-app self-update. It holds the update state machine, the background auto-check loop, the update dialog body, the status bar update pill, and unit tests. Doc comments are in Chinese. Translated: "in-app update interaction logic, bottom-right notice card, status bar progress pill and update dialog UI".

Types and functions:
- `enum AppUpdateState` (L23-51): `Idle`, `Checking { manual }`, `UpToDate { version }`, `Available { release }`, `Downloading { release, downloaded, total, percent, stage, cancel }`, `ReadyToRestart { prepared }`, `Error { message, release }`.
- `restart_auto_update_loop(check_on_start)` (L56-101): bumps a generation counter (L61-62). Returns if auto-check is off (L63-65). Otherwise spawns a task: wait 4 s (L67), optional check on start (L68-82), then loop: sleep `AUTO_CHECK_INTERVAL_SECS` and call `maybe_auto_check_updates`, stopping when the generation changes or the view is gone (L83-98). Called at startup from ui.rs:1001 and from the Settings toggle (admin.rs:6655).
- `maybe_auto_check_updates` (L104-111): checks only in states from `can_auto_check_in_state`, and only when `should_auto_check(last_update_check_epoch, now)` is true.
- `open_update_dialog` (L114-128): sets `manual` on an in-flight check (L115-117), opens `Dialog::AppUpdate`, and starts a manual check when state is Idle, UpToDate or a release-less error (L118-127).
- `start_update_check(manual)` (L131-199): ignores the call while checking or downloading (L132-137). Spawns OS thread `githalo-update-check` running `check_latest_release(current version)` (L141-149). On result: Available sets state (silently Idle if the version was skipped and the check is automatic, L167-170); UpToDate (state `UpToDate` only for manual checks, L176-180); error (manual shows Error, automatic goes silently to Idle, L183-193). Saves preferences after results (L172, L181).
- `start_update_download(release)` (L202-289): ignores the call while downloading. Creates an `AtomicBool` cancel flag (L206), sets state Downloading (L207-214), spawns OS thread `githalo-update-download` running `download_and_prepare_update` with a progress callback (L225-237). Messages are `Progress` and `Done` on an unbounded channel (L217-222, L232, L235). Done: Ok gives ReadyToRestart; Err gives Available if cancelled, else Error with the release (L260-278).
- `cancel_update_download` (L291-302): sets the cancel flag and returns to Available.
- `skip_update_version(version)` (L304-314): stores the skipped version, returns to Idle, saves preferences, closes the dialog.
- `install_prepared_update` (L316-354): runs `apply_prepared_update_and_relaunch` on the background executor (L323-326). `RestartNow` calls `cx.quit()` (L331). `OpenedInstaller` sets a notice (L332-341). Error sets notice and Error state (L342-348). Called from ui.rs:2760 and 2795.
- `has_update_notice` (L356-363): true for Available, Downloading or ReadyToRestart. Used by the top bar (ui.rs:3513).
- `update_menu_label` (L366-392): label for the More actions menu entry (toolbar.rs:238), with download stage text and percent.
- `app_update_dialog` (L395-898): dialog body per state (section 4).
- `render_status_bar_update_pill` (L902-1022): status bar pill (ui.rs:3924).
- `enum UpdateTone` (L1025-1032), `struct StatusBarUpdatePill` (L1034-1041).
- `can_auto_check_in_state` (L1043-1050): Idle, UpToDate, or Error without release.
- `download_stage_progress_ratio` (L1052-1059): fixed progress per stage: VerifyingChecksum 0.94, ExtractingApp 0.97, VerifyingSignature 0.99, and percent/100 while downloading.
- `status_bar_pill_summary` (L1061-1141): maps each state to pill label, tooltip, tone, dot and progress. Checking pill only when manual (L1063-1073).
- Tests (L1143-1289): `can_auto_check_in_state_allows_idle_uptodate_and_check_error_only` and `status_bar_pill_summary_tracks_each_update_stage`.

Callers: `open_update_dialog` from app_menu.rs:478, 965, toolbar/actions.rs:238, admin.rs:6704, updater_ui.rs:997. `start_update_check` from updater_ui.rs:76, 109, 126, 508, 883. `has_update_notice` from ui.rs:3513. `update_menu_label` from toolbar.rs:238. `restart_auto_update_loop` from ui.rs:1001 and admin.rs:6655.

### 3b. Features (03-041 to 03-100)

- [ ] 03-041 Compare revisions: pick a changed file in the left list to load its diff (admin.rs:2660-2746)
- [ ] 03-042 Compare revisions: image files show an image preview instead of text (admin.rs:2759-2775)
- [ ] 03-043 Compare revisions: diffs over 96 KiB are classified in the background, with a loading state (admin.rs:2782-2815)
- [ ] 03-044 Compare revisions: diff lines coloured as hunk, added, removed, meta or context (admin.rs:436-462, 2818-2843)
- [ ] 03-045 Compare revisions: "Full file" opens a fullscreen tab, with a working-tree variant (admin.rs:2924-2969)
- [ ] 03-046 Compare revisions: empty, loading and cannot-load messages (admin.rs:2647-2653, 2879-2886)
- [ ] 03-047 Tags: list the tags of the active worktree, height capped at 45 percent of the window (admin.rs:3007-3110)
- [ ] 03-048 Tags: pick the push remote; defaults to origin, else the first remote (admin.rs:3021-3040, 3061-3100)
- [ ] 03-049 Tags: Push button on each tag, needs a writable repo and a selected remote (admin.rs:3200-3226)
- [ ] 03-050 Tags: Delete button opens the delete-tag dialog (admin.rs:3229-3248)
- [ ] 03-051 Tags: loading state, no-remote hint and no-tags hint (admin.rs:3042-3049, 3103-3106, 3261-3265)
- [ ] 03-052 Tags: opening the dialog loads tags and remotes, optional tag highlight (admin.rs:2981-3005)
- [ ] 03-053 Settings: opening clears the settings and shortcut filters and refreshes the Git probe on General (admin.rs:3290-3299)
- [ ] 03-054 Settings: section filter; Enter selects the first matching section (admin.rs:4794-4799, 5056-5067)
- [ ] 03-055 Settings: About button opens the About dialog (admin.rs:4929-4932)
- [ ] 03-056 Settings: UI scale minus, reset to 100 percent, and plus in steps of 5 between 90 and 130 (admin.rs:5143-5186)
- [ ] 03-057 Settings: display language chips from `LanguagePreference::ALL` (admin.rs:5191-5213)
- [ ] 03-058 Settings: theme tiles System, Light and Dark (preferences.rs:462-480)
- [ ] 03-059 Settings: code font size, presets 12, 14, 16, 18, line height, tab size 2, 4, 8, and font family (admin.rs:5549-5795)
- [ ] 03-060 Settings: reset code typography, enabled only when something differs from default (admin.rs:5470-5482)
- [ ] 03-061 Settings: diff viewer toggles for side-by-side, ignore whitespace and show whitespace (admin.rs:5798-5843)
- [ ] 03-062 Settings: code editor defaults for soft wrap, line numbers, Git markers and inline blame (admin.rs:5844-5906)
- [ ] 03-063 Settings: default pull strategy (fast-forward only, merge, rebase); saved on click (admin.rs:5909-6008)
- [ ] 03-064 Settings: automatic fetch interval, scope, background and fetch-on-focus (preferences.rs:230-459)
- [ ] 03-065 Settings: default clone directory set by folder picker, cleared, or left unset (admin.rs:6016-6146)
- [ ] 03-066 Settings: global Git executable configure and reset (admin.rs:6148-6281, 3395-3403)
- [ ] 03-067 Settings: per-repository Git override edit and remove (admin.rs:6180-6203, 6334-6369, 3386-3393)
- [ ] 03-068 Git path dialog: folder or file picker; live probe 250 ms after typing; Save needs a finished, successful probe (admin.rs:3405-3505, 3507-3544, 3821-3873)
- [ ] 03-069 Git path dialog: Use default or system path, Cancel returns to Settings when opened from there (admin.rs:3662-3819)
- [ ] 03-070 Settings proxy: global mode System, Direct or Custom with URL and bypass list (admin.rs:4620-4723, 6425-6457)
- [ ] 03-071 Settings proxy: "apply to software updates" toggle (admin.rs:4010-4018, 6539-6549)
- [ ] 03-072 Settings proxy: repository override list (max 5 rows visible), Configure current repository, Edit and Remove per row (admin.rs:6551-6611, 4020-4117, 3986-3993, 7253-7343)
- [ ] 03-073 Proxy dialog: test connectivity with cancel; a sample HTTP remote is used when known (admin.rs:4119-4218)
- [ ] 03-074 Proxy dialog: inheritance summary for repository scope (admin.rs:4245-4255, 7233-7251)
- [ ] 03-075 Proxy dialog: warning when a custom URL contains credentials (admin.rs:4482-4489)
- [ ] 03-076 Proxy dialog: Restore inheritance or Use system reset (admin.rs:4560-4575, 4602-4617)
- [ ] 03-077 Settings updates: automatic check toggle; saves and restarts the update loop (admin.rs:6635-6657)
- [ ] 03-078 Settings updates: "Check now" opens the update dialog (admin.rs:6704)
- [ ] 03-079 Settings workspace: branch panel placement Below, Beside or Hidden (preferences.rs:482-507)
- [ ] 03-080 Settings workspace: remember sidebar width, prioritise changed children, reduce motion (admin.rs:6736-6773)
- [ ] 03-081 Settings workspace: commit time format Relative or Absolute (admin.rs:6774-6798)
- [ ] 03-082 Settings workspace: commit details on or off, and position Right or Bottom (admin.rs:6799-6847)
- [ ] 03-083 Settings shortcuts: filterable reference list of navigation and Git keys (admin.rs:6852-6968)
- [ ] 03-084 Settings footer: "changes save automatically", or "applying proxy settings" while a proxy change runs (admin.rs:5012-5054)
- [ ] 03-085 Settings: Done button and close X close the dialog (admin.rs:4984-4999, 5048-5052)
- [ ] 03-086 Settings: section search matches the section title and its option labels (preferences.rs:144-207)
- [ ] 03-087 Settings: opening a section loads fonts (Code and diff) or the Git probe (General) lazily (preferences.rs:210-228)
- [ ] 03-088 Font picker: System default row, loading line, and monospace list of 28 px rows, at most 4 visible (preferences.rs:509-586)
- [ ] 03-089 Update dialog: checking state with a spinner dot and Close button (updater_ui.rs:432-461)
- [ ] 03-090 Update dialog: up-to-date state with "Check again" and Done (updater_ui.rs:462-518)
- [ ] 03-091 Update dialog: available state shows version, download size, release notes link, notes box (max 210 px), Skip version, Later, and Download when an asset exists (updater_ui.rs:519-653)
- [ ] 03-092 Update dialog: downloading state shows stage text, progress bar, Cancel and Continue in background (updater_ui.rs:654-756)
- [ ] 03-093 Update dialog: ready state shows Restart now, or Open package when in-place restart is not possible, plus Later (updater_ui.rs:757-825)
- [ ] 03-094 Update dialog: error state shows the message, Download manually (release page), Close and Retry (updater_ui.rs:826-889)
- [ ] 03-095 Status bar update pill: icon, dot, percent or stage label, progress bar; click opens the update dialog (updater_ui.rs:902-1022)
- [ ] 03-096 Auto-update: check 4 s after start, then on an hourly loop with a cooldown; background errors stay silent (updater_ui.rs:56-111, 183-193)
- [ ] 03-097 Auto-update: a skipped version does not prompt again on automatic checks (updater_ui.rs:167-169)
- [ ] 03-098 Update checks from the menu, command palette, Settings and status bar all open the same dialog (app_menu.rs:478, 965; updater_ui.rs:114-128)
- [ ] 03-099 More actions label shows the update state and download progress (updater_ui.rs:366-392)
- [ ] 03-100 Cancel an in-flight download; the state returns to Available (updater_ui.rs:291-302)

## 4. UI

Sizes are from the code. Clamp values are `min..max` in pixels.

- Clone repository dialog (admin.rs:760-982, 1050 for init): title, URL field, destination field with Browse button and a tip when no default directory is set, branch field, optional note field, proxy segmented control (Inherit, Direct, Custom), custom proxy field with hint, a save-for-repo checkbox, error line, and the Clone button. Opened from the toolbar, app menu and overlay (ui.rs:3589, app_menu.rs:526, overlay.rs:1607). Closes on success before the action runs (admin.rs:1046). Enter submits (admin.rs:845).
- Init repository dialog (admin.rs:1050-1100): directory field with Browse, branch field (default `main`), error line, and "Initialize and add" button. Opened from ui.rs:3605, app_menu.rs:521, overlay.rs:1616.
- Remotes dialog (admin.rs:1139-1349): title, repository line, list of remotes (max height 30 percent of viewport, clamped 90-220 px), a row per remote with name pill, fetch URL and push URL when different, a Remove button per row. Remove shows a confirmation panel with Cancel and Remove. Add-or-update card: name and URL fields, Add remote and Update URL buttons, error line. Footer Done. Opened from branches.rs:2086, app_menu.rs:834, toolbar/actions.rs:118.
- Tags dialog (admin.rs:3007-3288): title, repository line, push-remote chip row, tag list (54 px per row, max 45 percent of viewport clamped 160-360 px), per-row Push and Delete, footer Close. Opened from app_menu.rs:827, branches.rs:2883, cherry_pick.rs:332, toolbar/actions.rs:113.
- File inspect dialog (admin.rs:1552-2613): header with file icon, file name, short revision pill, path, close X. Control bar with Blame and File history tabs (count labels), filter field 270 px wide, filter badge, Clear highlight. Body height 66 percent of viewport clamped 300-640 px. Blame view: 26 px header; columns Commit 74 px, Author 96 px, Date 84 px, line number, code; age heat bar 3 px. History view: 40 px rows with avatar, subject, short hash link, author, time, and three buttons (Compare with local, Open version, Locate file). Footer shows selected commit with Copy hash and Locate, or a hint. Opened from history.rs:3356, change_menu.rs:812, file_viewer.rs:1713, 2731, 2978. Closes via X or Close.
- Compare revisions dialog (admin.rs:2615-2979): title with from and to pills, full-file button, body height 56 percent clamped 220-480 px, left file list 240 px wide, right diff or image preview. Opened from history.rs:1722, cherry_pick.rs:380, 522, branches.rs and worktrees.rs (labeled variants).
- Settings dialog (admin.rs:4725-5074): left rail 199 px wide with app mark (61 px tall header), filter, seven sections, version and About. Right pane 64 px header, scrolling body, 54 px footer with status and Done. Opened from ui.rs:3507, app_menu.rs:483, toolbar/actions.rs:236. Code and diff opens with the section preselected (admin.rs:3301-3308).
- Git path dialog (admin.rs:3546-3802): title (global or repo name), path, folder and file buttons, probe banner (probing, version line and executable path, or error), reset, Cancel and Save. Opened from admin.rs:6278, 6348, 6406, overlay.rs:1853.
- Proxy dialog (admin.rs:4220-4600): title, mode segmented control, inheritance banner, probe banner, custom URL and bypass fields, notes (local Git proxy, SSH-only remotes, WSL NAT mode), Test, reset, Cancel and Save. Opened from app_menu.rs:844, toolbar/actions.rs:127, 131, overlay.rs:1881, admin.rs:6533, 6581, 7321.
- Update dialog (updater_ui.rs:395-898): header with title and current version pill. Body by state as in features 03-089 to 03-094. Opened from status bar pill, menu, command palette and Settings.
- Status bar update pill (updater_ui.rs:902-1022): 20 px tall rounded pill, icon with dot, optional label and a 34 by 4 px progress bar. Tone colours: Checking brand, Available warning dot, Downloading brand, Ready success, Error danger.
- Shared small components used here (defined elsewhere, `components.rs` and `overlay.rs`): `text_button`, `command_button`, `danger_button`, `icon_button`, `icon_text_button`, `pill`, `elide`, `empty`, `tooltip`, `review_detail`, `dialog_heading`, `review_buttons`, `open_confirmation`, `close_overlay`. Their code is outside this slice.

Open and close rules seen in these files: dialogs open through `open_confirmation` (admin.rs:548, 711, 746, 1469, 1504, 2988, 3298, 3434, 4073; updater_ui.rs:124). Close through `close_overlay`. Escape is handled by the overlay code (outside this slice) and first clears a pending remote removal (`cancel_admin_removal`, admin.rs:1128-1137; caller ui.rs:4008).

## 5. Child processes and network

All Git work in these files goes through `githalo` library functions. These files spawn no `git` process directly. The threads below are plain OS threads, one per request, not a pool. None shows a timeout or output cap in these files.

| Where | What | Arguments and inputs | Timeout / cap | Cancel | Untrusted input guard |
|---|---|---|---|---|---|
| admin.rs:3316-3321 | Thread `githalo-git-probe`, `probe_git_executable(raw)` | Global Git path from settings (`self.git_path`) | Not in this file | None (result dropped by seq, admin.rs:3327) | None here |
| admin.rs:3481-3487 | Thread `githalo-git-dialog-probe`, `probe_git_executable_for_repo(repo_root, raw)` | Text typed in the Git path dialog and the repo root | Not in this file. Debounce 250 ms (admin.rs:3431) | Result dropped if seq changed (admin.rs:3492-3502) | None here |
| admin.rs:4091-4096 | Thread `githalo-proxy-inspect`, `inspect_repo_proxy(root)` | Repo root | Not in this file | Result dropped if dialog replaced (admin.rs:4102) | None here |
| admin.rs:4187-4198 | Thread `githalo-proxy-probe`, `probe_proxy_connectivity_cancellable(policy, repo_root, sample_http_remote, cancel)` | Proxy URL (validated by `validate_proxy_url`, admin.rs:4149), no-proxy list (`validate_no_proxy`, admin.rs:4154), sample remote name | Not in this file | Shared AtomicBool set on dialog change or drop (admin.rs:4119-4126, 4146-4150 via `cancel_probe`, admin.rs:146-150) | Proxy URL validated; credentials not logged here |
| admin.rs:3366-3368, 3944-3946 | Background executor, `compile_settings` and `compile_proxy_settings` | In-memory settings | n/a | Generation check (admin.rs:3372, 3952) | n/a |
| admin.rs:3365 | `save_preferences()` on the UI thread before the background compile | Preferences file | n/a | n/a | n/a |
| updater_ui.rs:141-149 | Thread `githalo-update-check`, `check_latest_release(current version)` | Compiled-in app version; network request to the release feed (URL inside `githalo::updater`) | Not in this file | None; a manual check is replaced only by generation, not cancelled | Response parsed in `githalo::updater`, not in this file |
| updater_ui.rs:225-237 | Thread `githalo-update-download`, `download_and_prepare_update(release, cancel, progress)` | `ReleaseInfo` from the release feed (`asset_url`, `sha256_url`, `asset_size`); cancel flag | Not in this file | Cancel flag (updater_ui.rs:291-302); checked by the library | Checksum and signature stages named in `DownloadStage` (updater_ui.rs:1055-1057); verification happens in `githalo::updater` |
| updater_ui.rs:323-326 | Background executor, `apply_prepared_update_and_relaunch(prepared)` | Staged package path and install target from the download | n/a | None | Runs the platform install step in the library |
| updater_ui.rs:331 | `cx.quit()` after `RestartNow` | n/a | n/a | n/a | n/a |
| updater_ui.rs:591, 862 | `cx.open_url(url)` | `release.html_url` from the release feed, or `RELEASES_PAGE_URL` fallback | n/a | n/a | No scheme or host check in this file (see section 7) |
| admin.rs:618-660, 662-693, 3507-3544, 6016-6047 (no network) | Native folder and file pickers via `cx.prompt_for_paths` | Directories or files, single selection | n/a | Guarded by `path_prompt_open` (admin.rs:619, 663, 3508, 6017) | n/a |

Network and process summary: the only network calls in this slice are the release check and the release download (through the library), the proxy connectivity probe, and the URL opening.

## 6. State, threads, caches and files on disk

State owned by `DesktopView` and used here (fields are declared in `ui.rs`, outside this slice; this list is from their use in these files):
- `overlay: Option<Overlay>` holds the open dialog. Owner: `DesktopView`. Replaced on each open.
- `workspace.repo_ops` (`remotes`, `tags`, `remotes_loading`, `tags_loading`, `file_inspect`, `file_inspect_loading`, `compare`, `compare_loading`, `compare_diff_loading`, `admin_busy`, `pending_cloned_proxy_save`). Owner: workspace state; written by repo-op results.
- `default_clone_dir` (String), `git_path` (String), `repo_git_paths` (map: repo root to path), `git_probe_cache`, `git_probing`, `git_probe_seq`, `git_settings_generation`. Owner: `DesktopView`, persisted by `save_preferences`.
- `proxy_mode`, `proxy_url`, `proxy_no_proxy`, `proxy_apply_to_updates`, `repo_proxies` (map), `repo_proxy_roots` (derived list of keys, set at admin.rs:3925), `proxy_settings_applying`, `proxy_settings_generation`, `proxy_inspect_seq`, `repo_proxy_scroll` (scroll handle). Owner: `DesktopView`.
- `app_update: AppUpdateState`, `last_update_check_epoch`, `skipped_update_version`, `auto_check_updates`, `auto_update_generation`. Owner: `DesktopView`. Saved with preferences.
- `monospace_fonts_cache`, `fonts_loading`, `code_font_family`, `code_font_size`, `code_line_height`, `code_tab_size`, `diff_*`, `editor_*`, `theme_pref`, `language_pref`, `ui_scale`, `settings_section`, `settings_filter`, `shortcut_filter`, `auto_fetch_*`, `commit_time_format`, `commit_details_position`, `show_commit_details`, `prioritize_changed_children`, `remember_sidebar_width`, `repo_tabs.reduce_motion`, `default_pull_strategy`, `path_prompt_open`. Owner: `DesktopView`.

Per-dialog state (owned by the dialog struct inside `Overlay::Dialog`):
- `FileInspectDialog.cache: Rc<RefCell<Option<Rc<FileInspectViewCache>>>>` (admin.rs:419). Holds the prepared blame rows, the commit map, syntax spans, and the filter result. Invalidated when the data `Weak` changes or the light/dark theme changes (admin.rs:1567-1575). The cache is filled by a background job (admin.rs:1590-1592) and the job's result is dropped if the slot changed (admin.rs:1601-1606).
- `CompareRevisionsDialog.diff_cache: Rc<RefCell<CompareDiffLinesCache>>` (admin.rs:480, 464-469). Caches the classified lines per diff by `Weak` identity.
- `FileInspectFilterCache` (admin.rs:172-178): last query, matching indices, jumped line.
- `ProxyConfigDialog.probe_cancel: Option<Arc<AtomicBool>>` (admin.rs:131). Set on test start, cleared on result or cancel.

Caps and limits seen in this slice:
- Blame and diff display line: 4096 bytes, then " …" (admin.rs:190, 192-217).
- Diff classified on the UI thread up to 96 KiB, then in the background (admin.rs:2788).
- Startup auto-check delay 4 s (updater_ui.rs:67). Recurring interval is `AUTO_CHECK_INTERVAL_SECS`, described as one hour in the comment at updater_ui.rs:55; the value itself is in `githalo::updater` (unverified).
- Git path probe debounce 250 ms (admin.rs:3431).
- Proxy override list shows at most 5 rows of 54 px (admin.rs:6608, PROXY_OVERRIDE_ROW_HEIGHT at admin.rs:7231).
- Font list at most 4 rows of 28 px (preferences.rs:582).
- Release notes box max 210 px (updater_ui.rs:598).
- Tags list max 360 px (admin.rs:3110). Remotes list max 220 px (admin.rs:1204).

Files on disk: this slice reads and writes none directly. Preferences persist through `save_preferences` (defined at ui.rs:1084, outside this slice). Clone and init write to the chosen directories through the library (outside this slice). Update package files go to a location chosen in `githalo::updater` (unclear).

## 7. Suspicions (unverified, from reading these files)

Each item is unverified until checked against the library code or a run.

- S1 admin.rs:3941-3950. `proxy_settings_applying` is set true, then `apply_proxy_settings_in_background` returns early when `build.await` is false without clearing it. If that happens, the Settings footer and the proxy Test button can stay in the applying state. Depends on `ProxySettingsUpdate::apply` returning false for a stale update; check `githalo::proxy`.
- S2 admin.rs:443 (and 447). The diff line classifier treats any line starting with `---` as meta. A removed line whose text begins with `--` (for example an SQL or Lua comment) starts with `---` in the diff and is shown as meta, not as removed. Same for `+++` and added lines. Likely a real display bug.
- S3 admin.rs:2788-2789. Diffs up to 96 KiB are split into lines on the UI thread during render, on first display of each diff. Repeated for each new diff.
- S4 admin.rs:338-407 (`ensure_filter`). Every query change re-filters all blame rows and history rows on the UI thread, with a `to_lowercase()` allocation per row (admin.rs:377-380). No debounce. Slow for large files.
- S5 admin.rs:1848-1922 and 1800-1839. Per visible blame row, each frame builds tooltip text (`tr_format!`), `StyledText` highlight vectors and `format!` strings. Allocation per frame.
- S6 admin.rs:2085. `chrono::Local::now()` is called on every render of the history list.
- S7 admin.rs:2394-2399. When the selected commit is not in the summary cache, the footer searches the whole history for it on every render.
- S8 admin.rs:3317-3321, 3431, 3482-3487, 4092-4096, 4189-4198. Each probe starts a new OS thread. The 250 ms debounced Git path probe starts a new process per pause, and earlier probes keep running after a newer one starts (the seq check at admin.rs:3469-3478 runs only before the probe, not after). Wasted work; no cancellation for Git probes.
- S9 admin.rs:3311-3335. `refresh_global_git_probe` runs on every Settings open on General and on every section switch to General when no result is cached. No in-flight dedup beyond the seq counter.
- S10 admin.rs:3365. `save_preferences()` is called on the UI thread before the background settings compile (admin.rs:3366-3368). If saving does synchronous disk writes, this blocks the UI. Check `ui.rs:1084-1100`.
- S11 admin.rs:1002-1048 and 1003-1046. The clone URL and branch are trimmed and passed on with no check that they do not start with `-`. If the library passes them to `git clone` without `--`, a value such as `--upload-pack=...` could be read as an option (argument injection). Check `RepoOpAction::CloneRepository` in `githalo::repo_admin`.
- S12 admin.rs:1362-1385. Remote name and URL are checked only for emptiness. A name starting with `-` could be read as an option by `git remote add`. Check `githalo::repo_admin`.
- S13 admin.rs:1010-1044 and 1112-1123. Destination and init directory are turned into `PathBuf` with no check beyond non-empty. Check the library for path rules.
- S14 admin.rs:3847-3866 and 3482-3487. A path typed by the user is stored and then executed as the Git binary (after a probe that also runs it). Trust boundary is the user's own settings. Check that per-repository entries (`repo_git_paths`, keyed by repo root) cannot be written from repository content.
- S15 admin.rs:3918-3919, 4656-4658, 4710. Proxy URLs with credentials are stored in plain text in preferences (the UI warns at admin.rs:4487). Repo rules use `rule.display_value()` in notices (admin.rs:3918, 4656); that is only safe if `display_value` redacts credentials (not verified here). Global notices use `redact_proxy_url`.
- S16 updater_ui.rs:591 and 862. `cx.open_url` opens `release.html_url` from the release feed, or a fallback, with no scheme or host check in this file. Check that `githalo::updater` only accepts https GitHub URLs.
- S17 updater_ui.rs:228-237. The download takes `asset_url` and `sha256_url` from the release feed. When `sha256_url` is None (see the test sample at updater_ui.rs:1158), the checksum step may be skipped. Check `githalo::updater` for whether a missing checksum is refused, and whether the signature stage always runs.
- S18 updater_ui.rs:143-149 and 225-237. `.ok()` on `Builder::spawn`. If the thread cannot start, the closure is dropped, the channel closes, and the check returns at updater_ui.rs:152-154 with the state still `Checking`. The download stays `Downloading` (the loop at updater_ui.rs:240 just ends). No recovery path in this file.
- S19 updater_ui.rs:56-101. Each call to `restart_auto_update_loop` starts a new loop. Old loops exit only on their next wake (up to one interval later) because they check the generation only after sleeping. Brief overlap, not a correctness bug.
- S20 updater_ui.rs:136-197. `save_preferences()` runs on every check result (admin callers too), so a check writes the preferences file each time. Minor.
- S21 admin.rs:840, 1053, 3669, 4339. Four dialogs (clone, init, Git path, proxy) reuse `key_context("GroupNameDialog")`. Keybindings meant for the group-name dialog could also fire here. Unverified.
- S22 admin.rs:7112-7174 (`settings_toggle_row`), updater_ui.rs:902-1022 (status pill), admin.rs:4900-4905 and 4930-4932. Rows and pills use `on_click` and `tab_index`, but no key handler is visible here. Keyboard activation (Enter or Space) may not work on them. Check the component layer.
- S23 admin.rs:6870-6896. The shortcuts reference is a hand-written list. It can drift from the real keymap. Check where bindings are defined.
- S24 admin.rs:6181-6203. Rows come from iterating `self.repo_git_paths`. Display order depends on the map type (not shown here).
- S25 preferences.rs:144-207. `SettingsSection::matches` calls many `tr!` lookups for every section on every render. Minor.
- S26 preferences.rs:230-300 and 440. `auto_fetch_scope_count()` and `workspace.repos.len()` are computed on every render of the Settings General pane. Cost depends on the workspace code.
- S27 preferences.rs:13-93. The canvas repaints two palettes per tile on each frame. Minor.
- S28 preferences.rs:564. Each visible font row renders its name in that font. Minor cost per frame.
- S29 admin.rs:4449. A hard-coded scheme hint is not localised. Cosmetic.
- S30 updater_ui.rs:1055-1057. Progress ratios per stage are fixed constants that do not reflect real work. Cosmetic.
- S31 admin.rs:6256-6266. The "Reset settings" action for the global Git path clears the path and applies it at once, with no confirmation. Low risk, and it can be undone by setting the path again.

## 8. Unclear

- U1 `settings_toggle_row` sets `with_top_divider` (admin.rs:7118). Confirmed now, but the callers pass `true` or `false` without a visible rule; check the intent per row. Not a bug.
- U2 Timeouts and output caps for `probe_git_executable`, `probe_git_executable_for_repo`, `inspect_repo_proxy`, `probe_proxy_connectivity_cancellable`, `check_latest_release`, `download_and_prepare_update` (all in `githalo`, not in this slice).
- U3 `AUTO_CHECK_INTERVAL_SECS` value and `should_auto_check` cooldown (in `githalo::updater`).
- U4 `ProxySettingsUpdate::apply` and `begin_settings_update` semantics (admin.rs:3927, 3946, 3948): what a `false` return means and when it occurs.
- U5 `EffectiveProxySource` variants and `EffectiveProxy::short_label` (admin.rs:7233-7251): the exact precedence is in `githalo::proxy`.
- U6 `RepoProxyRule::display_value` (admin.rs:3918, 4656): does it redact credentials?
- U7 `RepoOpAction` handling and `dispatch_repo_op` (admin.rs:757, 1047, 1125, 1386, 2998): where the work runs and how `admin_busy` is set and cleared.
- U8 `open_confirmation`, `close_overlay`, `overlay_focus`, `review_buttons`, `command_button`, `text_button`, `danger_button`, `icon_button`, `pill`, `elide`, `empty`, `tooltip`, `review_detail`, `dialog_heading`: defined in `ui/components.rs`, `ui/overlay.rs` or `ui.rs` (outside this slice).
- U9 `TextField` API: `is_composing`, `text`, `set_text`, `reset`, `clear` (IME state and events) (outside this slice).
- U10 `suppress_activation_reload(Duration)`: what it suppresses (outside this slice). Used around each folder picker (admin.rs:623, 634, 667, 678, 3512, 3530, 6020, 6032).
- U11 `githalo::repo_admin::build_default_clone_destination` and `resolve_picked_clone_destination` (admin.rs:607, 646): the naming rule for a clone folder from a URL.
- U12 `githalo::platform::repository_path_input` and `display_path` (admin.rs:1003, 1112, 2888): path normalisation rules.
- U13 `githalo::image_diff::Request::between` (admin.rs:2766): when it returns `Some`, and whether it reads large blobs on the UI thread.
- U14 `githalo::syntax::highlight_code_lines_for_theme` (admin.rs:1628): runs on the background executor (admin.rs:1625); confirm.
- U15 `ui.rs` items used here but defined elsewhere: `open_commit_file_diff_tab`, `locate_file_commit`, `open_repo_version_tab`, `open_local_compare_tab`, `open_compare_revisions_fullscreen_tab` (change_menu.rs:1269, 1554), `enter_fullscreen_diff`, `open_delete_tag_dialog` (repo_ops.rs:1886), `image_preview`, `font` helpers, `ensure_monospace_fonts_cached` (ui.rs:1384), `apply_auto_fetch_settings` (ui.rs:1319), `toggle_focus_fetch` (ui.rs:1210), `set_theme` (ui.rs:2349), `set_language` (ui.rs:2416), `set_code_font_family` (ui.rs:1436), `reset_code_typography` (ui.rs:1459), `request_restart_update` (ui.rs:2742).
- U16 `githalo::wsl::is_wsl_path`, `parse_wsl_path` (admin.rs:3421, 3554, 4229): WSL detection rules.
- U17 `Icon` variants and `theme()` palette fields: defined in other modules.
- U18 `RELEASES_PAGE_URL` value (updater_ui.rs:831): the fallback target for the manual download button.
- U19 Which key or menu commands open these dialogs is partly visible in app_menu.rs and toolbar/actions.rs. The full keymap is outside this slice.
- U20 `repo_git_paths` and `repo_proxies` map types (admin.rs:3339, 3880): HashMap or BTreeMap decides row order.

## 9. Coverage

| File | Lines | Last line read | Status |
|---|---|---|---|
| client/src/ui/admin.rs | 7371 | 7371 (read in chunks 1-900, 900-1800, 1800-2700, 2700-3600, 3600-4500, 4500-5400, 5400-6300, 6300-7371) | Fully read |
| client/src/ui/admin/preferences.rs | 601 | 601 | Fully read |
| client/src/ui/updater_ui.rs | 1289 | 1289 (read in chunks 1-650, 650-1289) | Fully read |

Caller greps run over `client/src` (results above). All manifest files ticked. Feature count in this survey: 100 (03-001 to 03-100).

Final list of files not fully read: none.



## 3. Features (03-001 to 03-040)

- [ ] 03-001 Open the clone dialog; destination is auto-filled from the default clone directory (admin.rs:491-516, 591-616)
- [ ] 03-002 Typing a URL rewrites the destination automatically until the user edits or browses the destination (admin.rs:568-616)
- [ ] 03-003 Clearing the destination field returns it to auto mode (admin.rs:568-589)
- [ ] 03-004 Browse for a clone destination with a native folder picker; the picked path is resolved against the URL (admin.rs:618-660)
- [ ] 03-005 Clone dialog shows a tip to set a default repository directory when none is set (admin.rs:817-826)
- [ ] 03-006 Clone dialog choose proxy mode: Inherit, Direct or Custom (admin.rs:868-937)
- [ ] 03-007 Inherit proxy shows a live summary of the proxy source for the destination (admin.rs:869-907)
- [ ] 03-008 Custom proxy URL is validated before clone; error shown in the dialog (admin.rs:1015-1032)
- [ ] 03-009 Checkbox to save the chosen proxy for this repository after clone (admin.rs:948-981, 1017, 1044)
- [ ] 03-010 Optional branch for clone; empty means default (admin.rs:1004, 1036)
- [ ] 03-011 Clone is refused with a message when URL or destination is empty (admin.rs:1005-1014)
- [ ] 03-012 Clone and init are blocked while an admin operation is busy (admin.rs:766, 985, 1051, 1103)
- [ ] 03-013 Enter in the clone dialog submits it (admin.rs:845)
- [ ] 03-014 Clone dialog closes before the clone starts (admin.rs:1046-1047)
- [ ] 03-015 Init dialog: directory with a browse button, branch defaults to main (admin.rs:695-710, 1058-1080)
- [ ] 03-016 Init refuses an empty directory (admin.rs:1114-1118)
- [ ] 03-017 Enter in the init dialog submits it (admin.rs:1057)
- [ ] 03-018 Remotes dialog loads the remote list when opened (admin.rs:757)
- [ ] 03-019 Remotes list shows each remote name, fetch URL and a push URL line when the push URL differs (admin.rs:1209-1246)
- [ ] 03-020 Remove remote asks for confirmation and shows name and URL first (admin.rs:1153-1199)
- [ ] 03-021 Remove is disabled when the repository is not writable or the remote is no longer listed (admin.rs:1155, 1249)
- [ ] 03-022 Add remote and update URL buttons, both need writable repository (admin.rs:1314-1338, 1351-1387)
- [ ] 03-023 Remotes list states: empty, loading, cannot load (admin.rs:1266-1270)
- [ ] 03-024 Remotes dialog only acts on the active worktree (admin.rs:1146, 1355-1361)
- [ ] 03-025 Add or update remote refuses empty name or URL (admin.rs:1367-1371)
- [ ] 03-026 Open file inspect (blame and history) for a file at a revision (admin.rs:1399-1445)
- [ ] 03-027 File inspect tab switch between Blame and File history (admin.rs:2527-2555)
- [ ] 03-028 Blame row click selects a commit; click again clears it (admin.rs:1943-1960)
- [ ] 03-029 Blame short hash click opens the commit; Ctrl or Cmd-click forces the diff tab (admin.rs:1896-1912)
- [ ] 03-030 Blame and history filter: text matches author, hash, date, line or subject; `:N` jumps to a line (admin.rs:338-407)
- [ ] 03-031 Filter badge shows visible and total counts (admin.rs:2372-2382)
- [ ] 03-032 Blame rows show an age heat bar, five buckets from newest to oldest (admin.rs:192-217, 298-299, 1781, 1961-1968)
- [ ] 03-033 Blame tooltip on hash shows summary, author, date and line count (admin.rs:1848-1862)
- [ ] 03-034 Syntax highlighting of blame code is computed on a background thread and applied when ready (admin.rs:1593-1638)
- [ ] 03-035 History row: Compare with local, Open version, Locate file buttons (admin.rs:2236-2305)
- [ ] 03-036 History row click selects the commit (admin.rs:2146-2156)
- [ ] 03-037 Selected commit footer: copy hash (shows a notice), Locate (admin.rs:2409-2458)
- [ ] 03-038 Clear highlight button when a commit is selected (admin.rs:2572-2590)
- [ ] 03-039 Loading and error states for blame and history (admin.rs:1662-1686, 2331-2348)
- [ ] 03-040 Compare revisions dialog, with a working-tree variant (admin.rs:1447-1523)

### 2.1a `admin.rs` continued (L2615-3600)

- `compare_revisions_dialog` (L2615-2979): left file list (240 px wide, one row per changed file with status letter colour: A success, D error, R/C warning, others link colour, L2648-2746). Right pane shows an image preview when `image_diff::Request::between` matches (L2759-2775), else the unified diff. Diffs up to 96 KiB are classified on the UI thread (L2788-2789); larger diffs go to the background executor (L2790-2810). Full-file button (L2924-2969): working-tree variant opens a local compare tab and enters fullscreen diff; revision variant opens a compare-revisions fullscreen tab.
- `open_tags_dialog` (L2981-3005): dispatches `LoadTags` and `LoadRemotes`.
- `tags_dialog` (L3007-3288): remote selector (default is `origin`, else the first remote, L3029-3040), a per-tag row with name pill, short OID and subject, Push button (needs writable repo and a selected remote) and Delete button (opens `open_delete_tag_dialog`, L3240). List height is 54 px per row, capped at 45% of viewport and clamped 160-360 px (L3109-3110). Empty state text when no tags (L3261-3265).
- `open_settings_dialog` (L3290-3299): clears the settings and shortcut filters, refreshes the global Git probe on General, loads monospace fonts on Code and diff.
- `open_code_diff_settings_dialog` (L3301-3308).
- `refresh_global_git_probe` (L3311-3335): spawns an OS thread named `githalo-git-probe` (L3317) running `probe_git_executable`, result sent over an async channel. Sequence number guards stale results (L3327).
- `lookup_repo_git_override` (L3337-3345), `remove_repo_git_override_keys` (L3347-3356).
- `apply_and_save_git_paths` (L3358-3384): builds `GitBinarySettings`, calls `save_preferences()` synchronously (L3365), compiles settings on the background executor (L3366-3368), applies routing, re-probes Git, sets a notice and dispatches `Action::Reload`. Generation counter drops stale builds (L3372).
- `remove_repo_git_override` (L3386-3393), `clear_global_git_path` (L3395-3403).
- `open_git_path_dialog` (L3405-3449): input placeholder differs for WSL repo, Windows and other OS (L3419-3428). Each keystroke schedules a probe after 250 ms (L3431).
- `schedule_git_path_dialog_probe` (L3451-3505): debounce via timer, checks the dialog is still current (sequence and input id, L3469-3478), spawns an OS thread `githalo-git-dialog-probe` (L3482) running `probe_git_executable_for_repo`. Result stored only if sequence still matches (L3492-3502).
- `browse_git_path` (L3507-3544): native file or directory picker (L3513-3524); guarded by `path_prompt_open`.
- `git_path_config_dialog` (L3546-, read to L3600): title and subtitle depend on global or per-repo scope; inheritance hint with WSL distro and parent override cases (L3569-3593).

### 2.1b `admin.rs` continued (L3600-4499)

- `git_path_config_dialog` render (L3546-3802): probe banner (probing, success with version line and executable path, or error, L3595-3660); "Folder" and "File" browse buttons (L3711-3739); path input; reset button when an override exists (L3757-3776, label depends on scope and WSL); Cancel (returns to Settings if opened from there, L3784-3790) and Save (L3794-3798). Enter submits (L3673-3677).
- `reset_git_path_dialog` (L3804-3819): removes the repo override or clears the global path.
- `submit_git_path_config` (L3821-3873): if input is non-empty it requires a finished, successful probe (L3832-3844). Then it writes either `repo_git_paths` keyed by repo root or `git_path` (L3847-3866), applies and saves, and closes or returns to Settings.
- `lookup_repo_proxy_override` (L3875-3889) calls `effective_proxy_for` (L3883). `remove_repo_proxy_override_keys` (L3891-3900). `current_proxy_settings` (L3902-3910).
- `sync_cloned_proxy_override` (L3912-3922): saves a per-repo proxy rule that was chosen at clone time.
- `apply_and_save_proxy_settings` (L3924-3932): sets `repo_proxy_roots`, then saves preferences with a completion channel, then applies in background.
- `apply_proxy_settings_in_background` (L3934-3984): sets `proxy_settings_applying` (L3941), compiles on background executor (L3944-3946), waits for the save result (L3965-3968) and sets a notice that says "applied, saving failed" on error (L3973-3976). Stale results are dropped by generation (L3952, L3970).
- `remove_repo_proxy_override` (L3986-3993), `clear_global_proxy` (L3995-4008), `toggle_proxy_apply_to_updates` (L4010-4018).
- `open_proxy_dialog` (L4020-4117): initial mode from repo rule or global mode (L4027-4046). For repo scope it spawns OS thread `githalo-proxy-inspect` running `inspect_repo_proxy` (L4091-4096), result kept only if the sequence matches (L4102).
- `invalidate_proxy_dialog_probe` (L4119-4126): cancels a running probe and clears results on each text change.
- `test_proxy_dialog_connectivity` (L4128-4218): builds an `EffectiveProxyPolicy` (Default uses `inherited_proxy_for`, Direct, or Custom after `validate_proxy_url`, with `validate_no_proxy` for global scope only, L4143-4172). Spawns OS thread `githalo-proxy-probe` (L4189-4198) with a shared cancel flag. Result accepted only if the same cancel Arc is still active (L4207-4209).
- `proxy_config_dialog` render (L4220-, read to L4499): mode segmented control (repo: Inherit, Direct, Custom; global: System default, Direct, Custom, L4257-4269). Inheritance summary (L4245-4255, calls `inherited_proxy_for` during render). Probe banner (L4299-4330). Custom mode shows URL input with a hint line (L4449, not localised), a no-proxy input for global scope only (L4454-4481), a plain-text credentials warning when the URL has credentials (L4482-4489), a local Git HTTP proxy note and an SSH-only note (L4491-4500).

### 2.1c `admin.rs` continued (L4500-5399)

- `proxy_config_dialog` footer (L4537-4599): Test button (enabled when not probing, not inspecting, and not applying in Default mode, L4538-4539), label changes to "Test git remote" when a sample HTTP remote exists, else "Test proxy port". Reset button when an override exists (L4560-4575; "Restore inheritance" for repo, "Use system" for global). Cancel (returns to Settings if opened from there) and Save.
- `reset_proxy_dialog` (L4602-4617): removes the repo rule or clears global proxy, then closes or returns to Settings.
- `submit_proxy_config` (L4619-4723): repo scope maps mode to a rule (Default clears, Direct, Custom after `validate_proxy_url`, L4633-4661). Global scope validates the URL and the no-proxy list (L4664-4698) and sets `proxy_mode`, `proxy_url`, `proxy_no_proxy`. The success notice for a Custom global proxy goes through `redact_proxy_url` (L4710-4711). Then `apply_and_save_proxy_settings` (L4717).
- `settings_dialog` (L4725-5074): left rail 199 px wide with app mark, title, filter input, seven section tabs (Appearance, Code and diff, Git, Network proxy, Workspace, Updates, Shortcuts, L4729-4761), version label from `CARGO_PKG_VERSION` and an About button that opens `Dialog::About` (L4916-4932). Right pane 64 px header with title and subtitle, scrollable body, and a 54 px footer (L5012-5054) that shows "applying proxy settings" or "changes save automatically", plus a Done button. Enter in the filter selects the first visible section (L5056-5067). Sections whose label does not match the filter are hidden (L4794-4799).
- `settings_appearance_pane` (L5076-5239): UI scale row with minus, reset to 100 percent, and plus buttons; minus is enabled above 90 and plus below 130, in steps of 5 (L5143-5186). Display language row lists `LanguagePreference::ALL` as buttons (L5191-5213). Theme choices row at L5124. Link to the Code and diff section (L5216-5238).
- `settings_code_diff_pane` (L5241-, read to L5399): live preview box built from fixed sample code, with context, removed and added rows and whitespace markers. Line-height labels: Compact 1.45, Standard 1.60, Relaxed 1.75 (L5251-5255). Font summary falls back to "System mono" (L5256-5260). The "modified" flag compares font size, line height, font family and tab size with defaults (L5261-5264).

### 2.1d `admin.rs` continued (L5400-6299)

- `settings_code_diff_pane` continued (L5400-5907): "Reset" for typography (enabled only when modified, L5470-5482). Font size row with minus (enabled above `MIN_CODE_FONT_SIZE`), a "13px" reset button with tooltip (`DEFAULT_CODE_FONT_SIZE`), plus (below `MAX_CODE_FONT_SIZE`), L5549-5606. Preset chips 12, 14, 16, 18 px (L5426, L5620-5635). Line height chips (L5427-5431, L5669-5693). Tab size chips 2, 4, 8 spaces (L5432, L5725-5749). Font family row with `self.font_picker(cx)` (L5751-5795). Shortcut hint text "Option Cmd = / - / 0" on macOS and "Ctrl+Alt = / - / 0" elsewhere (L5434-5438).
- Diff viewer toggles (L5798-5843): side-by-side default (default off), ignore whitespace changes (flag passed as `true`), show whitespace characters (`true`). The meaning of the boolean argument of `settings_toggle_row` is not visible in this file (see section 8).
- Code editor defaults (L5844-5906): soft wrap (off), line numbers (on), Git gutter markers (on), inline Git blame (on). Each toggles through a `set_editor_default_*` method.
- `settings_general_pane` (L5909-6014): default pull strategy card with three rows, Fast-forward only (marked Recommended), Merge, Rebase (L5910-5914, L5927-6008). Clicking a row saves preferences immediately (L6002-6006). Then `auto_fetch_settings`, `settings_default_clone_dir_section` and `settings_git_paths_section`.
- `browse_default_clone_dir` (L6016-6047): native folder picker, guarded by `path_prompt_open`, saves preferences and sets a notice.
- `clear_default_clone_dir` (L6049-6056).
- `settings_default_clone_dir_section` (L6058-6146): shows the path, or "not set" text. Clear (only when set) and Choose folder buttons.
- `settings_git_paths_section` (L6148-, read to L6299): global Git executable row with a version chip (probing, version line, or unavailable, L6155-6178), a Reset button when a custom path is set (L6256-6269) and a Configure button that opens the Git path dialog for global scope (L6270-6281). Per-repository override rows are built from `repo_git_paths` (L6180-6203), matched to open workspace repos for the display name (L6181-6195).

### 2.1e `admin.rs` continued (L6300-7371, end of file)

- `git_path_config`-related list: per-repo override row with Edit and Remove (L6334-6369). Footer hint text differs by OS (L6373-6393). "Configure current repository" button when an active repo is selected (L6395-6414).
- `settings_proxy_pane` (L6425-6633): global card with a mode pill (System, Direct or Custom, L6427-6457). Custom shows the redacted URL and the bypass list (L6443-6448). Reset settings button when not System, Configure button (L6505-6536), and a toggle "Apply software updates" (L6539-6549). Repository overrides card (L6552-6611): Configure current repository button, then a `uniform_list` of overrides, height 54 px times min(count, 5) (L6594-6609).
- `settings_updates_pane` (L6635-6711): auto-check toggle (saves preferences, then `restart_auto_update_loop`, L6652-6657), current version line, and a Check now button that opens `open_update_dialog` (L6704).
- `settings_workspace_pane` (L6713-6850): layout choices (`layout_choices`), then the panels card: remember sidebar width (L6736-6748), prioritise changed children (calls `sidebar_order_changed`, L6756-6759), reduce motion (L6762-6773), commit time format relative or absolute (L6774-6798), commit details toggle (L6799-6814, calls `refresh_app_menus`), and commit details position Right or Bottom (L6815-6847, dimmed to 45 percent opacity when details are off).
- `settings_shortcuts_pane` (L6852-6968): filter input and two static reference lists, "Navigation and view" and "Git and branches". Keys are literal strings written in this file, not read from a keymap (L6870-6896). Filter matches the description or the joined key text (L6898-6906). Empty state "no matching actions" (L6958-6961).
- Helpers: `settings_section_label` (L6971-6978), `settings_card` (L6980-6989), `radio_dot` (L6991-7018), `toggle_switch` (L7020-7042), `keycap` (L7044-7061), `settings_choice_row` (L7063-7110), `settings_toggle_row` (L7112-7174; args: id, title, description, shortcut, checked, with_top_divider, on_click), `segmented_option_tab` (L7176-7207), `checkbox_mark` (L7209-7229), `PROXY_OVERRIDE_ROW_HEIGHT` = 54 (L7231), `proxy_source_summary` (L7233-7251), `proxy_override_row` (L7253-7343), `proxy_info_banner` (L7345-7371).

Correction to 2.1d: the sixth argument of `settings_toggle_row` is `with_top_divider` (L7118, L7133). It is not a default flag.

