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
