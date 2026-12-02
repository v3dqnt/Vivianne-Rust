# UI accessibility enhancement plan

Every control in the app should answer the person at once, say what it is without relying on colour, and be reachable without a mouse. This plan lists what an audit of `crates/shell/src` found against those rules, in the order to fix it. It follows the "natural interactions", menu, tab, tooltip and dialog guidance of Modern Web Guidance (a web source, so each rule is translated to GPUI below).

Written on 2026-12-02 from a read-only audit by a Haiku subagent. Items marked *likely* were judged from `vendor/gpui-component` (`gpui_kit` is an external crate) and need a check in the running app.

## The rules, in GPUI terms

1. **Every control gives feedback**: pointer, a lift on hover, a deeper step while pressed, and a visible ring on keyboard focus. Each state looks different.
2. **Nothing depends on colour alone**: an error, a selected tab, a failing count and a busy row each also carry a word, an icon or a shape.
3. **Every action is reachable by keyboard**: Tab reaches it, Enter or Space acts, Escape closes what opened, focus returns to the trigger.
4. **Icon-only controls are named**: a tooltip says what they do. A control that is off says why, in view.
5. **Destructive actions confirm first**: the danger is visible before the click, and Cancel is the default.
6. **Busy, empty and failed are three different states**: a bare spinner, an empty list and an error never look alike. A failure is never shown as "nothing here".
7. **Essential text is not dim text**: status, errors and counts use the full ink colour; the muted colour is for decoration.
8. **Motion is optional**: nothing needed to understand the screen depends on an animation.

## Stage 1: small and safe (one commit each, each with a test where the code has logic)

| # | Where | Change |
|---|---|---|
| 1 | `chat/controls.rs:74-77` and its callers (Full access, agent teamwork, delete task, clear ended tasks, leave or publish project) | Destructive confirmations go through `settings::confirm` with the danger style, and Cancel is the default. |
| 2 | `settings/pages/machines.rs:122` | A machine error uses the danger colour, an icon and the word "Error", not `muted`. |
| 3 | `chat/composer/view.rs:113-117`, `explore/list.rs:234-238`, `home/mod.rs:175-178` | Tooltips on the unquote, search and new-project buttons; the disabled one says why. |
| 4 | `git/hub/mod.rs:57-61`, `git/mod.rs:704` | "Loading…" and "Reading the repository…" next to the bare spinners. |
| 5 | `app/sidebar.rs:163-167` | A working chat row says "Working…" (tooltip and accessible label), not only a spinner. |
| 6 | `git/hub/prs.rs:64`, `git/hub/issues.rs:50` | Keep the repository lookup's error and show it by the header; a failed lookup is not "no repository". |
| 7 | `git/mod.rs:604` | Tab counts use the full ink colour; the Actions badge says "3 failing", not only red. |
| 8 | `settings/widgets.rs:363-377` | `toggle()` shows "On" or "Off" beside the switch. |
| 9 | every row that has a hover style (about 19) | `.active(theme::pressed)`: a deeper surface step while pressed, one shared function in `theme`. |

## Done on 2026-12-02 (Stage 1, items 1-5 in part, 7, 8, 9)

Cancel is the first and default choice of every confirmation (`ui-base/src/confirm.rs`, tested); a machine error reads "Error: ..." in the danger colour (`widgets::error_text`); the unquote, search and new-project buttons have tooltips; the GitHub and Git spinners say what they wait for; tab counts use the full ink colour; `toggle()` says On or Off; the 12 clickable rows that had a hover style also have a pressed style (`theme::pressed`).

Not yet: the "Working…" label on busy sidebar rows, keeping the repository lookup's error (item 6), the "3 failing" label on the Actions badge, and the destructive confirmations' danger styling (the native prompt has no danger variant; only the safer default was done). Stages 2 and 3 are untouched.

## Stage 2: structure

| # | Where | Change |
|---|---|---|
| 10 | `chat/transcript.rs:152-170` | A typed notice (`Notice::Error`, `Warning`, `Info`) with an icon and a label, replacing severity read from the start of the text. |
| 11 | `settings/widgets.rs:140-160` | `field_input` and `field_number` get an error slot, shown under the field after the person leaves it, in words. |
| 12 | `git/hub/pr_detail.rs:201-207`, `explore/list.rs:199,241` | Selected PR tab gets an underline or weight, not only a tint; category chips scroll in one row instead of wrapping. |
| 13 | `git/mod.rs:547-590` | The Git tabs get one row that scrolls or overflows (never wraps), with a tab count badge that reads in words. |
| 14 | `notify.rs:55-65` | Off Windows, a finished reply or a waiting approval still shows outside the window (title or badge change as the floor). |

## Stage 3: keyboard and focus (the large one)

