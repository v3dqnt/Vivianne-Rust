# Rewriting the interface in TypeScript on GPUIX

Status: **draft, not approved.** Nothing of the new app is built. The trial (phase 1) ran on 2026-12-04; see §12.

## 1. What and why

Replace the screens built on `gpui-kit` with a TypeScript (React) interface drawn by [GPUIX](https://gpuix.dev/).
The Rust core stays. The reason given: `gpui-kit` is not working out.

**Decided by the owner**

- GPUIX, with the interface written in TypeScript.
- **Switch all at once.** The new app replaces the old one in one step; the two are not kept in step.

## 2. Goals and non-goals

Goals:

- Every screen and action the current app has, in the new one, before the switch.
- No product logic in TypeScript: it draws, and asks Rust to do things.
- Windows first, since it is the machine the work is checked on.

Not in this move: new features, the Local models tab being finished, a web build, auto-update.

## 3. What GPUIX gives and lacks

From its documentation on 2026-12-04. What was tried on this computer is in §12.

| Has | Lacks |
|---|---|
| `div`, `text`, flexbox-style layout, hover and focus styles | A canvas element (planned) |
| `<markdown>`, `<code>`, `<diff>` with highlighting | A terminal element |
| Text selection across elements, find and highlight | More than one window |
| `<virtual-list>` that follows new messages | App-declared menus |
| `<input>`, `<textarea>` with IME, undo, clipboard | A Linux test renderer |
| Headless Select, Combobox, Tooltip, Dialog | |
| A test renderer with screenshots on Windows and macOS | |

It is pre-1.0, Apache-2.0, ships a prebuilt native binary through npm, and draws with a fork of GPUI. A problem in
the engine itself would therefore remain.

## 4. Size of the job

| Area (crate) | Lines of Rust | What it is |
|---|---|---|
| `ui-settings` | 13,000 | Settings pages |
| `ui-chat` | 8,500 | Transcript, composer, tool calls, cards, runs |
| `ui-panels` | 6,200 | Files, changes, history, terminal, browser, debugger, trace, activity |
| `ui-git` | 4,900 | Source control, pull requests, issues, reviews |
| `ui-base` | 4,800 | Theme, shortcuts, saved appearance, service startup, pairing |
| `ui-explore` | 3,200 | Shared projects |
| `shell` | 3,100 | Window, sidebar, workspace switcher, navigation |
| `ui-usage` | 1,600 | Usage tables and graphs |
| `ui-home`, `ui-characters`, `ui-signin` | 2,000 | Home, characters, sign-in |

About 47,000 lines in total. The UI crates also call about 260 distinct backend items (counted per crate), and a
good deal of logic lives inside them. Line counts are from the `tool-fixes` checkout, including uncommitted work.

## 5. How TypeScript reaches Rust: a native add-on

**Decided by the owner:** Vivianne's Rust is built as a `napi-rs` add-on and loaded into Bun beside `@gpuix/native`.
The other way considered was a separate Rust process talking over a local pipe. It would have kept the window open
through a Rust crash; the add-on has fewer hops and one process to start and ship.

- `crates/host` owns the app's logic and knows nothing about JavaScript, so it is tested with Cargo alone.
- `crates/addon` is a thin layer of bindings over it: no logic of its own.
- TypeScript types are generated from the Rust bindings, so the two cannot drift.
- Calls that wait are async and run on the add-on's own Tokio runtime; none blocks the drawing thread.
- Streams (replies, reasoning, terminal screens, progress) come back through threadsafe callbacks, batched, so a fast
  reply does not flood React.
- Every binding catches panics and returns them as errors. This does not save the window from an abort, a stack
  overflow or a fault in native code.
- One build of the add-on per platform.

**This program is no longer our own executable.** Some code starts itself again through `current_exe()`, which would
now be Bun or the packaged app:

- The Windows sandbox runner (`crates/sandbox/src/runner.rs`). Ship a small helper program and name it with
  `use_helper`. Until then confined commands are refused, not run unconfined.
- The sandbox's list of protected programs (`crates/sandbox/src/windows/mod.rs`) must cover the real app and helper.
- The local bridge and putting `viv` on a machine (`crates/remote/src/bridge.rs`, `install.rs`) must be given the
  path of a `viv` program.

## 6. Layout

```
crates/host/     Rust: the app's logic (new)
crates/addon/    Rust: napi-rs bindings over it (new)
app/             TypeScript: the interface (new)
  src/bridge/    loading the add-on, generated types
  src/ui/        shared controls and theme
  src/screens/   one folder per area
```

Every new folder gets a README. Files stay at 600 lines or fewer.

## 7. Phases

Work happens on a new branch. The current app on the existing branches stays as it is until the switch.

### Phase 0: save the current work

`tool-fixes` holds about 200 changed or new files, none committed. Commit them (on the owner's yes) so the new branch
starts from them. Test builds there last failed with compiler errors that looked like stale build files; confirm
with a clean build.

### Phase 1: trial (throwaway, needs a yes to download packages)

One screen that answers, on Windows:

1. Does the prebuilt GPUIX binary open a window?
2. Does a small Rust add-on load in Bun beside GPUIX, and can it stream into the window from its own runtime? Does it
   still work in the compiled single-file app?
3. Does markdown streamed from Rust scroll smoothly in a `<virtual-list>`?
4. Does the message box handle IME, Enter to send and Shift+Enter for a new line?
5. Can a terminal be drawn from screen lines sent by Rust, fast enough?
6. Does General Sans load from `~/.viv/fonts/` (it stays out of the repository)?
7. Do light and dark follow the system, and does a dropdown layer correctly?

**Stop here if 1, 2 or 3 fails.** None of them did (§12).

### Phase 2: the host

The implementation plan is [gpuix-host.md](gpuix-host.md).

Move logic out of the UI crates into `crates/host`, with tests: service startup (`ui-base/backend.rs`), chat runs
(`ui-chat/session.rs`), settings saving and provider state (`ui-settings`), usage gathering, git and projects calls,
shortcuts and saved appearance. Done when every action a screen needs is a tested function with a binding, and the sandbox helper exists.

### Phase 3: the foundation of the interface

The add-on, generated types, theme (from `DESIGN.md`), shared controls (button, switch, select, dialog, tooltip,
list rows), keyboard shortcuts, window layout and navigation, the test setup.

### Phase 4: screens, in this order

| Order | Screen | Done when |
|---|---|---|
| 1 | Chat: transcript, composer, tool calls, approvals, cards | A real conversation runs start to finish, with attachments, `@` and `/` |
| 2 | Sidebar, workspaces, home, machines | Switching projects and threads works |
| 3 | Settings (all pages) | Each control saves and changes behaviour |
| 4 | Panels: files, changes, history, terminal, browser, debugger, trace, activity | Each shows real data |
| 5 | Source control, pull requests, issues, reviews | Merge and review work against a test repository |
| 6 | Usage, with graphs | Real figures; graphs drawn as SVG images |
| 7 | Shared projects, pairing, characters, sign-in | Sign-in is a screen in the main window |

Before each screen, list what the old one does; that list is its test.

### Phase 5: the switch

Compare every screen against the lists. Package for Windows. Delete `shell` and the `ui-*` crates and
`vendor/gpui-component`. Update `docs/architecture.md`, `scripts/check-boundaries.sh`, CI and the READMEs. Merge as
one change.

## 8. Working around the gaps

| Gap | Approach |
|---|---|
| No canvas | Graphs and charts built as SVG and shown with `<img>` |
| No terminal | Rust keeps the terminal state (as now) and sends screen lines; TypeScript draws runs of monospace text |
| One window | The sign-in window becomes a screen |
| No app menus | Menus drawn in the window |
| Pre-1.0 | Pin exact versions, commit the lockfile |

## 9. Rules that still apply

- A new decision record replaces ADR 0002 and 0016 (all native Rust; pinned GPUI in `shell`).
- Keys typed in Settings go straight to Rust and the system keychain; never logged or kept in TypeScript state
  (R4.8). Telemetry carries no email.
- New settings and fields are listed in `docs/cli-shape.md` (R5.1).
- Tests use a temporary home, never the real `~/.viv` (R7.3); fixes land with tests (R7.1).
- No downloads while the app runs unless the person asks and the checksum is checked (R4.7).

## 10. Risks

- **Switching all at once** means no working new app until the last screen is done, and anything changed in the old
  app meanwhile has to be repeated. Keep the old app to fixes only.
- GPUIX may not behave on Windows as documented; the trial exists for this.
- A pre-1.0 library can break between versions.
- A crash in Rust can take the whole app down.
- Two native add-ons in one process (GPUIX and ours) is untested here; the trial checks it.
- The host (phase 2) is likely the largest piece, and shows nothing on screen while it is built.
- Two toolchains (Cargo and Bun) to build, test and ship.

No time estimate is given: it would be a guess until the trial and the host inventory are done.

## 11. Open

1. May the current work be committed on `tool-fixes`?
2. Do the findings in §12 allow going on to phase 2? Screen readers (below) is the one to weigh.

## 12. Trial results (2026-12-04)

Windows 11, Bun 1.3.5, `@gpuix/react` and `@gpuix/native` 0.11.0, React 19.3.1, `napi` 2.16.17. The npm packages
were downloaded (85 MB installed); the Rust crates were already on this computer. The trial code was throwaway and is
not in the repository. A 60 Hz frame is 16.7 ms.

| Question | Result |
|---|---|
| 1. Window | Passed. First paint after about 1.2 to 1.8 s |
| 2. Add-on, streaming, single file | Passed, with a packaging step (below) |
| 3. Streamed markdown in `<virtual-list>` | Passed by frame times. Not scrolled by hand |
| 4. Message box | Enter sends and Shift+Enter adds a line. **IME not tested**: it needs a person |
| 5. Terminal from Rust screen lines | Passed with 40 rows of 3 coloured runs, which is simpler than a real terminal |
| 6. General Sans | Loads, with two pitfalls (below) |
| 7. Dropdown, light and dark | The dropdown layers correctly. No way to read the system's appearance was found |

Drawing time, with 2,000 tokens sent 5 ms apart under 500 markdown messages, and 300 terminal screens at about 60 Hz:

| Run | 90th percentile | 99th percentile | Worst |
|---|---|---|---|
| Replies, from source | 10.5 ms | 14.2 ms | 21.9 ms |
| Terminal, from source | 11.0 ms | 16.0 ms | 22.5 ms |
| Replies, single file | 10.3 ms | 13.7 ms | 23.3 ms |
| Terminal, single file | 13.0 ms | 26.4 ms | 38.2 ms |

Each is one run, and these streams were not batched. A message reached TypeScript in under 2 ms typically and about
25 to 28 ms at the 99th percentile.

**The add-on**

- A call with 4 KB each way took 0.002 ms typically; with 1 MB, 0.8 ms (4 ms at the 99th percentile).
- It streamed from its own Tokio runtime into the window through a threadsafe callback.
- A panic in a direct call marked `catch_unwind` came back as a JavaScript error and the process carried on. A panic
  in a background task was not tried.

**The single file**

- Plain `bun build --compile` leaves GPUIX's native file out: its loader finds it in a way the bundler does not follow.
  The program then fails to start anywhere `node_modules` is missing.
- What worked: a first imported module that embeds the file (`import path from '...node' with { type: 'file' }`) and
  sets `NAPI_RS_NATIVE_LIBRARY_PATH` to it. The add-on is embedded without help.
- The result was 141 MB (Bun 116, GPUIX 23, the trial add-on 0.6). The real add-on will be far larger.
- It ran with the original `node_modules` and add-on hidden. It was not tried on a clean computer.

**Things to design around**

- **Screen readers:** `<markdown>` and `<code>` do not appear in Windows UI Automation, so replies and code would not be
  read. Plain text, inputs and elements given a `role` do appear.
- Enter on a `div` with `role="button"` did not press it in the test renderer; use the library's button.
- Register the Regular weight of a font first, before drawing. Otherwise everything looked bold.
- `<markdown>` ignores an inherited `fontFamily`; set it in its `theme`.
- Following the system's light or dark setting would have to come from Rust.
- Several values inside one `<text>` were drawn on separate lines.
