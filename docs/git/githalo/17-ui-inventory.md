# 17 UI inventory: GitHalo screens, labels, states and docs (en-US)

Slice: 17-ui-inventory. Source: `C:/Users/v3dqn/Work/0901/githalo`. Status: all 21 manifest files read in full (see section 9). No code in this slice was run or built. Every claim below cites a file and line (or PNG name and on-screen position) that was read. Anything not provable from this slice is listed under section 8.

Purpose for the port: this is the screen, label and state spec that the Vivianne Git tab must reproduce. Each label is keyed by its Fluent message id, so a porter can look up the English text at the cited ftl line.

## 1. What this slice does

The slice is GitHalo's user-facing description, not runnable code. It has four parts:

- Product docs: `README.md` (437 lines) and `client/README.md` (75 lines). They list features, install paths, shortcuts, env vars, data paths and performance numbers.
- Interaction spec: `docs/interaction-performance.md` (English) and its Chinese twin. It defines what a view must show while a read is pending, failed or empty.
- Screenshots: 15 PNGs in `docs/screenshots/` (14 English dark-theme captures and one Chinese fullscreen diff). They show the real layout of the window, dialogs and states.
- Labels: `client/locales/en-US.ftl`, the English catalogue. It holds 3,457 message ids over 3,794 lines and is the only source of visible English text. Its loader is `client/build/locales.rs` (section 2).

```mermaid
flowchart TD
  DOCS["README.md and client/README.md"] --> FEAT[Feature checklist]
  PERF["docs/interaction-performance.md"] --> STATES[Loading, empty and error states]
  SHOTS["15 PNG screenshots"] --> SCREENS[Window layout and dialogs]
  FTL["client/locales/en-US.ftl, 3457 ids"] --> LABELS[Menu, dialog and state labels]
  FEAT --> SCREENS
  STATES --> SCREENS
  LABELS --> SCREENS
  SCREENS --> CHROME["Window chrome: repo sidebar, repo tabs, top toolbar, status bar"]
  SCREENS --> VIEWS["Views: Files, History, Commit, Worktree, Stash"]
  SCREENS --> DIALOGS["Dialogs, menus and confirmations"]
  SCREENS --> PREFS["Preferences window"]
```

## 2. Files

### 2.1 README.md
- Path: `C:/Users/v3dqn/Work/0901/githalo/README.md` (437 lines).
- Purpose: product page. Covers the feature pitch, the comparison table, core highlights, screenshot gallery, performance numbers, keyboard shortcuts, install steps, env vars and data paths, platform status and license.
- Section map: header and badges 1-38; "Why GitHalo" 54-97; "Core Highlights" 101-170; "Visual Walkthrough" 174-229; "Performance" 233-267; "Keyboard Shortcuts" 271-286; "Installation & Quick Start" 290-390 (env vars 374-385; data paths 387-390); "Platform Support" 394-402; "Contributing" 411-420; "Acknowledgments" 424-431; "License" 433-437.
- Types and functions: none (Markdown).
- Who calls it: no code reads it. It links to `CONTRIBUTING.md`, `NOTICE`, `LICENSE`, `PRIVACY.md`, `README_ZH.md` and `docs/design/githalo-logo.svg` (all present in the repo; their content is outside this slice).

### 2.2 client/README.md
- Path: `C:/Users/v3dqn/Work/0901/githalo/client/README.md` (75 lines). Written in Chinese.
- Purpose: developer and user notes for the Rust + GPUI crate. Covers start-up (line 7), repositories and tags (9-14), history and cross-repo search (16-20), local data and language (22-24), staging and commit (26-32), worktrees (34-36), stash and shelf (38-46), local validation commands (48-65) and module entry points (67-75).
- Types and functions: none (Markdown).
- Who calls it: no code. Linked from the root README only by convention (`client/README.md:3` links the root docs).

### 2.3 client/locales/en-US.ftl
- Path: `C:/Users/v3dqn/Work/0901/githalo/client/locales/en-US.ftl` (3,794 lines, 3,457 message ids, no term definitions, no duplicate ids).
- Purpose: the English catalogue. Header (lines 1-2) says message ids and variable names must stay stable.
- Terms: `-primary` and `-primary-shift` are used (11 and 2 times) but are not defined in this file. They are built in code: `client/build/locales.rs:63-66` (`⌘` / `Ctrl+`, `⇧⌘` / `Ctrl+Shift+`).
- Types and functions: none. Message families and their line ranges (the appendix in section 10 has every id with its line):

| Family (ftl header) | Lines |
|---|---|
| Action (command list) | 4-44 |
| Branch | 46-172 |
| Change (diff tabs and patch actions) | 174-271 |
| Cherry-pick | 273-358 |
| Code (line-height labels) | 360-363 |
| Commit | 365-583 |
| Common (shared labels and errors) | 585-777 |
| Conflict | 779-851 |
| Dialog | 853-948 |
| Diff (apply and preview errors) | 950-983 |
| Editor | 985-1084 |
| File | 1087-1123 |
| Find | 1125-1127 |
| Git (path and fetch errors) | 1129-1184 |
| Group (group status) | 1186-1221 |
| History | 1223-1315 |
| Invalid, Language, List | 1317-1325 |
| Log (commit log and details) | 1327-1480 |
| Main | 1482-1483 |
| Markdown preview | 1485-1510 |
| Menu (native menu bar) | 1512-1610 |
| Merge | 1611-1634 |
| Operation (result messages) | 1636-1717 |
| Platform | 1719-1721 |
| Preference (fetch scope) | 1723-1744 |
| Proxy | 1746-1781 |
| Rebase | 1783-1847 |
| Recovery | 1849-1867 |
| Registry | 1869-1875 |
| Remote (pull, push, fetch) | 1877-1947 |
| Repo (worktree and clone errors) | 1949-2004 |
| Repository (merge, rollback, note) | 2006-2132 |
| Reset / Revert | 2134-2141 |
| Review (operation sheets) | 2143-2223 |
| Revision | 2225-2244 |
| Settings | 2246-2529 |
| Shelf | 2532-2623 |
| Sidebar (repos, sync, nested) | 2625-2788 (file-search keys at 2720-2731) |
| Staging | 2790-2850 |
| Stash | 2852-2982 |
| Sync (fetch results) | 2984-3015 |
| System, Time | 3017-3029 |
| Toolbar (repo switcher, palette) | 3031-3049 |
| Ui (nested dialogs, text field) | 3051-3076 |
| Ungrouped | 3079 |
| Update | 3081-3128 |
| Updater (download and signature errors) | 3130-3206 |
| Warning (separator) | 3208-3209 |
| Window | 3211-3305 |
| Working | 3307-3347 |
| Workspace | 3349-3404 |
| Worktree | 3406-3536 |
| Wsl | 3538-3546 |
| Image comparison | 3548-3571 |
| Cross-repo search (no header) | 3573-3610 |
| Nav (tab strip, no header) | 3612-3654 |
| Tag locations | 3656-3679 |
| Late additions (settings search, cross and review) | 3682-3705 |
| External file actions and workbooks | 3733-3754 |
| Project file tabs | 3756-3765 |
| Repository branch totals and review | 3767-3794 |

- Who calls it: `client/build/locales.rs:13` (`BASE = "en-US"`), `client/build/locales.rs:212` and `:320` (fail when the en-US catalogue is missing), `client/build/locales.rs:302` (reads every `.ftl` file). `client/tests/i18n.rs:143` enforces that user-facing text lives in `locales/*.ftl`. `client/tests/i18n.rs:229` builds a test catalogue map with `de-DE` and `en-US`.

### 2.4 client/src/git/fixtures/README.md
- Path: `C:/Users/v3dqn/Work/0901/githalo/client/src/git/fixtures/README.md` (19 lines).
- Purpose: documents `sync.bundle`, an offline Git fixture of 9 commits from Scap's public history (MIT). It names three refs: `base` (`e6283f19...`), `local` (`2723c89e...`) and `upstream` (`f79784940...`) (lines 5-9). It gives the clone recipe (lines 15-19) and says `base` and `upstream` differ in `src/main.rs` (line 11).
- Types and functions: none.
- Who calls it: about 10 integration tests in `client/tests/integration/*.rs` (for example `branch_ops.rs`, `git_sync.rs`, `stash_ops.rs`) reference `sync.bundle`. Root README line 60 and client README line 60 point here.

### 2.5 docs/interaction-performance.md
- Path: `C:/Users/v3dqn/Work/0901/githalo/docs/interaction-performance.md` (59 lines).
- Purpose: the interaction acceptance spec. Key rules: inspect three moments of a transition (before input, while pending, after result) (line 5). Table of what to show while waiting (lines 17-22). Show content early, prioritise the latest selection, keep previews separate from write authorisation (lines 26-28). Repo-tab flicker case (lines 30-36). README timing method (lines 38-48). Manual review steps (lines 50-57).
- Types and functions: none.
- Who calls it: root README link (`README.md:` performance section cites the same measurement method at client/README and docs), and `CONTRIBUTING.md` (outside slice).

### 2.6 docs/interaction-performance_ZH.md
- Path: `C:/Users/v3dqn/Work/0901/githalo/docs/interaction-performance_ZH.md` (59 lines). Chinese translation of 2.5, same section structure (lines 5-59). Not separately catalogued beyond this line.
- Who calls it: linked from `client/README.md:60`.

### 2.7 docs/screenshots/*.png (15 files in this slice)
Dimensions read from each PNG header (IHDR). Who references each one (README.md lines, grep):

| File | Size (px) | Referenced by |
|---|---|---|
| en-dashboard.png | 1450x952 | README.md:43 |
| en-branches.png | 1510x912 | README.md:185 (and twice more in the gallery) |
| en-code-settings.png | 1510x912 | README.md:225 |
| en-commit-diff.png | 1450x912 | README.md:191 |
| en-cross-search.png | 1450x952 | README.md:69, 113 |
| en-files-editor.png | 1450x912 | README.md:201 |
| en-fullscreen-diff.png | 1450x912 | README.md:195 |
| en-image-diff.png | 1450x912 | README.md:181 |
| en-located.png | 1450x952 | README.md:205 (three refs total) |
| en-nested-found.png | 370x290 | README.md:61 |
| en-nested-tree.png | 370x290 | README.md:62 |
| en-stash.png | 1450x912 | README.md:221 |
| en-worktree-sync.png | 1510x912 | README.md:215 |
| en-worktree.png | 1510x912 | README.md:211 |
| zh-fullscreen-diff.png | 1450x912 | README_ZH.md only (not in the English README) |