- About 48 clickable `div`s are not buttons and have no tab stop (`app/sidebar.rs`, `app/switcher.rs`, `git/changes.rs`, `git/mod.rs`, `panels/trace.rs`, `panels/history.rs`, `git/ui.rs`, `settings/pages/account_profile.rs`, `panels/debugger.rs`, `git/hub/pr_detail.rs`).
- One shared way to make a row focusable: a `FocusHandle`, Enter and Space to act, a focus ring from the theme (3:1 against the surface), and Up and Down between rows of a list. Built once in `theme` or a small `ui` module, then used by those files; not copied into each.
- The Git tab row and the PR tabs get Left and Right between tabs (or move to the `TabBar` the explore pages already use).
- `app/banner.rs:104` uses `on_mouse_down` with no keyboard path: make it a button or an action.
- Only the sidebar and terminal toggles are bound globally (`main.rs:57-58`): add the shared list and tab keys.

## Checks

- A test for each piece of logic (the confirm default, the notice type, the error slot, the on/off text).
- Run the release app and look at each changed screen in light and dark; press Tab through one screen of each kind.
- Not yet verified: whether the Windows prompt in `chat::confirm` treats Escape as Cancel, and how gpui-kit's `TabBar` behaves with the keyboard.

## Not planned

- Screen-reader exposure beyond what GPUI offers. GPUI's accessibility support is limited, so labels and focus order come first, and this plan makes no screen-reader claim.
- A reduced-motion setting: the app has few animations (spinners); revisit if more are added.

## Motion pass (the `animate` method, applied to the app)

Method: each motion must pass a gate. Done 100+ times a day or started from the keyboard: no animation. Otherwise it needs one named purpose (feedback, spatial consistency, state indication, preventing a jarring change). A loop that runs when nothing is happening is a cost, not a purpose. Durations stay under 300 ms, easing is ease-out for things entering, and reduced motion means gentler, not none. Audit by a Haiku subagent; it read the nearest copy of gpui-kit (`vendor/gpui-component`) because the exact crate the app imports is external, so each *gpui-kit* item needs a check against 0.9.1. The app was not run.

| # | What moves | Verdict | Change |
|---|---|---|---|
| M1 | Spinner, 0.8 s forever, on every running tool call, running sidebar thread and loading state | Keep (state indication) | Show a static icon plus the word when reduce-motion is on. Add the word "Running…" where there is none. |
| M2 | Tooltip fade and 4 px slide, 200 ms slide between tooltips (gpui-kit) | Remove | Shown on every hover and keyboard focus, 100+ times a day. Show instantly. Needs an option in gpui-kit or a local wrapper. |
| M3 | Tab label crossfade, 200 ms (gpui-kit), Home and Git tabs | Remove | The content swaps instantly, so the fade lags behind it. Needs the same. |
| M4 | "Jump to bottom" and edge fade in the transcript, 200 ms each | Keep, shorter | 120 ms in, none out. |
| M5 | Popover and menu enter, 150 ms (gpui-kit) | Change | 0 ms when opened by key; keep 150 ms ease-out from the trigger for the mouse. |
| M6 | Settings sheet slide, 150 ms | Keep | Rare. |
| M7 | Character animation loop in Settings, Characters | Change | One cycle, and pause when the page is not visible. Confirm it stops when the page closes. |
| M8 | Content that teleports: a loaded list replacing its spinner, the sidebar close button snapping to a spinner, a tool's "Running…" flipping to its result | Change | 120 ms fade; skeletons only for loads over about 300 ms. |
| M9 | **The app reads no reduce-motion setting** | Add | Read Windows `SPI_GETCLIENTAREAANIMATION` at start (and on change) into one global flag in `ui-base`; every duration above reads it. This is the one item that makes the others obey the person. |

Work that is not motion but burns battery, found on the way:
- Home polls machines every second for as long as the view lives, even with the Machines tab hidden (`ui-home/src/lib.rs:100-117`). Poll only while the tab is selected.
- About ten panels poll every 0.5 to 5 s and never stop when the window is not focused (performance, activity, trace, debugger, history, Git status, changes, Actions, `ui-chat/src/run.rs`, `app/requests.rs`, `pair/view.rs`). One shared "window is active" flag, read by each loop.
- Continuous redraw (`app/mod.rs:480`) is off by default, and once turned on from the Performance panel it never turns itself off. Switch it off when the window loses focus.

## Worst-case data pass (the `break-ui` method, applied to the app)

Method: for every value a screen renders, use the longest value the data layer accepts, or a plausible real one; never random text. Report first, then fix what is chosen. A worst-case dataset belongs behind a dev-only switch, so the same screens can be flipped between demo and worst case. Audit by a Haiku subagent from the code, not from screenshots; the app was not run.

**What breaks** (worst first):

