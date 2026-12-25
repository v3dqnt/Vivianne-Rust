# The Git client, phase by phase

One part is mapped, built and checked before the next is started. A phase is done when its map is complete, its features are ticked in `githalo/`, its tests pass, and its numbers are written here.

## What every phase keeps

- **Speed.** Nothing on the drawing path waits for git (R2.1). Opening a page is one git process where git can answer in one. A list draws only what is in sight, however long it is.
- **Safety.** Every read goes through `crates/git/src/run.rs`: a deadline, a size limit, a stop that ends everything git started, and no program that a repository names (R2.3, R2.4, R3.7, R4.4). Names and ids from the interface are checked before they reach git.
- **Writing.** From phase 2 on, anything that changes a repository goes through the permission front door (R4.1), and what cannot be undone asks first.
- **Checks.** Hostile and broken repositories are tests, not notes. Each suspicion about what the phase ports is proved or struck out.

## Phases

| | Phase | Maps | State |
| --- | --- | --- | --- |
| 1 | History, the core: the commits, their graph, search, one commit, its diffs; the one Git tab | 01, 02 (graph, refs) | built |
| 1b | History, the rest: columns and what they show, resizing, the changed files as a tree, choosing text in a diff, a faster diff | 01, 02 (dock, preview, refs, columns, file changes) | next |
| 2 | Commit: staging by file, block and line, the message, amend, undo | 04, 13 | |
| 3 | Branches, tags, remotes: create, switch, delete, fetch, pull, push; the branch sidebar | 05, 07, 14, 03 (remotes, tags) | |
| 4 | Stash, shelf, worktrees | 09, 13 | |
| 5 | Merge, rebase, cherry-pick, revert, reset; conflicts; choosing several commits | 02 (rebase, cherry-pick), 09, 01 (several commits) | |
| 6 | A repository's files at a commit, a file's history and blame, comparing any two versions | 08, 14, 02 (snapshot) | |
| 7 | Previews: images, spreadsheets, Markdown in a diff | 10 | |
| 8 | Several repositories: groups, search across them, clone and init | 02 (cross search), 03, 05, 11 | |
| 9 | Preferences, keys, WSL, proxies | 03, 06, 12 | |
| 10 | Reviews and Issues in the client's own layout; Changes folded into phase 2's page | ours-1 | |

Not taken over: GitHalo's updater, packaging, window and translations. Vivianne has its own.

## Which phase each mapped feature belongs to

A feature not ticked in its map is still to build, in the phase named here.

| Features | Phase |
| --- | --- |
| 01-001 to 01-066, 01-074 to 01-136, but for the ones below | 1b |
| 01-057, 01-067 to 01-073 (several commits) | 5 |
| 01-058 (a branch from a commit), 01-064, 01-065 | 3 |
| 01-004, 01-122, 01-123 (staging, stash and shelf from here) | 2 and 4 |
| 01-005, 01-099, 01-100 | 6 |
| 01-103 | 7 |
| 01-015 | 8 |
| 02-001 to 02-018, 02-030 to 02-073 | 1b |
| 02-020 to 02-029, 02-075 to 02-087 | 6 |
| 02-090 to 02-134 | 5, but 02-101 and 02-102 in 3 |
| 02-140 to 02-168 | 8 |
| 03: remotes and tags 3; clone, init and groups 8; preferences 9; the updater is not taken over | split when 3 starts |
| 04, 13 | 2, but stash and shelf in 4 and conflicts in 5 |
| 05 | 8, but the branch parts in 3 |
| 06 | 9; the window, menus and updater are Vivianne's own |
| 07-001 to 07-160 | 3 |
| 07-161 to 07-222 | 5 |
| 08 | 6 |
| 09-001 to 09-030 | Vivianne's own parts are used |
| 09-031 to 09-066 | 5 |
| 09-067 to 09-131 | 4 |
| 10 | 7 |
| 11 | read in 8 |
| 12 | 9 (WSL, proxies); packaging, updates and translations are not taken over |
| 14 | 3 (refs, remotes), 4 (worktrees), 6 (files), 8 (the list of repositories) |
| 15, 16 | the checks of the phase each test belongs to |
| 17 | read against the finished client in 9 |