- Types and functions: none. Image decode is not part of this slice.

## 3. Features checklist

IDs are 17-NNN. Each line is one user-visible behaviour, with its source (README, client README, interaction spec, or ftl id with its line).

### 3.1 Repositories, discovery and the sidebar
- [ ] 17-001 Add a local repository with `⌘O` / `Ctrl+O` (README.md:275, 292). Ftl: `menu-add-local-repository` line 1514, `common-add-local-repository-action` line 592.
- [ ] 17-002 Drag a parent folder into the app; it scans in the background for nested Git repos (README.md:56-58). No submodule setup needed.
- [ ] 17-003 Nested scan limits: up to 4 levels, 4,000 directories, skips symlinks and dependency/build folders, stops at each Git root (README.md:120).
- [ ] 17-004 Review nested repos found and choose which to track: "Adopt…" button, then pick under parent or in a new group (README.md:65). Ftl: `dialog-adopt-nested-repositories` line 855, `ui-nested-*` lines 3055-3075.
- [ ] 17-005 Parent badge `3 sub · 2/1` (sub count, out of sync, local changes) (README.md:66). Ftl: `sidebar-sub` line 2771, `sidebar-nested-counts` line 3694.
- [ ] 17-006 Expand or collapse a parent to see its nested repos (README.md:66 "Expand the tree"; client/README.md:11).
- [ ] 17-007 Fetch a repo, its parent and nested repos, or a whole group manually (README.md:129; ftl `dialog-fetch-repo-all-nested` line 901).
- [ ] 17-008 Rescan nested repos from the parent's menu (README.md:120; client/README.md:11 "右键父仓可重新扫描").
- [ ] 17-009 Refresh parent and all nested repos from the parent's right-click menu (client/README.md:11).
- [ ] 17-010 Drag local folders from the file manager onto a group or empty area to add them (README.md:117). Drop a plain folder that contains several repos for a grouped import by folder name (README.md:117; ftl `workspace-dropped-path-not-valid-git-repository` line 3380, `workspace-no-git-repositories-found-dropped-folder` line 3381).
- [ ] 17-011 Create, rename and delete repository groups; one repo may belong to several groups with shared live state (README.md:117; ftl `group-new` line 1189, `group-rename` line 1191, `dialog-delete-group` line 888).
- [ ] 17-012 Move repos between groups by dragging rows in the app (README.md:117; ftl `dialog-move-another-group-action` line 915).
- [ ] 17-013 Reorder groups, repos and nested repos by dragging; a line shows where the row will land (top or bottom half). Order persists; Ungrouped stays last (README.md:118; ftl `sidebar-drag-group` line 3635).
- [ ] 17-014 Reset repo order in a group or nested sort order (ftl `dialog-reset-group-sort-order` line 933, `dialog-reset-nested-sort-order` line 934, `sidebar-restored-default-group-order` line 2758, `sidebar-restored-default-nested-repository-order` line 2759).
- [ ] 17-015 "Show changed nested repositories first" preference; a moved repo stays put until clean and in sync (README.md:118; ftl `settings-prioritize-changed-children` line 3632, `settings-prioritize-changed-children-desc` line 3633).
- [ ] 17-016 Repository notes: add or edit a multi-line note, stored on this device only; clear the text and save to remove it; hover to preview (README.md:119; ftl `repository-note-add` line 2079, `repository-note-local` line 2083, `repository-note-clear-hint` line 2084, `repository-note-limit` line 2085).
- [ ] 17-017 Sidebar filter tabs `All` / `Changes` / `Sync` (README.md:122; ftl `sidebar-all` line 2628, `sidebar-changes` line 2632, `sidebar-sync-sidebar` line 2784).
- [ ] 17-018 Sidebar rows show `↓ behind` and `↑ ahead` pills, local-change counts and `{n} wt` badges only when non-zero (README.md:122; ftl `sidebar-pull` 2745, `sidebar-push` 2747, `sidebar-m` 2704).
- [ ] 17-019 Hover a repo row to see its last successful fetch or failed check (README.md:129; ftl `sidebar-auto-fetch-last` line 1743, `sidebar-auto-fetch-failed` line 1742).
- [ ] 17-020 Toggle the repo sidebar with `⌘\` / `Ctrl+\` (README.md:123, 278).
- [ ] 17-021 Resize the repo sidebar by dragging its edge; double-click resets; width remembered (ftl `sidebar-resize-repos` line 2757, `settings-remember-sidebar-width` line 3630, `settings-remember-sidebar-width-desc` line 3631).
- [ ] 17-022 Sidebar empty state: "No repositories yet — click below or drag folders here" (ftl `sidebar-no-repositories-yet-click-below-or-drag` line 2734).
- [ ] 17-023 Sidebar empty filter states: "No repositories or sub-repos match the current filter" (ftl line 2732), "No repositories to push or pull" (ftl line 2733).
- [ ] 17-024 Show more / show less for long nested lists (ftl `sidebar-show-more-sub-repos` line 2765, `sidebar-less` line 2667, `sidebar-show-top-only-total` line 2768).
- [ ] 17-025 Outbound folder drag from a sidebar repo into Terminal, Finder or editors (README.md:169).

### 3.2 Fetch, sync and automatic fetch
- [ ] 17-026 "Fetch All Repositories" from the sidebar or the Git menu; includes collapsed groups, ungrouped and registered nested repos (README.md:124; ftl `menu-fetch-all-repositories` line 1537).
- [ ] 17-027 Cancel a running batch fetch from the sidebar header (README.md:124; ftl `sidebar-cancel-fetch` line 2652, `sync-cancelled-batch-fetch-finished-skipped` line 2985).
- [ ] 17-028 Batch fetch is refused while a batch runs (ftl `sidebar-fetch-all-busy` line 2647).
- [ ] 17-029 Fetch a group with its cloud icon, without fetching other groups (README.md:124; ftl `sidebar-fetch-group` line 2648).
- [ ] 17-030 Circular-arrow icon reloads local status without network (README.md:124; ftl `sidebar-reload-local-status` line 2749).
- [ ] 17-031 Fetch never merges (README.md:124, 127; ftl `settings-fetch-interval-hint` line 1738).
- [ ] 17-032 Review incoming and outgoing counts: click a `↓N` / `↑N` total to see the per-branch breakdown; confirm one branch at a time; other branches fast-forward without a checkout (README.md:125; ftl `sidebar-branch-pull-total` line 3768, `sidebar-branch-push-total` line 3769, `sync-picker-ff` line 3788).
- [ ] 17-033 Automatic fetch runs while the app is open; default checks the active repo about every 10 minutes (README.md:126; ftl `preference-5m` 1724 through `preference-30m` 1726, `preference-off` 1744).
- [ ] 17-034 Automatic fetch scope: active repo only (ftl line 1729); active plus expanded-group top-level repos (ftl line 1728); active plus all top-level repos (ftl line 1730).
- [ ] 17-035 Background checks skip nested repos unless selected (README.md:127; ftl `preference-fetch-all-top-level` line 1733).
- [ ] 17-036 "Fetch all repositories when returning to GitHalo": off by default; waits 600 ms after switching back; ignored when returning from a menu or file picker; skipped while a batch runs (README.md:128; ftl `settings-fetch-on-focus` line 1740, `settings-fetch-on-focus-desc` line 1741).
- [ ] 17-037 Fetch result toasts: "Fetched N remotes — already up to date" and "Fetch failed" (ftl `sync-fetched-remote-already-up-date` line 2990, `sync-fetch-failed` line 2988).
- [ ] 17-038 Fetch conflicts: "Fetch again when the write operation finishes" and "Linked worktree is fetching remote references. Please wait" (ftl `sync-fetch-again-when-write-operation-finishes` line 2987, `sync-linked-worktree-fetching-remote-references-please-wait` line 2996).
- [ ] 17-039 Sync counts unavailable or stale states (ftl `sync-counts-unavailable` line 3771, `sync-counts-stale` line 3773, `sync-counts-partial` line 3774, `sync-picker-stale` line 3772).
- [ ] 17-040 Set upstream branch from the group status or branch menu (ftl `group-status-set-upstream-action` line 1212, `common-set-upstream-branch` line 750, `dialog-set-upstream`-style rows at 750-751).

### 3.3 Repository tabs and navigation
- [ ] 17-041 Single-click a repo opens it in a shared italic preview tab; the tab is replaced by the next single-click (README.md:105; client/README.md:13; ftl `nav-preview-tip` line 3614).
- [ ] 17-042 Double-click a repo name or preview tab (or start typing a commit message) keeps it as a retained tab that restores on restart (README.md:106; client/README.md:13; ftl `nav-keep` line 3615).
- [ ] 17-043 Closing a tab keeps the repo in the sidebar (README.md:106; ftl `nav-close` line 3616). Closing a tab with an unsaved draft asks first (ftl `nav-draft-close` line 3618, `nav-confirm-close` line 3619, `nav-draft` line 3617).
- [ ] 17-044 `+` beside the tabs opens a finder for any registered repo by name, path or branch (README.md:107; ftl `toolbar-search-name-path-or-branch-action` line 3047, `toolbar-select-switch-esc-close` line 3048).
- [ ] 17-045 Tab strip overflow: tabs shrink, the strip scrolls horizontally, the count badge opens an open-tabs popover (README.md:107; ftl `nav-tabs` line 3621, `nav-previous` line 3624, `nav-next` line 3625, `nav-open` line 3620).
- [ ] 17-046 Each tab keeps its own view, history filter, selected commit, scroll position and commit draft (README.md:107; client/README.md:13).
- [ ] 17-047 Tab indicator slide can be turned off with "Reduce motion" (README.md:107; ftl `nav-no-motion` line 3636, `nav-motion-desc` line 3644).
- [ ] 17-048 Empty tab area: "Choose a repository to start browsing" (ftl `nav-empty` line 3622; `log-add-or-select-repository-view-commit-history` line 1328).
- [ ] 17-049 Tab checks: "Checking repository state. Actions are temporarily unavailable." (ftl `nav-checking-state` line 3654).
- [ ] 17-050 Branches and tags tree placement cycles below repos, beside history, or hidden; click cycles, right-click chooses, Shift-click reverses; `⌘B` / `Ctrl+B` (README.md:123, 279; ftl `nav-layout` line 3629, `nav-below` 3626, `nav-beside` 3627, `nav-off` 3628, `settings-place-below` 3689, `settings-place-beside` 3690, `settings-place-hidden` 3691).
- [ ] 17-051 Switch repository palette: `↑ ↓` select, `Enter` switch, `Esc` close (ftl `toolbar-select-switch-esc-close` line 3048, `toolbar-switch-repository` line 3049, `toolbar-recent` 3045, `toolbar-no-matching-repositories` 3043, `toolbar-no-repositories-added-yet` 3044).
- [ ] 17-052 Find an action: `⇧⌘P` / `Ctrl+Shift+P` opens the action search over the `···` menu (README.md:283; ftl `toolbar-more-actions-p` line 3041, `toolbar-more-actions-ctrl-shift-p` line 3040, `menu-find-action-action` line 1540, `toolbar-find-action-action` line 3037).
- [ ] 17-053 Views switch with `⌘1` (repos and History), `⌘2` Files, `⌘3` Commit, `⌘4` Worktree, `⌘5` Stash / Shelf (README.md:276-277; client/README.md:14).
- [ ] 17-054 Focus history search with `⌘L` / `Ctrl+L` (README.md:280).
- [ ] 17-055 Open Commit (`⌘K`) and review a push (`⇧⌘K`) (README.md:281; ftl `review-push-up-commit` line 2196).
- [ ] 17-056 Open the Pull dialog with `⌘T` / `Ctrl+T` (README.md:282; ftl `common-pull-action` line 714).
- [ ] 17-057 Save the active file with `⌘S` / `Ctrl+S` (README.md:284; ftl `menu-save-active-file` line 1582).
- [ ] 17-058 Move between files in the full-width commit diff with `←` / `→` (README.md:286; ftl `log-back-changed-files-esc` line 1330).
- [ ] 17-059 Interface scale `90%`–`130%`: `⌘=`, `⌘-`, `⌘0` / `Ctrl` equivalents (README.md:169, 285; ftl `settings-zoom` 2528, `settings-zoom-out` 2530, `settings-reset-100` 2459, `menu-zoom` 1606).
- [ ] 17-060 Code and Diff font size `10–22px`, `⌥⌘=` / `⌥⌘-` / `⌥⌘0` (or `Ctrl+Alt`) (README.md:155, 285; ftl `settings-increase-code-font-size` 2374, `settings-decrease-code-font-size` 2318, `settings-reset-default-13px` 2460).
- [ ] 17-061 Global navigation: "Open repository tabs" palette (ftl `nav-tabs` 3621) and "Show or hide repositories" (ftl `nav-side` 3623).

### 3.4 Branches, tags and branch menus
- [ ] 17-062 Branch tree sections `HEAD (Current Branch)`, `All Branches`, `Local`, `Remote`, `Tags`, with `/` directory grouping (README.md:138; ftl `branch-menu-head-current-branch` line 120, `branch-menu-all-branches` line 75, `branch-menu-branches` line 81, `branch-menu-remote` line 152, `branch-menu-tags` line 161, `branch-menu-group-directory` line 119).
- [ ] 17-063 Favorites: add, remove, show only favorites; star toggle (README.md:138; ftl `branch-menu-add-favorites` line 73, `branch-menu-remove-favorites` line 153, `branch-menu-show-only-favorites` line 159, `branch-menu-no-favorite-branches` line 139).
- [ ] 17-064 Real-time branch filter box "Branch or tag" (ftl `branch-menu-branch-or-tag` line 79, `branch-menu-no-matching-branches-or-tags` line 140).
- [ ] 17-065 Click a branch or tag to filter history by it; "Clear Log Branch Filter" (README.md:138; ftl `branch-menu-filter-log` line 115, `branch-menu-clear-log-branch-filter` line 92).
- [ ] 17-066 Check out a local branch or remote tracking branch; "Checkout & Track" (ftl `branch-menu-checkout` line 83, `branch-menu-checkout-remote-branch` line 89, `branch-menu-checkout-track` line 90).
- [ ] 17-067 Checkout and Rebase onto the current branch (README.md:138; ftl `branch-menu-checkout-rebase` line 86, `branch-menu-rebase-onto` line 148).
- [ ] 17-068 Compare with current branch or HEAD; Diff with Working Tree (README.md:138; ftl `branch-menu-compare` line 96, `branch-menu-show-diff-working-tree` line 158).
- [ ] 17-069 Rename a branch with `F2` (README.md:138; ftl `dialog-rename-branch` line 930, `branch-menu-local-branch-name` line 124).
- [ ] 17-070 Safe delete or force delete (`-D`) of a local branch, and delete a remote branch with `git push --delete` (README.md:138; ftl `dialog-delete-remote-branch` line 895, `branch-menu-runs-git-push-delete-removes-branch-remote-repository` line 155, `repository-force-delete-d-remove-branch-even-has` line 2045).
- [ ] 17-071 Create a branch from a branch, tag or commit (ftl `branch-menu-new-branch-action` line 132, `branch-menu-new-branch-tag-action` line 135, `common-create-branch-commit` line 616).
- [ ] 17-072 Merge a branch into current, or "Merge into Current…" (ftl `branch-menu-merge-into` line 127, `review-merge-into-current-action` line 2178).
- [ ] 17-073 Fast-forward a non-current local branch without checkout (ftl `branch-menu-fast-forward-behind-without-checkout` line 111, `common-fast-forward-without-checkout` line 658).
- [ ] 17-074 Create a worktree from a branch (ftl `branch-menu-new-worktree-action` line 136).
- [ ] 17-075 Copy the branch name or tag name (ftl `branch-menu-copy-branch-name` line 99, `branch-menu-copy-tag-name` line 100).
- [ ] 17-076 Empty and loading branch states: "No branches in repository" (ftl line 138), "Loading branches…" (ftl line 123).
- [ ] 17-077 Tag locations: local/remote comparison with monitor, cloud, checked cloud, and warning icons; manual recheck via refresh icon; 5-minute shared result; reads refs without downloading objects (README.md:139; ftl `tag-check` line 3657, `tag-same` 3664, `tag-different` 3665, `tag-objects-differ` 3667, `tag-expired` 3672, `tag-timeout` 3674, `tag-limit` 3675, `tag-not-in-log` 3677).
- [ ] 17-078 Create, push and delete lightweight and annotated tags (README.md:146; ftl `dialog-create-tag` at `common-create-tag` line 617, `repository-create-tag` line 2026, `repository-delete-local-tag` line 2031, `repository-delete-tag` line 2032, `dialog-manage-push-tags` line 913).
- [ ] 17-079 Tag push choice: remote selection required; "No remote configured for pushing tags" (ftl `settings-no-remote-configured-pushing-tags-add-one-remotes` line 2415).

### 3.5 History and commit log
- [ ] 17-080 History shows the most recent 200 reachable commits; "Load earlier" fetches more (client/README.md:18; ftl `log-load-earlier` line 1427, `log-commits-loaded` line 1375).
- [ ] 17-081 Filter keywords plus `author:`, `branch:`, `after:`, `before:`, subject/body/hash (README.md:162; client/README.md:18; ftl `log-filters-author-branch-after-before` line 1399, `log-matches-loaded` line 1433, `log-no-matching-commits` line 1445).
- [ ] 17-082 Search box placeholder "Commit or hash…" (ftl `window-search-commits-or-hashes-action` line 3273).
- [ ] 17-083 "History display" menu: choose columns, author avatars, collapse branch and tag labels, mark merge commits, reset to defaults (README.md:136; ftl `log-display` 1408 through `log-display-reset` 1411, `log-display-avatars` 1412, `log-display-compact-refs` 1413, `log-display-merges` 1414, `log-display-auto-hidden` 1415).
- [ ] 17-084 Hash column off by default; columns hidden for lack of width return when the list widens (README.md:136; ftl `log-display-auto-hidden` line 1415).
- [ ] 17-085 Click a hash to copy the full hash; `Shift`-click for short; right-click for subject; `⌘C` / `Ctrl+C` copies selected hashes (README.md:136; ftl `log-click-copy-full-commit-hash` line 1359, `log-hash-short-copy` line 1419, `log-hash-summary-copy` line 1420, `log-hash-copied` line 1421).
- [ ] 17-086 Toggle relative and absolute timestamps; the choice syncs across repos (README.md:162; ftl `log-showing-absolute-time-switch-relative-time` line 1458, `log-showing-relative-time-switch-absolute-time` line 1459, `log-when` line 1480).
- [ ] 17-087 Commit graph with curved lanes, double-ring HEAD marker, and author-initial avatars (README.md:162; ftl `log-graph` line 1405).
- [ ] 17-088 Multi-select commits (`Shift`+click, `Cmd`/`Ctrl`+click, `Shift+↑/↓`, `Cmd+A`) and see net diff across them (README.md:156; ftl `log-commits-combined` line 1374, `log-commits-net` line 1380, `log-no-net-file-changes-across-selected-commits` line 1446, `log-commits-selected` line 1381).
- [ ] 17-089 Batch commit actions: cherry-pick, revert, compare, copy hashes or summaries for many commits (README.md:156; ftl `log-more-batch-commit-actions-action` line 1438, `dialog-batch-cherry-pick` line 858, `dialog-batch-revert` line 859, `cherry-pick-dialog-copy-all-commit-hashes` line 308).
- [ ] 17-090 Commit details dock to the right or below the log in a split; splitter height persists (README.md:156; ftl `log-dock-commit-details-right` line 1391, `log-dock-commit-details-bottom` line 1390, `log-drag-resize-double-click-reset` line 1392).
- [ ] 17-091 Changed files in the commit details: single click previews, double click opens full-width diff (client/README.md:18; ftl `log-click-preview-dbl-click` line 1361, `log-changed-files` line 1339).
- [ ] 17-092 "Locate in repository" from a cross-repo result selects the commit in graph without a checkout (README.md:110; client/README.md:20; ftl `cross-locate` line 3597, `log-locating-commit` line 1429, `log-cannot-locate-commit` line 1430, `log-file-not-in-commit` line 1431).
- [ ] 17-093 Back to results or Return to previous view after locating (README.md:110; ftl `cross-back` line 3598, `cross-restore` line 3599).
- [ ] 17-094 File history and line-by-line Blame tabs for a file (README.md:162; ftl `log-history-blame` line 1425, `settings-blame` line 2261, `settings-no-blame-annotations-available-revision` line 2408).
- [ ] 17-095 Compare arbitrary revisions (README.md:162; ftl `dialog-compare-revisions` line 871, `settings-no-file-differences-between-revisions` line 2413).
- [ ] 17-096 Browse the file tree at a commit without checking it out (ftl `log-snapshot-tree` line 1342, `log-snapshot-hint` line 1343, `log-snapshot-empty` line 1344, `log-snapshot-link` line 1352, `log-snapshot-executable` line 1353, `log-snapshot-submodule` line 1354).
- [ ] 17-097 Commit log empty states: "No commits yet in this repository" (ftl line 1442), "No file changes in this commit" (ftl line 1443), "Select a commit to view details and changed files" (ftl line 1454).
- [ ] 17-098 Commit log errors: "Unable to display commits for this repository" (ftl line 1338), "Failed to load changed files" (ftl line 1397), "Could not read commit history" (ftl `workspace-details-failed-read-commit-history` line 3377).

### 3.6 Commit panel, staging and working changes
- [ ] 17-099 Merged view: checkbox tree of changed files that builds a commit without changing the Git index; untracked files show an orange `U` badge (README.md:137; ftl `commit-unversioned-files` line 563, `commit-checked` line 410).
- [ ] 17-100 Staged / Unstaged view: tri-state checkboxes wired to the Git index, partial hunks shown as `−` (README.md:137; ftl `commit-staged-unstaged-view` line 548, `commit-staged-index` line 545, `commit-unstaged` line 773, `commit-hunk-selection-disabled-while-ignore-whitespace-active` line 453).
- [ ] 17-101 Stage or unstage a whole file, a directory, or all files (ftl `commit-stage-file` line 534, `commit-stage-directory` line 533, `commit-stage-all` line 529, `commit-unstage-all` line 555, `commit-unstage-directory` line 558).
- [ ] 17-102 Stage or unstage a single diff block (hunk) and revert a block to Index (README.md:137; ftl `commit-stage-diff-block` line 532, `commit-unstage-diff-block-restore-index-head` line 557, `commit-revert-block-index-hold-append` line 486, `commit-undo-last-reverted-local-diff-block` line 553).
- [ ] 17-103 Partial-hunk commit with line-level restore: "Restore deleted lines from Index" and "Revert added lines to Index" (ftl `commit-restore-deleted-lines-index` line 484, `commit-revert-added-lines-index` line 485).
- [ ] 17-104 Commit only this file or commit checked items; amend last commit (ftl `commit-only-file-action` line 474, `commit-checked` line 410, `commit-amend-last-commit` line 373).
- [ ] 17-105 Commit message box placeholder shows keys: `Enter` commits, `Shift`+`Enter` commits and pushes (ftl `commit-message-placeholder` line 464; README.md:137 `⌘Enter`).
- [ ] 17-106 "When off, Commit or Enter commits immediately" preference (ftl `commit-when-off-commit-or-enter-commits-immediately` line 566).
- [ ] 17-107 Commit message history popup, with empty state "No commit message history yet" (ftl `commit-message-history` line 463, `commit-no-commit-message-history-yet` line 469).
- [ ] 17-108 Optional review dialog before committing, "Review Diff Before Commit" (README.md:137; ftl `commit-review-diff-before-commit` line 488, `review-confirm-commit` line 2155, `review-commit-open-push` line 2153).
- [ ] 17-109 `-s` Signed-off-by option (ftl `commit-add-signed-off` line 368, `commit-add-signed-off-commit` line 369).
- [ ] 17-110 `--no-verify` option: "Skip checks (--no-verify)" (ftl `commit-skip-checks-no-verify` line 525, `commit-skipping-pre-commit-commit-msg-checks` line 527).
- [ ] 17-111 Conventional Commit prefix toggle (README.md:137; ftl `commit-show-conventional-commit-prefixes` line 520).
- [ ] 17-112 Right-click file actions: Add to `.gitignore`, rollback, shelve, open in editor, show diff (README.md:137; ftl `commit-add-gitignore` line 367, `commit-rollback-action` line 490, `commit-shelve-file-action` line 518, `commit-open-editor` line 475, `commit-show-diff-selected-file` line 523).
- [ ] 17-113 Rollback with confirmation, including count variants for tracked, untracked and staged files (ftl `commit-rollback-all-modified-files` line 491, `commit-rollback-checked-files` line 497, `commit-rollback-staged-files` line 508, `commit-rollback-files` line 502, `dialog-rollback-local-changes` line 935, `repository-rollback-files-head-newly-staged-or-untracked` line 2108, `repository-rollback-files-untracked-files-will-be-permanently` line 2109).
- [ ] 17-114 Delete an untracked file from disk (ftl `commit-delete-all-untracked-files` line 427, `commit-delete-disk-action` line 432, `repository-untracked-file-will-be-permanently-deleted-disk` line 2125).
- [ ] 17-115 Shelve checked or selected changes; "Shelve All…" (ftl `commit-shelve-all-action` line 516, `commit-shelve-checked-selected-changes` line 517).
- [ ] 17-116 Commit preview reconciliation: a stale preview or changed index asks you to refresh and confirm again (ftl `commit-check-worktree-parent-commits-or-index-changed-refresh` line 409, `working-tree-preview-changed-confirm-again` line 3341, `working-change-preview-was-updated-reselect-files-or-hunks` line 3311).
- [ ] 17-117 Commit refused on unresolved conflicts or an unfinished Git operation (ftl `commit-resolve-conflicts-before-committing` line 483, `commit-check-finish-current-git-operation-before-committing` line 398, `commit-check-index-still-contains-unresolved-conflicts` line 400).
- [ ] 17-118 Commit outcome uncertain state with kept recovery data (ftl `commit-check-commit-outcome-uncertain-refresh-check-head-recovery` line 386, `commit-check-commit-created-but-index-could-not-be` line 383).
- [ ] 17-119 "Commit & Push…" runs commit, then opens push review (ftl `commit-push-action` line 477, `review-preview-push-after-committing-commit-push` line 2189, `review-open-push-confirmation-after-committing` line 2186).
- [ ] 17-120 Commit view empty state: "Working tree is clean" (ftl line 581).
- [ ] 17-121 Stage or unstage a file or hunk in the file tree: explicit ignore-whitespace guard "Ignore whitespace is active — only whole-file stage/unstage is available" (ftl `commit-ignore-whitespace-active-only-whole-file-stage` line 455).

### 3.7 Diffs and change views
- [ ] 17-122 Split (side by side) and Unified diff, switch with toolbar control (ftl `common-unified` line 770, `common-split` line 756, `window-side-side` line 3279, `window-unified-diff` line 3282, `common-switch-split-diff` line 759, `common-switch-unified-diff` line 760).
- [ ] 17-123 Word-level inline highlights in split view (README.md:151; ftl `settings-compare-old-new-side-side-inline-word-highlights` line 2296).
- [ ] 17-124 Ignore whitespace changes toggle; with it on, hunk-level staging is blocked (README.md:151; ftl `common-ignore-whitespace-changes` line 676, `window-ignore-whitespace-changes` line 3244, `window-only-whitespace-or-indentation-changes-file-ignore` line 3257, `staging-turn-off-ignore-whitespace-before-staging-or` line 2848).
- [ ] 17-125 "Show whitespace" overlay: spaces (·), tabs (→), trailing whitespace (ftl `window-visualize-spaces-tabs-trailing-whitespace` line 3304, `commit-show-whitespace-diffs` line 524, `common-show-whitespace-characters` line 754).
- [ ] 17-126 Full File vs Changes only (compact 3-line context) (ftl `window-full-file` line 3241, `window-changes-only` line 3240-3245 region, `window-show-full-file-contents-complete-context` line 3276, `window-show-only-changed-hunks-compact-3-line-context` line 3277, `common-show-full-file` line 753).
- [ ] 17-127 Fullscreen full-file diff: keeps per-hunk stage, unstage and revert controls; `←` / `→` steps files; draggable overview ruler; `Esc` exits (README.md:151; ftl `common-fullscreen-full-file-diff` line 669, `window-back-main-view-exit-fullscreen-esc` line 3214).
- [ ] 17-128 Previous and next changed file, previous and next difference (ftl `common-next-changed-file` line 699, `common-previous-changed-file` line 710, `common-next-difference` line 700, `common-previous-difference` line 711, `common-next-file` line 701, `common-previous-file` line 712).
- [ ] 17-129 Difference counter "3 differences" / "1 difference" (ftl `diff-count` line 969-973).
- [ ] 17-130 "Copy to Clipboard" for a diff or patch (ftl `change-copy-clipboard` line 198, `change-copied-patch-clipboard` line 194, `change-create-patch-action` line 201, `change-saved-patch` line 261, `change-save-file-action` line 260).
- [ ] 17-131 Create patch file of a commit or selection (ftl `change-create-patch` line 200, `common-write-patch-file` 655 "Could not write the patch file").
- [ ] 17-132 Diff view empty and loading states: "Loading working changes…" (ftl `commit-loading-working-changes-action` line 461), "No text diff for this file" (ftl `common-no-text-diff-file` line 704), "No displayable text diff for this file" (ftl `commit-no-displayable-text-diff-file` line 470), "Binary snapshot ..., text preview unavailable" (ftl `change-binary-snapshot-text-preview-unavailable` line 181).
- [ ] 17-133 Large-diff behaviour: viewport-virtualised text, background `syntect` colours, 512 KiB preview cap in previews and 4 MiB cap in full previews (README.md:150, 252; ftl `diff-preview-truncated` line 983, `diff-full-preview-truncated` line 974, `diff-too-many-lines` line 982, `conflict-truncated-preview` line 847).
- [ ] 17-134 Image diff: Compare (side by side) and Swipe (drag divider); zoom with wheel; Fit and Actual pixels; drag to pan; transparency grid; metadata line (README.md:153-154; ftl `image-diff-pair` line 3561, `image-diff-wipe` line 3560, `image-diff-fit` line 3554, `image-diff-actual-size` line 3556, `image-diff-grid` line 3559, `image-diff-info` line 3571).
- [ ] 17-135 Image formats PNG, JPEG, GIF, WebP, BMP, ICO; Git LFS pointer detection message (README.md:153; ftl `image-diff-lfs` line 3570, `image-diff-unsupported` line 3568, `image-diff-invalid` line 3567, `image-diff-too-large` line 3569).
- [ ] 17-136 Image diff errors: "Could not read this version of the image" (ftl line 3566), "Loading images…" (ftl line 3565), "Select one commit or a continuous range to compare images" (ftl line 3572).
- [ ] 17-137 Image diff navigation "1 / 5" with previous and next preview (ftl `image-diff-previous` line 3564).

### 3.8 Project files, editor and preview
- [ ] 17-138 Project files tree with 30+ file-type icons (README.md:157; ftl `sidebar-project-files-current-repository` line 2743, `sidebar-loading-project-files-action` line 2680, `sidebar-refresh-project-files` line 2748).
- [ ] 17-139 Single click previews a file in a temporary read-only tab with an italic label; double-click, or Pin, keeps it open for editing (README.md:158; ftl `files-pin-edit` line 3761, `files-pin` line 3762, `files-pin-hint` line 3763, `files-read-only-preview` line 3765, `files-empty-title` line 3757, `files-empty-hint` line 3758).
- [ ] 17-140 Previous preview stays visible while loading: "Loading… Still showing { name }" (ftl `files-previous-preview` line 3764).
- [ ] 17-141 Resize the file tree by dragging its right edge; double-click to reset; width remembered (README.md:159; ftl `files-resize-tree` line 3760).
- [ ] 17-142 Find files by name or relative path including collapsed folders; `login/ts` style matching; exact paths rank first; Enter or double-click keeps open; reveal button; `Esc` clears (README.md:160; ftl `file-search-reveal` line 2729, `file-search-empty` line 2728, `file-search-loading` line 2722, `file-search-limited` line 2727, `file-search-query-limit` line 2731).
- [ ] 17-143 "Include ignored" checkbox for the file search (README.md:161; ftl `file-search-include-ignored` line 2720, `file-search-include-hint` line 2721, `file-search-ignored-loading` line 2723, `file-search-extra-failed` line 2726).
- [ ] 17-144 Git-ignored dimming and tooltips "Ignored by Git", "Git ignores this file", "Git ignores this folder" (README.md:161; ftl `editor-git-ignored` line 1048, `editor-git-ignored-file` line 1049, `editor-git-ignored-folder` line 1050).
- [ ] 17-145 Editor features: undo and redo, smart indent, IME, Find & Replace (`⌘F`, `⌥⌘F`), Go to Line (`⌘G`), Soft-Wrap, bookmarks (`F3`), inline Git Blame, Git gutter markers, hunk rollback (README.md:157; ftl `editor-find-replace-f` line 1015, `editor-go-line-1` line 1017, `editor-soft-wrap` line 1080, `editor-add-bookmark-f3` line 986, `editor-next-bookmark` line 1038, `editor-annotate-git-blame` line 988, `editor-show-git-gutter-markers` line 1074, `editor-rollback-hunk` line 1066).
- [ ] 17-146 Editor status bar and line tools: "Line number…" (ftl line 1023), "Outline (N)" (ftl line 1042), "Wrap: On" / "Wrap: Off" (ftl lines 1084-1085), "Show Line Numbers" (ftl line 1078).
- [ ] 17-147 Unsaved and save-conflict behaviour: "Unsaved Changes" dialog, "Save & Continue", "Discard & Reload", "Save All & Continue" (ftl `common-unsaved-changes` line 772, `window-save-continue` line 3272, `window-discard-reload` line 3230, `window-save-all-continue` line 3271, `window-discard-continue` line 3229).
- [ ] 17-148 Save conflict: "has changed on disk or was deleted. Your edits are still in the editor. Copy them before reloading the file." (ftl `file-save-conflict` line 1117).
- [ ] 17-149 Save failure: "Failed to Save File" (ftl `window-failed-save-file` line 3234, `file-failed-save-file` line 1116).
- [ ] 17-150 New file, new folder, rename, delete file, delete folder (ftl `editor-new-file` 1031, `editor-new-folder` 1034, `editor-rename` 1054, `editor-delete-file` 1004, `editor-delete-folder` 1006, `editor-permanently-deletes-file-disk-committed-history-can` line 1045, `editor-permanently-deletes-folder-all-its-contents-disk` line 1046).
- [ ] 17-151 Reveal in file manager and open with default app (ftl `editor-reveal-file-manager` 1062, `editor-open-default-app` 1039, `common-reveal-finder` 739, `common-reveal-file-manager` 738).
- [ ] 17-152 Markdown preview: Source, Preview only, Split; outline with Show/Hide; open link, copy link, copy heading anchor; 512 KiB cap (ftl `action-markdown-source-view` line 18, `action-markdown-preview-only` line 17, `action-markdown-split-preview` line 19, `action-toggle-markdown-outline-toc` line 40, `markdown-preview-open-link` line 1497, `markdown-preview-copy-link` line 1498, `markdown-preview-copy-anchor` line 1499, `markdown-preview-document-large-kib-preview-capped-512-kib` line 1493).
- [ ] 17-153 Markdown link safety: unsupported scheme, empty target, target not found (ftl `markdown-unsupported-link-scheme` line 1510, `markdown-empty-link-target` line 1488, `markdown-target-not-found-repository` line 1507, `markdown-unsupported-file-type` line 1509).
- [ ] 17-154 Spreadsheet (workbook) preview with worksheets, cell selection, copy selected values, column resize, saved values only (ftl `sheet-loading` line 3738, `sheet-limited` line 3739, `sheet-too-large` line 3740, `sheet-timeout` line 3741, `sheet-invalid` line 3742, `sheet-none` line 3744, `sheet-empty` line 3745, `sheet-copy-values` line 3751, `sheet-saved` line 3748, `sheet-help` line 3750).
- [ ] 17-155 Browser open of a file, open saved version (ftl `editor-browser-open` line 3734, `editor-browser-saved` line 3735, `editor-open-disk` line 3737, `editor-browser-failed` line 3736).

### 3.9 Worktrees
- [ ] 17-156 Dedicated Worktree view `⌘4` / `Ctrl+4`: lists the main worktree and linked worktrees with branch, path, local-change counts and `↓ / ↑` divergence (README.md:131; client/README.md:34-36; ftl `worktree-main` 3465, `worktree-active` 3408, `worktree-behind` 3422, `worktree-ahead` 3411).
- [ ] 17-157 Switch into a linked worktree; top-bar pill `WT · <name>`; "Back to Main" (README.md:131; ftl `worktree-switch-worktree` line 3523, `worktree-back-main` line 3421, `worktree-active-worktree` line 3410).
- [ ] 17-158 Stale or missing worktree: "Prune Stale Entry", "Missing directory (prunable)", automatic stale-path self-healing (README.md:131; ftl `worktree-prune-stale-entry` line 3497, `worktree-missing-directory-prunable` line 3478, `worktree-prune` line 3496, `operation-pruned-stale-worktree-records` line 1672).
- [ ] 17-159 Create a linked worktree: directory picker, branch or start ref, optional new branch, switch after creation (ftl `worktree-create-linked-worktree` line 3438, `worktree-directory` line 3441, `worktree-branch-or-start-ref` line 3426, `worktree-optional-new-branch-b` line 3490, `worktree-switch-new-worktree-after-creation` line 3521).
- [ ] 17-160 Remove a linked worktree, with force removal for uncommitted changes and optional branch delete (ftl `worktree-remove-worktree` line 3504, `worktree-force-remove-discard-uncommitted-changes` line 3449, `worktree-also-delete-local-branch` line 3414, `worktree-has-uncommitted-file-git-refuses` line 3450).
- [ ] 17-161 Lock and unlock a worktree (ftl `worktree-lock-worktree` line 3461, `worktree-unlock-worktree` line 3533, `worktree-locked` line 3464, `worktree-locked-protected-pruning-normal-removal` line 3463).
- [ ] 17-162 Open a worktree in the system terminal; "No supported terminal emulator found" (ftl `worktree-open-terminal` line 3489, `worktree-no-supported-terminal-emulator-found` line 3485, `platform-failed-launch-terminal` line 1720).
- [ ] 17-163 Worktree sync preview: target path, base branch, incoming commits (up to 6 shown then "showing latest N"), recommended strategy, Start Rebase Sync or Merge Sync (README.md:132, 215; ftl `worktree-sync-action` line 3524, `worktree-incoming-commits` line 3451, `worktree-incoming-commits-total-showing-latest` line 3452, `worktree-start-rebase-sync` line 3520, `worktree-start-merge-sync` line 3519, `worktree-sync-strategy` line 3525).
- [ ] 17-164 Sync strategies: Fast-Forward, Rebase `--autostash`, Merge `--no-ff`; each shows a one-line explanation (README.md:132; ftl `worktree-fast-forward` line 3445, `worktree-rebase-onto` line 3498, `worktree-merge-into-branch` line 3474, `worktree-replay-local-commit-cleanly-top` line 3506, `worktree-create-merge-commit-without-rewriting-published-history` line 3439).
- [ ] 17-165 Sync conflicts hand off to Commit with 3-way resolution and full Abort (README.md:132; ftl `worktree-isolation-conflict-safety-sync-runs-only-worktree` line 3453, `worktree-merge-stopped-conflicts` line 3476, `worktree-rebase-stopped-conflicts` line 3500).
- [ ] 17-166 Pin a worktree to the repository board (ftl `worktree-pin-repository-board` line 3491, `worktree-pin-repository-board-automatically` line 3492).
- [ ] 17-167 Sync-state chips: "Cherry-pick in progress", "Merge ready to complete", "Revert in progress", "Rebase in progress" (ftl `worktree-cherry-pick-progress` line 3431, `worktree-merge-ready-complete` line 3475, `worktree-revert-progress` line 3508, `worktree-rebase-progress` line 3499).
- [ ] 17-168 Worktree empty and error states: "Only the main worktree exists..." (ftl `worktree-only-main-worktree-exists-linked-worktrees-created` line 3488), "Worktree list unavailable" (ftl line 3454), "No worktrees found" (ftl line 3486), "Loading worktrees…" (ftl line 3455), "This worktree has no commits" (ftl `branch-worktree-has-no-commits` line 172).

### 3.10 Stash and Shelf
- [ ] 17-169 Stash view: list of entries (`stash@{n}`, branch, date) with Save (`Save…`) and refresh (README.md:144; client/README.md:40; ftl `stash-panel-save-action` line 2923, `stash-panel-reload-stashes` line 2918).
- [ ] 17-170 Save stash with a message, include untracked files, keep index (README.md:144; client/README.md:40; ftl `stash-panel-stash-message-optional` line 2932, `stash-panel-include-untracked-files` line 2903, `stash-panel-keep-index` line 2904).
- [ ] 17-171 Per-layer diffs (staged, unstaged, untracked) for a stash entry (README.md:144; ftl `stash-panel-changed-files-stash` line 2892, `stash-panel-base` 2890, `stash-panel-stashed` line 2933).
- [ ] 17-172 "Apply & keep…" and "Apply & remove…" (Pop), with "restore index state" option (README.md:42; ftl `stash-panel-apply-keep-action` line 2887, `stash-panel-apply-remove-action` line 2888, `stash-panel-restore-index-state` line 2920).
- [ ] 17-173 Drop a stash entry (ftl `stash-panel-drop-stash` line 2898, `workspace-stashes-dropped-stash` line 3397).
- [ ] 17-174 Restore a stash to a new branch from its base (README.md:42; ftl `stash-panel-restore-new-branch-action` line 2921, `stash-panel-create-branch-stash` line 2894, `stash-panel-create-switch-new-branch-stash-base-restore` line 2895).
- [ ] 17-175 Stash errors: pop conflicts keep the entry (README.md:46; client/README.md:46; ftl `stash-conflicts-during-restore-conflicted-files` line 2857, `stash-removal-cannot-safely-remove-single-stash-reference-format` line 2935).
- [ ] 17-176 Shelf sub-tab: save named or auto-named patch; restore file or files; keep or remove the entry; delete (README.md:145; client/README.md:44; ftl `shelf-panel-optional-shelf-name-auto-named-empty` line 2591, `shelf-panel-restore-selected-action` line 2595, `shelf-panel-keep-shelf-entry` line 2582, `shelf-panel-delete-shelf` line 2571).
- [ ] 17-177 Shelf storage: patch files under `<git-common-dir>/githalo-shelf/`, `refs/stash` untouched (README.md:145; client/README.md:44; ftl `shelf-panel-shelves-are-stored-standalone-patches-without-modifying` line 2611).
- [ ] 17-178 Stash and Shelf empty states: "No stash entries" (ftl line 2913), "No stashes yet" (ftl line 2915), "No saved shelves" (ftl line 2588), "No shelved changes yet" (ftl line 2590), "This shelf has no files" (ftl line 2603).
- [ ] 17-179 Stash and Shelf list-load errors: "Could not load stashes" (ftl line 2901), "Could not load shelves" (ftl line 2574), "Stash list unavailable" (ftl line 2931), "Shelf list unavailable" (ftl line 2604).

### 3.11 Remotes, clone, init and pull/push
- [ ] 17-180 Clone a repository into the default local directory; destination auto-fills as `<default dir>/<repo name>` from the URL (README.md:146; ftl `settings-automatically-fills-destination-default-dir-repo-name` line 2260, `dialog-clone-repository` line 869, `settings-clone-repository` line 2281).
- [ ] 17-181 Init a repository with optional initial branch name (README.md:146; ftl `dialog-initialize-repository` line 911, `settings-initial-branch` line 2379, `settings-initialize-add` line 2380).
- [ ] 17-182 Manage remotes: add, edit URL, push URL, remove; "Remove remote?" confirmation (README.md:146; ftl `dialog-manage-remotes` line 914, `settings-add-remote` line 2250, `settings-remove-remote` line 2446, `settings-removes-local-remote-its-tracking-refs-repository` line 2449).
- [ ] 17-183 Remote errors: "Could not add the remote" (ftl line 1963), "Could not remove the remote" (ftl line 1983), "Could not update the remote URL" (ftl line 1987).
- [ ] 17-184 Pull strategies: fast-forward only (`--ff-only`, default), Merge, Rebase `--autostash` (README.md:146, 32; ftl `remote-fast-forward-ff-only` line 1903, `remote-merge` line 1914, `remote-rebase` line 1931, `settings-default-pull-strategy` line 2323, `rebase-autostash` line 1784).
- [ ] 17-185 Push shows the real destination remote and branch, and checks it against the upstream (README.md:146; ftl `review-push-remote` line 2195, `review-remote` line 2200, `remote-pushing-non-current-branch` 2198 "Pushing non-current branch ... directly").
- [ ] 17-186 Force push uses `--force-with-lease` and shows a warning that it rewrites remote history (README.md:146; ftl `review-force-push-lease-force-lease` line 2168, `review-warning-force-lease-rewrites-remote-history-useful` line 2222, `review-confirm-force-push-force-lease` line 2157).
- [ ] 17-187 Push up to a chosen commit (README.md:146; ftl `review-push-up-commit` line 2196, `review-push-up-commit-subject` line 2197, `remote-selected-commit-not-ancestor-current-branch-cannot` line 1938).
- [ ] 17-188 Pull and push progress: stages "Counting objects", "Enumerating", "Compressing", "Receiving", "Resolving deltas", "Unpacking", "Writing", "Updating files" (README.md:167; ftl `remote-counting-objects` line 1884, `remote-enumerating-objects` line 1888, `remote-compressing-objects` line 1882, `remote-receiving-objects` line 1934, `remote-resolving-deltas` line 1936, `remote-unpacking-objects` line 1941, `remote-writing-objects` line 1947, `remote-updating-files` line 1944).
- [ ] 17-189 Pull with conflicts: "Use the conflict banner to resolve them" (ftl `remote-pull-caused-conflicts-use-conflict-banner-resolve-them` line 1921, `working-pull-caused-merge-conflicts-use-top-banner` line 3322).
- [ ] 17-190 Diverged branch: "Local branch has diverged from its upstream. Check out the branch and pull with Merge or Rebase" (ftl `remote-local-branch-has-diverged-its-upstream-check` line 1912).
- [ ] 17-191 Upstream missing or deleted: "Upstream deleted" (ftl line 3014), "Upstream reference unavailable" (ftl line 3015), "Set Upstream Branch" dialog (ftl `common-set-upstream-branch` line 750, `common-no-upstream` line 705).
- [ ] 17-192 Pull for a branch checked out in another worktree: "Switch to that worktree to pull" (ftl `remote-branch-checked-out-worktree-switch-that-worktree-pull` line 1878).

### 3.12 Interactive rebase, merge, cherry-pick, revert, reset
- [ ] 17-193 Interactive rebase: `Pick`, `Reword`, `Squash`, `Fixup`, `Drop` plus reorder (README.md:140; ftl `rebase-dialog-interactive-rebase` line 1804, `cherry-pick-dialog-reorder-squash-fixup-reword-or-drop-commits` line 330, `rebase-dialog-commits-run-oldest-newest-reorder-them-or` line 1797, `rebase-dialog-reword-commit-message-cannot-be-empty` line 1815).
- [ ] 17-194 Rebase dialog: Start Rebase, Start Interactive Rebase, Continue, Skip, Abort; Autostash checkbox (README.md:140; ftl `rebase-dialog-start-rebase` line 1818, `rebase-dialog-start-interactive-rebase` line 1817, `rebase-dialog-continue-rebase` line 1800, `rebase-dialog-skip` line 1816, `rebase-dialog-autostash-description` line 1793).
- [ ] 17-195 Rebase guards: cannot drop all commits, first kept commit cannot be Squash or Fixup (ftl `rebase-dialog-cannot-drop-all-commits-keep-least-one-commit` line 1795, `rebase-dialog-first-kept-commit-cannot-be-squash-or-fixup` line 1803, `rebase-first-retained-commit-cannot-use-fixup-keep` line 1834).
- [ ] 17-196 Rebase conflict banner persists across restarts; "Abort" is confirmed (README.md:140; ftl `dialog-confirm-rebase` line 881, `common-abort-rebase` line 589, `rebase-dialog-resolve-conflicts-then-click-continue-rebase-or` line 1814).
- [ ] 17-197 Merge dialog: fast-forward, `--no-ff`, `--ff-only`, `--squash`, with the mode descriptions (README.md:142; ftl `merge-always-create-merge-commit-no-ff` line 1613, `merge-fast-forward-only-ff-only` line 1624, `merge-squash-into-index-squash` line 1632, `merge-standard-merge-allow-fast-forward` line 1633, `dialog-confirm-merge` line 880).
- [ ] 17-198 Merge empty states: "Already up to date" (ftl line 1612), "Branches have diverged. A three-way merge is required" (ftl line 1614), "Fast-forward possible" (ftl line 1625).
- [ ] 17-199 Cherry-pick: `-x` source reference option, mainline `-m` for merge commits, batch cherry-pick (README.md:142; ftl `cherry-pick-dialog-append-source-commit-reference-git-cherry-pick-x` line 281, `common-merge-commit-select-mainline-parent-m` line 689, `cherry-pick-dialog-multiple-merges` line 322, `cherry-pick-dialog-cherry-pick-commits` line 291).
- [ ] 17-200 Cherry-pick warnings: already in history (ftl line 299), changes already applied (ftl line 289), empty cherry-pick (ftl lines 318-319).
- [ ] 17-201 Undo Commit (`--soft HEAD^`) with confirmation "Undo Last Commit" and "Changes remain staged" (README.md:142; ftl `dialog-undo-last-commit` line 945, `repository-undo-last-commit` line 2123, `operation-undid-commit-changes-remain-staged` line 1706, `history-only-latest-commit-branch-can-be-undone` line 1293).
- [ ] 17-202 Reset: Soft (keep index and working tree), Mixed (reset index, keep working tree), Hard (discard all), Keep (preserve non-conflicting) (README.md:142; ftl `history-soft-keep-index-working-tree` line 1310, `history-mixed-reset-index-keep-working-tree` line 1290, `history-hard-discard-all-staged-unstaged-changes` line 1276, `history-keep-preserve-non-conflicting-local-changes` line 1283, `repository-hard-reset-permanently-discards-uncommitted-changes-index` line 2047, `repository-hard-reset-will-overwrite-index-working-tree` line 2048, `reset-confirm-hard` line 2136).
- [ ] 17-203 Revert: create revert commit(s), batch revert, continue or abort, conflict recovery (README.md:142; ftl `revert-confirm` line 2140, `repository-continue-revert` line 2023, `repository-abort-revert` `common-abort-revert` line 590, `cherry-pick-dialog-revert-commits` line 335, `repository-empty-revert` line 2037).
- [ ] 17-204 Three-way conflict resolver: Base, Yours, Theirs with operation-aware labels; accept either or both sides; edit the merged result (README.md:141; ftl `dialog-3-way-conflict-resolution` line 854, `repository-accept-yours` line 2010, `repository-accept-theirs` line 2009, `repository-keep-both-current-first` line 2053, `repository-keep-both-incoming-first` line 2054, `repository-edit-merge-result-action` line 2035, `conflict-binary-file-choose-one-side-keep` line 782).
- [ ] 17-205 Conflict file actions: "Mark Resolved", "Resolve Conflict", "Delete File (Yours)" / "(Theirs)", "Show base", "Hide editor" (ftl `common-mark-resolved` line 686, `conflict-resolve-conflict` line 840, `repository-delete-file-yours` line 2030, `repository-delete-file-theirs` line 2029, `repository-show-base` line 2111, `repository-hide-editor` line 2050).
- [ ] 17-206 Conflict previews are read-only where a complete merge cannot be saved: "Preview only. Accept a complete side..." (ftl `repository-preview-only-accept-complete-side-or-edit` line 2089, `conflict-preview-cannot-be-saved-complete-merge-accept` line 838).
- [ ] 17-207 Abort merge/rebase/revert/cherry-pick restores the prior state with a result line (ftl `common-abort-merge` line 588, `common-abort-cherry-pick` line 587, `operation-aborted-merge-restored` line 1637, `operation-aborted-rebase-restored` line 1638, `operation-aborted-revert-restored` line 1639).

### 3.13 Repository dialogs, groups and other confirmations
- [ ] 17-208 Repository "Remove" with counts of exclusive nested repos; "Only the parent will be removed..." (ftl `dialog-remove-repository` line 926, `dialog-remove-exclusive-repositories-list` line 920, `dialog-only-parent-will-be-removed-nested-repositories` line 917, `dialog-also-remove-exclusive-nested-repositories` line 857).
- [ ] 17-209 Repository files on disk untouched on remove ("Files on disk are untouched.") (ftl `dialog-files-disk-are-untouched-you-can-add` line 906, `dialog-files-disk-are-untouched-you-can-add-dialog` line 907).
- [ ] 17-210 Relocate a repo whose folder moved (ftl `dialog-relocate-repository-path-action` line 919, `dialog-select-new-repository-directory` line 941, `registry-worktree-already-registered` line 1873).
- [ ] 17-211 Detach a nested repo from its parent (ftl `dialog-detach-parent-repo` line 896).
- [ ] 17-212 Group actions: Manage Groups, Clear Group Repositories, Delete Group (with "Delete Group Only" and "Delete Group & Remove Repositories" options), Move to Another Group, Rename Group, Clear Ungrouped (ftl `dialog-manage-groups-action` line 912, `dialog-clear-group-repositories-action` line 864, `dialog-delete-group-only` line 890, `dialog-delete-group-remove` line 892, `dialog-move-another-group-action` line 915, `dialog-rename-group-action` line 931, `dialog-clear-ungrouped-action` line 867).
- [ ] 17-213 Group empty state: "This group is currently empty. Only the group itself will be deleted." (ftl `dialog-group-currently-empty-only-group-itself-will` line 909).
- [ ] 17-214 Repository note editor: title "Repository Note", placeholder, "Saved only on this device", limit, "The repository was moved or removed. Reopen the note to try again." (ftl `repository-note-title` line 2078, `repository-note-placeholder` line 2082, `repository-note-target-changed` line 2086, `repository-note-saving` line 2087).
- [ ] 17-215 Clone, init and add-folder dialogs with validation: "Directory ... is not empty. Choose an empty directory or a new path" (ftl `repo-directory-not-empty-choose-empty-directory-or` line 1956, `repo-directory-already-contains-git-add-worktree` line 1955, `repo-enter-valid-remote-repository-url` line 1961).
- [ ] 17-216 Scan nested repositories with safety limit warning: "Scan reached the directory safety limit; deeper directories were skipped." (ftl `ui-nested-scan-reached-directory-safety-limit-deeper-directories` line 3072).
- [ ] 17-217 Dialog for choosing the nested repo list: "N Git Repositories Found in '{folder}'" and Import Selected / Ignore These / Create Group from Folder (ftl `ui-nested-git-repositories-found` line 3064, `ui-nested-import-selected` line 3066, `ui-nested-ignore-these` line 3065, `ui-nested-create-group-folder-recommended` line 3061).
- [ ] 17-218 Software update status-bar item and dialog (see 17-238 to 17-245).
- [ ] 17-219 Keyboard Shortcuts list (ftl `common-keyboard-shortcuts` line 680, `menu-keyboard-shortcuts-action` line 1557, `settings-keyboard-shortcuts` line 2385, `settings-shortcuts` line 2475, `settings-quick-reference-navigation-git-actions-editor-shortcuts` line 2439).

### 3.14 Settings and Preferences
- [ ] 17-220 Preferences window with left list: Theme & language, Code & Diff, Git, Network Proxy, Workspace, Updates, Shortcuts; About; version footer; "Changes save automatically" (en-code-settings.png; ftl `settings-appearance-language` line 2251, `settings-code-diff` line 2284, `settings-git` line 2359, `settings-network-proxy` line 2406, `settings-workspace` line 2522, `settings-updates` line 2512, `settings-shortcuts` line 2475, `settings-about` line 2247, `settings-changes-save-automatically` line 2270).
- [ ] 17-221 Theme: Light, Dark, System (ftl `menu-light` 1560, `menu-dark` 1531, `settings-system` 2493, `settings-theme` 2502, `action-appearance-follow-system` line 5, `menu-follow-system` line 1543).
- [ ] 17-222 Display language: Follow System, English, Simplified Chinese (ftl `settings-display-language` line 2334, `language-en` line 1321, `language-zh` line 1322, `system` line 3018).
- [ ] 17-223 Interface scale slider with presets; "Reset to 100%" (ftl `settings-interface-scale` line 2384, `settings-reset-100` line 2459, `menu-interface-scale` line 1556, `settings-scale-hint` line 3686).
- [ ] 17-224 Code typography: monospace font family (installed fonts detected), size, line height presets, tab width presets (2, 4, 8 spaces), live preview (en-code-settings.png; ftl `settings-code-font-family` line 2286, `settings-installed-monospace-fonts-detected-system` line 2383, `settings-font-loading` line 3693, `settings-line-height` line 2388, `settings-tab-width` line 2497, `settings-live-preview` line 2393).
- [ ] 17-225 Code & Diff toggles: default inline blame, show line numbers, soft wrap, side by side, git gutter markers (ftl `settings-inline-git-blame-default` line 2382, `settings-show-line-numbers-default` line 2481, `settings-soft-wrap-default` line 2486, `settings-side-side-diff-default` line 2483, `settings-show-git-gutter-markers` line 2478, `settings-render-subtle-markers-spaces-tabs-trailing-spaces` line 2451).
- [ ] 17-226 Commit time format: Relative, Absolute, Date and time examples (ftl `settings-commit-time-format` line 2292, `settings-relative` line 2440, `settings-absolute` line 2248, `settings-local-date-time-e-g-2026-12` line 2398, `settings-examples-include-5-minutes-ago-today-14-30` line 2344).
- [ ] 17-227 Git executable: default (system PATH), custom path per Git install, per-repo override, WSL2 Linux path (README.md:146; ftl `settings-default-git-executable` line 2319, `settings-select-git-executable` line 2470, `settings-use-system-path` line 2517, `settings-git-executable` line 2363, `settings-git-install-dir-e-g-c-program` line 2364, `settings-probing-git-executable-action` line 2429, `settings-git-path` in ftl `settings-configure-default-git-path` line 2302).
- [ ] 17-228 Git version probe results: "System default: ...", "Following global Git", "Configure Git Version (Custom)" (ftl `settings-system-default` line 2494, `settings-following-global-git` line 2355, `dialog-configure-git-version-custom-action` line 874).
- [ ] 17-229 Repository overrides list, inheritance to nested repos, "Restore Inheritance" (ftl `settings-repository-overrides` line 2455, `settings-repository-rules-override-global-default-pass-down` line 2456, `settings-restore-inheritance` line 2462, `settings-inherited` line 2377).
- [ ] 17-230 Default repository directory for clone (ftl `settings-default-local-repository-directory` line 2320, `settings-select-default-local-repository-directory` line 2468, `settings-default-local-repository-directory-cleared` line 2321, `settings-tip-set-default-repository-directory-settings-git` line 2503).
- [ ] 17-231 Automatic fetch settings: interval (5m, 10m, 20m, 30m, off), scope, background continue, fetch on return (ftl `settings-fetch-interval` line 2346, `settings-fetch-scope` line 1734, `settings-fetch-background` line 1736, `settings-fetch-background-desc` line 1737, `settings-fetch-off-hint` line 1739, `settings-fetch-scope-count` line 1735).
- [ ] 17-232 Network proxy: Direct, Inherit, Custom; scheme list; bypass list; probe test (ftl `proxy-direct` line 1749, `proxy-direct-bypass-proxy` line 1750, `common-custom-proxy` line 624, `settings-bypass-proxy-hosts-no-proxy` line 2265, `settings-supports-http-https-socks5-socks5h-socks5h-recommended` line 2492, `settings-test-proxy-port` line 2499, `settings-test-git-remote` line 2498).
- [ ] 17-233 Proxy credentials warning: "stored as plain text in local preferences; status and error messages mask the password" (ftl `settings-proxy-credentials-are-stored-plain-text-local` line 2431).
- [ ] 17-234 Proxy probe messages: "Reached Git remote through proxy (N ms)" and related (ftl `proxy-probe-reached-git-remote-through-proxy-ms` line 1772, `proxy-probe-reached-git-remote-directly-ms` line 1771, `proxy-probe-cannot-connect-proxy` line 1757, `proxy-probe-network-connectivity-test-timed-out` line 1761).
- [ ] 17-235 WSL2 note: NAT networking cannot reach Windows host proxies (ftl `settings-wsl2-tip-nat-networking-mode-127-0` line 2527).
- [ ] 17-236 Appearance and Code & Diff reset: "Reset Settings", "Reset to default 13px" (ftl `settings-reset-settings` line 2461, `settings-reset-default-13px` line 2460, `settings-reset` line 2458).
- [ ] 17-237 Preferences errors: "Preferences writer unavailable" (ftl line 2426); "Settings are still being applied. Try again shortly." (ftl `proxy-settings-are-still-being-applied-try` line 1775); "could not be applied. Save them again to retry." (ftl line 1776).

### 3.15 Updates
- [ ] 17-238 Hourly background update check on launch and every hour; compact download icon in the bottom-right status bar (README.md:169; ftl `settings-silently-check-updates-launch-every-hour-show` line 2485, `settings-automatically-check-updates` line 2259).
- [ ] 17-239 Check for Updates (menu, action palette) (ftl `action-check-updates` line 6, `menu-check-updates-action` line 1516, `update-checking-latest-version-action` line 3086).
- [ ] 17-240 Update states: "GitHalo is up to date" (ftl line 3100), "GitHalo v{version} is available" (ftl line 3101), "currently the newest version" (ftl line 3103).
- [ ] 17-241 Download and verify: "Download Update", "Downloading GitHalo v{version}", "Verifying update…", "verified in the background" (ftl `update-download-update` line 3091, `update-downloading-githalo-v` line 3092, `update-verifying-update-action` line 3127, `update-downloads-verifies-update-background` line 3095).
- [ ] 17-242 Install: "Restart & Update Now", "Restart to update", "Open Update Package", "Extract the update to a new folder, then run GitHalo.exe" (ftl `update-restart-update-now` line 3118, `update-restart-update` line 3117, `update-open-update-package` line 3113, `update-extract-update-new-folder-then-run-githalo-exe` line 3096).
- [ ] 17-243 Update errors: "SHA-256 checksum did not match" (ftl `updater-sha-256-checksum-did-not-match-package` line 3194), "Signing certificate or team ID does not match. Installation stopped for your protection" (ftl line 3195), "Too many update requests" (ftl line 3197), "Remote file not found (404)" (ftl line 3191), "Access denied or rate limit reached (403)" (ftl line 3131), "No package is available for this platform" (ftl line 3186).
- [ ] 17-244 Skip this version and Later (ftl `update-skip-version` line 3120, `update-later` line 3110).
- [ ] 17-245 Release notes link (ftl `update-release-notes` line 3116, `update-no-release-notes-provided` line 3112).
- [ ] 17-246 Keep the update dialog closed while progress stays in the status bar (ftl `update-you-may-close-dialog-progress-stays-visible` line 3128, `update-continue-background` line 3088).

### 3.16 Window, toolbar and misc
- [ ] 17-247 Top toolbar: repo switcher, branch switcher, Fetch, Pull (count badge), Push (count badge), More Actions `···` (README.md:? screenshots; ftl `toolbar-add-repository-action` line 3032, `toolbar-more-actions` line 3039, `common-fetch` absent; `window-fetch` line 3235, `window-pull` line 3261, `window-push` line 3264, `window-fetch-remote-updates-t` line 3236, `window-pull-current-branch` line 3262, `window-push-current-branch` line 3265).
- [ ] 17-248 Status bar: "Ready", repo path, "Upstream origin/main", "Fetched <time>" (en-dashboard.png footer; ftl `window-ready` line 3267, `common-upstream` line 775, `sidebar-fetched` line 2649).
- [ ] 17-249 Status bar long-running state: "In progress…" (ftl `window-progress-action` line 3259), "Busy" (ftl `window-busy` line 3215), "Committing" (ftl `window-committing` line 3220).
- [ ] 17-250 Clipboard feedback: "Copied to clipboard" (ftl `window-copied-clipboard` line 3221), "Copied selection" (ftl `window-copied-selection` line 3227), "Copied N lines" (ftl `window-copied-lines` line 3222).
- [ ] 17-251 Unsaved-work prompts on quit, close, restart and switch (ftl `window-unsaved-close` line 3283, `window-unsaved-quit` line 3288, `window-unsaved-restart` line 3293, `window-unsaved-switch` line 3298).
- [ ] 17-252 Error details dialog with "Copy Details" and "Dismiss" (ftl `window-error-details` line 3233, `window-copy-details` line 3228, `window-dismiss` line 3231, `window-message-details` line 3250, `window-first-line` line 3240).
- [ ] 17-253 Repository-level "Filter repositories…" window action (ftl `window-filter-repositories-action` line 3239).
- [ ] 17-254 Empty first run: "Open your project" (ftl `window-open-first-repository` line 3258), "Drop a local repository or project folder here, then choose which nested repositories to add." (ftl `window-drop-local-repository-folder-here-or-choose` line 3232).
- [ ] 17-255 Linux window controls: Close Window, Maximize, Restore (ftl `ui-linux-window-close-window` line 3052, `ui-linux-window-maximize` line 3053, `ui-linux-window-restore` line 3054).
- [ ] 17-256 Adaptive UI scale and window footprint notes (README.md:169 "persisted adaptive UI scaling (`90%`–`130%`)").
- [ ] 17-257 Menu bar on macOS: 7 groups; Help includes "Copy Version Info" with build text "GitHalo v{version} / Engine / OS / License / Repository" (README.md:169; ftl `menu-diagnostics` line 1533, `menu-copy-version-info` line 1529).
- [ ] 17-258 Help and external links: GitHalo on GitHub, Releases & Changelog, Report an Issue, License (ftl `menu-githalo-github` line 1546, `menu-releases-changelog` line 1577, `menu-report-issue-action` line 1580, `menu-license` line 1559).
- [ ] 17-259 Empty and "Loading..." labels: "Loading…" (ftl `common-loading-action` line 682), "Loading working changes…" (ftl line 461), "Reading changes…" (ftl line 478), "Loading repository version…" (ftl line 228).
- [ ] 17-260 Generic error shape: "Git returned an invalid output" and "Git returned incomplete ... record" family (ftl `git-returned-invalid-output` line 1180, `git-returned-invalid-object-id` line 1179, `common-git-returned-incomplete-commit-details` line 673, `common-git-returned-incomplete-commit-list` line 674).
- [ ] 17-261 Busy-state guards: "Another Git operation is in progress; continue or abort it first" (ftl `cherry-pick-dialog-busy` line 287, `common-git-operation-progress-worktree-finish-or-abort-first` line 671, `common-git-operation-still-running-worktree` line 672).
- [ ] 17-262 Repository busy guards per action (ftl `workspace-busy-delete` line 3351, `workspace-busy-new-file` line 3352, `workspace-busy-new-folder` line 3353, `workspace-busy-rename` line 3354, `workspace-busy-save-file` line 3355, `workspace-repository-or-one-its-nested-repositories-running` line 3386).

### 3.17 Cross-repository search
- [ ] 17-263 Search repositories window: scope (Choose repositories, Open tabs, All repositories, Clear selection), term (commit message, body or hash), date range with presets (Today, Last 7 days, Last 30 days, Custom dates), Search, Stop (ftl `cross-title` line 3578, `cross-scope` line 3580, `cross-opened` line 3583, `cross-all` line 3584, `cross-clear` line 3585, `cross-term` line 3582, `cross-today` line 3592, `cross-week` line 3593, `cross-month` line 3594, `cross-custom-date` line 3649, `cross-search` line 3579, `cross-stop` line 3591).
- [ ] 17-264 Default search covers open tabs over the last 7 days; opening from a group header scopes to that group (README.md:109; client/README.md:20; ftl `cross-from-group` line 3639 "Search this group's commits").
- [ ] 17-265 Search runs concurrently across local and remote-tracking branches and reports per-repo failures; "Retry failed" re-runs only failed repos (README.md:109-110; ftl `cross-partial` line 3588, `cross-retry` line 3606, `cross-running` line 3586, `cross-none` line 3589, `cross-stopped` line 3575).
- [ ] 17-266 Results list columns: Repository, Subject, Author, Date; footer count; arrow keys step results; changed-file preview with "Locate in repository" (en-cross-search.png; ftl `cross-repo` line 3610, `cross-date` line 3611, `cross-files` line 3608, `cross-empty-files` line 3609, `cross-match-count` line 3647).
- [ ] 17-267 Cross-repo input errors: "Enter a valid start and end date (YYYY-MM-DD)." (ftl `cross-invalid-date` line 3573), "Enter a single line of up to 512 bytes." (ftl `cross-bad-term` line 3574), "Select at least one repository." (ftl `cross-choose` line 3605), "Choose a date from 1970 onwards." (ftl `cross-year-range` line 3653).
- [ ] 17-268 Cross-repo result errors and limits: "The repository took too long to respond. Narrow the dates and retry." (ftl `cross-timeout` line 3576), "Too much data to preview. Narrow the search or open the repository." (ftl `cross-oversize` line 3577), "Partial results · Narrow the search" (ftl `cross-limit` line 3602), "The repository has changed. Search again." (ftl `cross-stale` line 3603), "Repository unavailable" (ftl `cross-missing` line 3640), "No matching repositories" (ftl `cross-scope-empty` line 3642), "Preview truncated" (ftl `cross-cut` line 3652), "Preview limited to 25,000 lines and 4,096 bytes per line" (ftl `cross-limited` line 3643).
- [ ] 17-269 Cross-repo "Read only" pill and "Locate file diff" action (en-cross-search.png top bar; ftl `cross-read-only` line 3590, `cross-locate-file` line 3695).
- [ ] 17-270 Cross-repo "Apply scope" and "Restore" (ftl `cross-apply` line 3637, `cross-revert` line 3638).

### 3.18 Interaction and state rules (from the performance spec)
- [ ] 17-271 Selection moves immediately; the old content stays with its title, count and actions disabled; related content replaces together (docs/interaction-performance.md:19).
- [ ] 17-272 First visit with no snapshot: neutral placeholder; never show another repo's content under the new name; never show "empty" before a successful read (docs/interaction-performance.md:20, 22).
- [ ] 17-273 Return visit: restore the worktree's own snapshot, selection and scroll; recheck in the background; keep menus, folder expansion, checked items and drafts when data is unchanged (docs/interaction-performance.md:21).
- [ ] 17-274 Slow read shows progress only after a noticeable delay; failures are explained with recovery; empty only after success (docs/interaction-performance.md:22, 24).
- [ ] 17-275 Writes always re-verify the target, index, file and selected hunks before staging, reverting or committing; the same checks apply to mouse, menu and keyboard (docs/interaction-performance.md:28).
- [ ] 17-276 Stale results never overwrite a newer selection: a later selection takes precedence over a pending preview (docs/interaction-performance_ZH.md:57 and docs/interaction-performance.md:57).
- [ ] 17-277 Cached counts (Commit, Stash) stay steady while validating and clear only when a clean state is confirmed (docs/interaction-performance.md:32, 34).
- [ ] 17-278 Actions during validation do not open: Cherry-pick and new branch buttons must not open during validation or after a failed state read (docs/interaction-performance.md:34).

Feature count in this checklist: 278 items (17-001 to 17-278).