| # | Sev | Where | Worst case | What happens | Fix |
|---|---|---|---|---|---|
| B1 | Broken | Sidebar, saved thread titles (`shell/src/app/sidebar.rs:207`) | A title that holds a pasted key, or is 400 characters long | Shown raw: neither the 28-character cap nor the secret masking that open threads get. A secret appears on screen. | Pass saved titles through the same title helper. |
| B2 | Broken | Git, GitHub lists (`ui-git/src/hub/*.rs`, `status.rs`) | A repo with 300 PRs and 800 issues | Silent caps (50, 60, 30, 100); the open-PR count stops at 100 and the open-issue count (repo count minus PRs) is wrong. No "more" note. | Say "showing first N"; use `open_issues_count` and the `Link` header for counts. |
| B3 | Broken | Git error text (`ui-git/src/lib.rs:431`) | A 3-line GitHub error | Cut to one line at 360 px; the reason is lost. | Wrap to 3 lines, full text in a tooltip. |
| B4 | Broken | Chat errors (`ui-chat/src/session.rs:603`) | A 600-character provider error | Cut at 200 characters with no ellipsis and no way to see the rest. | Show the full text in a wrapping notice. |
| B5 | Ugly | Home, Machines thread rows (`ui-home/src/machines.rs:193-203`) | A 120-character thread title | The title pushes the state text off the row. | `flex_1`, `min_w(0)`, `truncate` on the title and the machine label. |
| B6 | Ugly | Home project list and path (`ui-home/src/lib.rs:196-273`) | A project named after a long repo; a Windows path with no spaces | Names are not truncated in the 240 px column; the path does not wrap and overflows. | Truncate both, full value in a tooltip. |
| B7 | Ugly | Chat tool header (`ui-chat/src/toolcalls/mod.rs:50-58`) | A 200-character path or command | Clipped mid-letter, no ellipsis. | `.truncate()`. |
| B8 | Ugly | Trace and Skills (`ui-panels/src/trace.rs:447,450`, `ui-settings/src/pages/skills.rs:137`) | One file | "1 files", "1 images". | Use `plural()` (already in `ui-chat/src/toolcalls/mod.rs:135`). |
| B9 | Ugly | Tool body size (`toolcalls/mod.rs:372`) | 1 byte; 1,048,576 bytes | "1 bytes"; "1048576 bytes". | Reuse the byte formatter in `composer/attachments.rs:38`. |
| B10 | Ugly | History times (`ui-panels/src/history.rs:71-79`) | A commit 400 days old; a clock a minute ahead | "400d ago"; the future is clamped to "just now". | Reuse `tools/src/git/time.rs` `ago()`, which falls back to a date. |
| B11 | Ugly | Git avatars (`ui-git/src/page.rs:67-80`) | An author with an empty name or an emoji first | A blank circle or a broken character. | First grapheme, `?` when empty. Settings initials (`profile.rs:189`) can yield a lone combining mark. |
| B12 | Fragile | Sidebar (`sidebar.rs:117-156`) | 60 open threads; a project with none | Open threads are not capped; no empty state. | Cap with "N more"; an empty-state line. |
| B13 | Fragile | Unbounded lists | 2,000 explore members; 500 Home threads; a release with a long body; a PR with many comments | Rendered in full, no virtualization. | Cap with "N more", or `uniform_list`. |
| B14 | Fragile | Actions job log (`hub/actions.rs:420`) | A 20,000-line log | Only the last 400 lines are kept, with no note saying so. | Say "last 400 lines" and offer the full log. |
| B15 | Fragile | Empty states | A project with no threads; no members | Missing in Home project detail and the sidebar (present for releases, PRs, machines). | One line that says what to do next. |

**Decisions for you:**
- Truncate or wrap thread titles in Home rows? Recommend truncate with a tooltip (secondary text, the start carries the meaning).
- Paginate the GitHub lists, or show "first N, open on GitHub"? Recommend the note first (one line each), pagination later.
- Cap long lists or virtualize? Recommend capping with "N more" (simple, and the data layer already caps several).

**What held up:** Explore list rows truncate correctly (`ui-explore/src/list.rs`), the "No threads", "No releases yet." and "No open pull requests." states exist, open thread titles are capped and masked, display names are capped at 60, and the transcript's tool body has a fixed height.

**Limits to build the worst case from:** thread title 28; saved chats 40; machine threads 30, activity tail 1,200 characters; changes view 1,500 lines; job log 400 lines; tool body 260 px; dock files 12; attachment 64 KB; file preview 256 KB; schedule title 120; display name 60; notification body 200; slug 48; GitHub page sizes 30 to 100.

**The switch:** `ui-base/src/demo.rs` today holds only an offline chat provider (`VIV_DEMO=1`), and no project, thread, PR, issue or machine data. A `VIV_WORST_CASE=1` fixture goes next to it, read at the data boundaries: the saved thread list (`app/mod.rs:399`), `projects::list` (Home and `app/pages.rs`), `Hub::global().views()` (Home machines) and the GitHub reads in `ui-git`. It is dev-only and never reaches a release build. Not yet built.