## Phase 1: measured

This machine, release add-on. "Big" is a made repository of 45,061 commits with many merges. Where there are two numbers they are medians of two runs, since the machine's other work moves them. Git itself takes about 47 ms to start here, so no reading can take much less.

| | Before (Changes, history) | Now (Git, History) |
| --- | --- | --- |
| Open, Vivianne's repository | 1399 ms | 53 to 81 ms |
| Open, big | 1235 ms | 59 to 84 ms |
| Look for changes, Vivianne's repository | 423 ms | 42 to 54 ms |
| Look for changes, big | 233 ms | 50 to 57 ms |
| Commits that can be reached | the latest 48 to 50 | all |
| 2000 more commits, big | not possible | 98 to 134 ms |
| Search 45,061 loaded commits | not possible | 6 to 10 ms |
| 50 rows handed to the page | | 0.1 to 0.2 ms |
| One commit's details; one diff | not measured | 38 to 63 ms; 39 to 50 ms |

**Scrolling all 45,061 commits**, offscreen at 1536 by 845, one wheel step at a time. The step and the frame it draws take 4.2 to 6.5 ms at the median and 7.0 to 8.9 ms at the 95th percentile; the harness then draws again, for 2.4 to 3.5 ms more. The worst whole step was 15 to 29 ms. The limit is 6.9 ms (R2.1): the usual frame keeps it and about one in twenty does not. Not measured in the running app.

**A long diff** (14,000 lines) held the window for 7.8 s, on Changes and Reviews too, since they share it. It now holds it for 0.2 s, and only makes the rows near the ones in sight. Its scrolling went from 87 ms a frame to 26 ms, which is **still over the limit**: each coloured word is an element of its own. That is the first thing in 1b. One line of 400,000 characters draws in 5 ms.

## Phase 1: the maps' suspicions

GitHalo's own suspected faults, held against what was ported.

| Suspicion | Here |
| --- | --- |
| 01 S5, S9: a long diff kept twice, or replaced by a message | the first 512 KiB is shown and says it is cut |
| 01 S15: search prepares its words again for every commit | each commit's words are still lowered on each search; 6 to 10 ms for 45,061 |
| 01 S17: marks that turn the direction of writing disguise a name | **was true of commit messages and file names; fixed**. Still open inside a diff's code: 1b, with showing hidden characters |
| 01 S18: a path in quotes is misread | git is told not to quote accented names; tested with `é ü.ts` |
| 01 S20: diffs are prepared where the window is drawn | **was true, 7.8 s; now 0.2 s** (above) |
| 02-1, 02-2: the store of drawn curves fills up | not ported: a curve is made once for each width |
| 02-3, 02-4: the graph's memory and time grow with its lanes | 12 lanes at most are kept for a row; tested with 200 open lanes |
| 02-14: an id shorter than its short form | ids are checked to be 40 or 64 long |
| 01 S7, S13, S21, S22; 02-20 | about its drawing or translations: not ported |
| 01 S1, S2, S16, S23; 02-8, 02-9, 02-17 to 02-19, 02-23 | several commits, cherry-pick and rebase: checked in 5 |
| 01 S3, S4, S6, S8, S10, S12, S19; 02-7 | choosing text, the file tree and the columns: checked in 1b |
| 01 S11: tag markers | checked in 3 |
| 02-5, 02-6, 02-10 to 02-12 | open files and a commit's tree: checked in 6 |
| 02-13, 02-15, 02-16, 02-21, 02-22 | search across repositories: checked in 8 |

## Decisions to make

- Phase 2: whether committing from the client runs the repository's own hooks. Reading never does. A hook is a program the repository names, so running one needs a yes that says so.
