# The app's host crate (phase 2 of the GPUIX move) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Put the app's logic in `crates/host`, with no drawing code in it, so both the old screens and the new
TypeScript interface stand on the same tested Rust.

**Architecture:** Logic is **moved**, not copied. The old UI crates depend on `vivianne-host` and re-export what moved,
so the old app keeps working and its tests check each move. `crates/addon` is a thin `napi-rs` layer over the host.

**Tech Stack:** Rust 1.96 workspace, Tokio, serde, `napi` 2.16.17 / `napi-derive` 2.16.13 / `napi-build` 2.6.0, Bun 1.3.5.

**Spec:** [gpuix-ui.md](gpuix-ui.md), §5, §7 (phase 2) and §12.

This plan covers the foundation and **chat**, the first screen. Each other area gets its own plan, written when the
one before it is done (last section).

## What the inventory found

Counted on 2026-12-04 in the `tool-fixes` checkout. "Free of drawing" means the file does not mention GPUI; the count
is a text match, so treat it as close, not exact. Test files are not counted.

| Crate | Free of drawing | Mixed with drawing | Main logic files that can move |
|---|---|---|---|
| `ui-chat` | 2,920 | 5,188 | `session`, `items`, `toolcalls/parse`, `own_tools`, `agent_setup`, `cards/parse`, `cards/chart` |
| `ui-base` | 1,564 | 2,506 | `ui_state`, `appearance`, `layout_prefs`, `diff_prefs`, `notify`, `demo` |
| `ui-panels` | 1,151 | 5,016 | `terminal/{session,screen,keys}`, `files`, `git` |
| `ui-settings` | 1,136 | 10,263 | `values`, `profile`, `provider_state`, `defaults` |
| `ui-characters` | 570 | 278 | `render` |
| `ui-usage` | 427 | 1,085 | `report`, `format` |
| `ui-git` | 329 | 4,564 | `status`, `hub/logs` |
| `shell`, `ui-explore`, `ui-home`, `ui-signin` | 79 | 6,811 | almost nothing |

So about **8,200 lines can move nearly as they are**. The harder part is logic written inside views: the run loop in
`ui-chat/src/lib.rs` and the loading and saving inside the settings pages. That has to be pulled out and given tests.

## Before task 1 (needs the owner's yes)

- [ ] Run the checks in `AGENTS.md` (except `cargo fmt`) on `tool-fixes` from a clean build.
- [ ] Commit `tool-fixes` (about 200 files).
- [ ] Create branch `gpuix` from it. All tasks below happen there.

## Global Constraints

- `crates/host` has no `gpui`, `gpui-kit` or `napi` dependency.
- Allowed edges: `host` -> `core ai providers tools runtime memory multiplayer remote telemetry attachments projects
  hub-client`; `addon` -> `host`. Each new edge changes `scripts/check-boundaries.sh` and `docs/architecture.md` (R1.1).
- Files stay at 600 lines or fewer and every new folder has a `README.md` (R1.7).
- Tests use a temporary `VIV_HOME`, never the real `~/.viv` (R7.3). Tests that set it share one lock.
- No keys, email or plan in logs, telemetry or any type sent to the interface (R4.8).
- A moved file keeps its behaviour and its tests move with it. No new features.
- Never run `cargo fmt`; keep each file's line endings.
- Commit only when the owner has said commits are wanted.

## Review Focus

- A run's task dies (panics): the chat must stop "working" and accept the next message. (Task 4)
- The interface stops listening mid-run (reload, closed window): the run still finishes and is saved. (Task 4)
- A second send while a run works: it steers the run; it never starts a second writer. (Task 4)
- An old or damaged `viv-ui-state.json`: defaults are used, nothing crashes. (Task 2)
- The sandbox helper program is missing: confined commands are refused, never run unconfined. (Task 5)

---

### Task 1: The crate and the services

**Files:**
- Create: `crates/host/{Cargo.toml,README.md,src/README.md,src/lib.rs,src/services.rs}`
- Modify: `Cargo.toml` (members, `vivianne-host` workspace dependency), `scripts/check-boundaries.sh`,
  `docs/architecture.md`, `crates/README.md`, `crates/ui-base/{Cargo.toml,src/backend.rs}`

**Interfaces:**
- Produces: `vivianne_host::services::{Services, init, get, sync_machines, start_memory, start_dev_server, shutdown}`.
  `Services { pub events: Events, pub hub: Arc<Hub>, pub acp: Arc<Acp> }` with `fn handle(&self) -> &Handle`;
  `fn init(runtime: &tokio::runtime::Runtime)`; `fn get() -> Option<&'static Services>`; `async fn shutdown()`.
- `ui_base::backend` keeps `run`, `spawn` and `flush_on_quit`, and re-exports the rest with `Services as Backend`.

- [ ] **Step 1: Failing test** in `services.rs`:

```rust
#[test]
fn nothing_is_there_before_init_and_starting_a_dev_server_says_why() {
    assert!(get().is_none());
    assert_eq!(start_dev_server("a", ".", "x"), Err("The background services did not start.".to_owned()));
}
```

- [ ] **Step 2:** `cargo test -p vivianne-host` fails: the package does not exist.
- [ ] **Step 3:** Create the crate and move the non-GPUI parts of `ui-base/src/backend.rs`. `shutdown` does what
  `flush_on_quit` does today: stop dev servers, shut down MCP, flush usage. `pair::PairedProjects` moves with it
  (`ui-base/src/pair/projects.rs` -> `host/src/pairing.rs`).
- [ ] **Step 4:** `cargo test -p vivianne-host -p vivianne-ui-base` passes; `bash scripts/check-boundaries.sh` is clean.
- [ ] **Step 5:** Commit: `refactor(host): the app's services in their own crate`.

### Task 2: What the window remembers

**Files:**
- Create: `crates/host/src/saved/{mod.rs,README.md,ui_state.rs,appearance.rs,diff_prefs.rs,layout_prefs.rs}`
- Modify: the four files of the same name in `crates/ui-base/src/`

**Interfaces:**
- Produces: `vivianne_host::saved::{ui_state, appearance, diff_prefs, layout_prefs}` with today's public names
  (`ui_state::{State, ThreadControls, load}`, `appearance::{Appearance, Mode, Density, Visuals, Width, get}`).
- Anything in `appearance` that returns a size in pixels or reads `crate::theme` stays in `ui-base` as an extension
  trait `AppearanceLayout` on `Appearance`.

- [ ] **Step 1: Failing test** in `ui_state.rs`:

```rust
#[test]
fn a_damaged_or_older_file_reads_as_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("viv-ui-state.json");
    std::fs::write(&path, "{ not json").unwrap();
    assert_eq!(read_at(&path), State::default());
    std::fs::write(&path, r#"{"model":["a","b"],"appearance":{"visuals":"no-such"},"unknown":1}"#).unwrap();
    let state = read_at(&path);
    assert_eq!(state.model, Some(("a".to_owned(), "b".to_owned())));
    assert_eq!(state.appearance, appearance::Appearance::default());
}
```

- [ ] **Step 2:** Run `cargo test -p vivianne-host saved`: fails to compile.
- [ ] **Step 3:** Move the files and their tests; leave `pub use` lines in `ui-base`.
- [ ] **Step 4:** `cargo test -p vivianne-host -p vivianne-ui-base -p vivianne-ui-settings` passes.
- [ ] **Step 5:** Commit: `refactor(host): the saved interface state`.

### Task 3: The pieces of a chat

**Files:**
- Create: `crates/host/src/chat/{mod.rs,README.md,session.rs,turn.rs,harness.rs,items.rs,own_tools.rs,setup.rs,
  demo.rs,toolcalls.rs,usage.rs,text.rs,cards/mod.rs,cards/parse.rs,cards/chart.rs,cards/README.md}`
- Modify: `crates/ui-chat/src/{lib.rs,session.rs,items.rs,own_tools.rs,agent_setup.rs,thread_usage.rs}`,
  `crates/ui-chat/src/{toolcalls,cards}/`, `crates/ui-base/src/demo.rs`

**Interfaces:**
- Consumes: Task 1 `services::get`, Task 2 `saved::ui_state`.
- Produces: `chat::session::{ChatSession, Run, Finished}` (today's `Session` methods, unchanged);
  `chat::items::{Item, ToolItem, NoticeKind, Change, from_history, apply, answer_approval}`;
  `chat::setup::{Setup, new_session, agent_for, placeholder_agent}` and
  `chat::setup::agent_with(provider: Arc<dyn Provider>, model: &str, workspace: &Path) -> Agent`;
  `chat::demo::Demo`; `chat::text::shorten(text: &str, max: usize) -> String`.
- `Item`, `ToolItem` and `NoticeKind` derive `Serialize`; `Item` as `#[serde(tag = "kind", content = "value",
  rename_all = "snake_case")]`.
- `session.rs` is 947 lines: the watcher and usage recording go to `turn.rs`, the coding-agent turn to `harness.rs`.

- [ ] **Step 1: Failing test** in `items.rs`:

```rust
#[test]
fn an_item_reaches_the_interface_with_its_kind() {
    let value = serde_json::to_value(Item::User("hi".to_owned())).unwrap();
    assert_eq!(value, serde_json::json!({"kind": "user", "value": "hi"}));
}
```

- [ ] **Step 2:** Run `cargo test -p vivianne-host an_item_reaches`: fails to compile.
- [ ] **Step 3:** Move the files and their tests; `ui-chat` re-exports them under the old paths.
- [ ] **Step 4:** `cargo test -p vivianne-host -p vivianne-ui-chat` passes with no test lost: the two crates together
  run at least as many tests as `ui-chat` did before, plus one.
- [ ] **Step 5:** Commit: `refactor(host): the chat session and transcript`.

### Task 4: The chat itself

The run loop now lives in the view (`ui-chat/src/lib.rs` `send`, `steer`, `apply_events`, `finish`, `save`,
`ask_for_title`; `run.rs` `follow`). It becomes one object with no screen.

**Files:**
- Create: `crates/host/src/chat/{controller.rs,controller_tests.rs}`
- Modify: `crates/ui-chat/src/{lib.rs,run.rs}` to drive the controller

**Interfaces:**
- Consumes: Task 3.
- Produces:

```rust
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ChatUpdate {
    Reset(Vec<Item>),
    Appended(Item),
    Updated { index: usize, item: Item },
    Running(bool),
    Title(String),
}
pub struct Message { pub text: String, pub quotes: Vec<String>, pub attachments: Vec<PathBuf>, pub thinking: Thinking }
impl Chat {
    pub fn new(session: ChatSession, selection: Selection, workspace: PathBuf,
               updates: mpsc::UnboundedSender<ChatUpdate>) -> Arc<Self>;
    pub fn send(self: &Arc<Self>, message: Message);
    pub fn cancel(&self);
    pub fn answer(&self, id: &str, allow: bool) -> bool;
    pub fn restore(&self, saved: SavedThread);
    pub fn items(&self) -> Vec<Item>;
    pub fn is_running(&self) -> bool;
}
```

- Events that arrive together are applied together, at most once every 40 ms (today's `EVENT_BATCH_INTERVAL`).
- `compose_message` and `display_message` move from `ui-chat` to `chat/text.rs`.
- Not in this task: queued workflow steps, slash commands, model switching, undo, branch and context figures,
  notifications. Task 4b does those, one test each, in the order they appear in `ui-chat/src/lib.rs`.

- [ ] **Step 1: Failing test.** `finished(rx)` collects updates until `Running(false)`; `chat_with(provider)` builds a
  chat in a temporary home and workspace through `setup::agent_with`.

```rust
#[tokio::test(flavor = "multi_thread")]
async fn a_message_is_answered_and_the_thread_is_saved() {
    let (chat, mut rx, _home) = chat_with(Arc::new(Demo));
    chat.send(text("hi"));
    finished(&mut rx).await;
    let items = chat.items();
    assert_eq!(items[0], Item::User("hi".to_owned()));
    assert_eq!(items.iter().filter(|i| matches!(i, Item::Tool(_))).count(), 8);
    assert!(matches!(items.last(), Some(Item::Assistant(t)) if t.starts_with("That is the lay of the land")));
    assert!(!chat.is_running());
    assert_eq!(vivianne_runtime::store::load(&chat.thread_id()).unwrap().history[0].text, "hi");
}
```

  Add `pub fn thread_id(&self) -> String` to the interface above, and use the store's real load function.

- [ ] **Step 2:** `cargo test -p vivianne-host controller` fails to compile.
- [ ] **Step 3:** Write `Chat`. State sits behind one mutex; a task on the runtime drains the `Run`.
- [ ] **Step 4:** The test passes.
- [ ] **Step 5:** One red-then-green test each for the three Review Focus cases:
  - `a_run_whose_task_dies_leaves_the_chat_usable`: a provider whose `stream` panics. The last item is
    `Item::Alert(NoticeKind::Error, "The reply stopped unexpectedly. Your message was not kept; send it again.")`,
    `is_running()` is false, and a second `send` starts.
  - `a_run_finishes_and_saves_when_nobody_listens`: drop the receiver after `send`; the saved thread appears.
  - `a_second_send_while_running_steers`: both messages are `Item::User` and only one `Running(true)` was sent.
Changed while building: the old chat view keeps its own run loop until the switch. Putting it on `Chat` before task 4b
would drop queued steps, undo and notifications. Until then a fix to the loop has to be made in both.

Task 4b is built in `chat/controller/`, tested in `tests/chat/`. It also covers what the list left out: background
jobs waking an idle thread, going back to before a message, and approving a plan. Signing a coding agent in after a
failed turn is not in it yet.

- [ ] **Step 6 (deferred):** `ui-chat` uses `Chat`; `cargo test -p vivianne-ui-chat` passes; run the app with `VIV_DEMO=1` and a
  temporary `VIV_HOME` and send one message.
- [ ] **Step 7:** Commit: `refactor(host): the run loop out of the chat view`.

### Task 5: The add-on

Needs the owner's yes for any new download. `napi` was already on this computer for the trial; `ts-rs`, which would
generate the TypeScript types from the Rust ones, is not.

**Files:**
- Create: `crates/addon/{Cargo.toml,build.rs,README.md,src/README.md,src/lib.rs,src/chat.rs}`
- Create: `app/{README.md,package.json,tsconfig.json}`, `app/src/bridge/{README.md,index.ts,chat.test.ts,types/}`
- Modify: `crates/tools/src/confinement.rs`, boundaries, architecture

**Interfaces:**
- Consumes: Tasks 1 and 4.
- Produces, in TypeScript: `start(helperPath: string): void`;
  `openChat(workspace: string, onUpdates: (json: string) => void): ChatHandle`;
  `ChatHandle.{send(json), cancel(), answer(id, allow), items(): string}`; `shutdown(): Promise<void>`.
  `onUpdates` gets one JSON array per batch.
- `vivianne_tools::confinement::use_sandbox_helper(program: PathBuf)`: names `viv-sandbox-run`, which the
  `sandbox` crate already builds. `start` calls it only if the file exists.
- Every binding is marked `catch_unwind`.

- [ ] **Step 1: Failing test** `app/src/bridge/chat.test.ts`, run with `VIV_DEMO=1` and a temporary `VIV_HOME`:

```ts
test('a message streams back and ends', async () => {
  const seen: any[] = []
  const chat = openChat(workspace, json => seen.push(...JSON.parse(json)))
  chat.send(JSON.stringify({ text: 'hi', quotes: [], attachments: [], thinking: 'off' }))
  await until(() => seen.some(u => u.kind === 'running' && u.value === false))
  expect(JSON.parse(chat.items())[0]).toEqual({ kind: 'user', value: 'hi' })
})
```

  Use the real spelling of `Thinking`'s lowest level.

- [ ] **Step 2:** `bun test app/src/bridge` fails: no add-on.
- [ ] **Step 3:** Write the bindings and generate the types into `types/`.
- [ ] **Step 4:** The test passes.
- [ ] **Step 5:** Failing then passing Rust test in `confinement.rs`:
  `a_missing_helper_refuses_a_confined_command` (name a helper that does not exist, run a command in workspace mode on
  Windows, expect an error and no output file).
- [ ] **Step 6:** Commit: `feat(addon): chat from TypeScript`.

Built, with these differences: the types are written by hand (`ts-rs` is not approved); `shutdown()` blocks and
returns nothing; the helper test, in `crates/tools/tests/helper.rs`, checks that confinement is reported unavailable
and runs no command; there is no `tsconfig.json` yet, so nothing type-checks the TypeScript.

---

## Plan 1, first half: projects and threads (done)

What the old window did around its conversations is now `vivianne_host::app` (see its README): new, open, close and
switch; the sidebar's and Home's lists; the banner; export; automations, scheduled tasks and "run now"; one thread
messaging, asking and starting another; offering cut-off tasks. Bound as `openApp` in `app/`.

Differences from the old window: a saved thread opens in the folder it was written in, not in whichever project is
shown; a waiting message looks again every quarter second instead of on the window's tick. The old window keeps its
own copy of the thread lifecycle until the switch; it shares the list, banner and export helpers.

## Plan 1, second half: Home and machines (done)

`vivianne_host::machines` is what Home shows of a saved machine and what can be done on one: run a prompt (the model
key goes to that connection only), answer a waiting run, and open, type into and close a terminal. Home's threads and
projects are `App::thread_rows` and `App::folders`. The old Machines tab now calls the same functions. One change: a
thread or pane id is random rather than made from the clock.

## Plan 2, first part: reliability, file access, appearance, layout (done)

`vivianne_host::settings` and `saved::shortcuts`; the old pages call the same rules. Bound as `settings` in `app/`.
One change: a fallback is added to the list as it is on disk, not as the open page last showed it.

## Plan 2, second part: Providers

- `host::settings::providers`: the catalog and the page (`mod.rs`), keys and the extra-key pool (`keys.rs`), custom
  providers (`custom.rs`), routing (`routing.rs`) and coding agents (`agents.rs`).
- Nothing read from it carries a key. The new screen shows "Key saved" and takes a replacement; it does not show the
  old one, which the old editor does.
- Routing can pick from the models the saved keys list. The old routing pickers never had any: nothing filled them.
- Tests do not ask the key store, so saving and removing a real key is not covered by a test.

## Plan 2, third part: Memory

- `host::settings::memory`: facts, switches, pages, search, tidy and erase (`mod.rs`), Hindsight (`hindsight.rs`) and
  the search engine (`engine.rs`). The old page's port in ui-chat and its engine fields now stand on these.
- Searching, saving an engine and Hindsight are not covered from TypeScript: they load a model or ask the key store.

## Plan 2, fourth part: Automations and tasks

- `host::settings::automations`, and `host::settings::tasks` with its form: the interface holds the form (what is
  typed, what it was filled with, which copy of the task) so a task changed elsewhere is never written over.
- The old Skills page has nothing behind it (nothing reads or installs a skill), so there is no backend to move.

## Plan 2, fifth part: the agent's browser and computer use

- `host::settings::operate`: switches, allowed sites, finding, installing and checking. An install names the version
  that was shown, so nothing else is downloaded.
- The old Web search settings are a sketch: nothing saves the provider or keys, the test says it is not available and
  the browser list is not read from anywhere. There is no backend to move.

## Plan 2, sixth part: Connections

- `host::settings::connections`: the apps, signing in and out, and MCP servers. The old page's reading of a typed
  server moved here.
- Signing an app in is not covered by a test: it opens a browser and writes to the key store.

## Plan 2, seventh part: Source control and Machines

- `host::settings::source_control`: the settings per project, the models, the command-line tools and installing one,
  and the Linear account. `host::settings::machines`: the saved machines.
- Looking for tools, installing, models and Linear are not covered from TypeScript: they run programs or ask the key
  store.
- Mods and tools, and Vault, have nothing saved behind them in the old window, so no backend moved for them.

## Plan 2, eighth part: Diagnostics and the profile

- `host::settings::diagnostics`, `host::saved::profile` and `host::saved::picture` (choosing and cutting the part of a
  picture). `dates` moved to host.
- Components, Updates and Local models have nothing behind them in the old window, so no backend moved for them. The
  Characters page only draws; the characters come with step 8.

## Plan 3, first part: the Files page

- `host::panels`: the tree and file reader, git's marks, file icons and a file's standing moved from ui-panels;
  `browse.rs` is the interface's view of them.

## Plan 3, second part: the Changes page

- `host::panels::history`: the Timeline, pull request rows, the working tree's moves, diffs and the commit, moved from
  ui-panels, with `History` as what an interface keeps for one folder. `host::suggest` writes a message from changes.

## Plan 3, third part: background work

- `host::panels::work`: what the part above the message box says; `Chat::work`, `job_output`, `stop_job` and
  `stop_subagent` give it to an interface.

### Plan 3, fourth: the terminal

`host/src/panels/terminal` has the shell, the screen as plain data and the key presses, moved from `ui-panels`
with their tests. Its `Terminal` answers the program's queries itself, says when to draw again, and gives each
line as runs of one style. The add-on's `openTerminal` and `terminal()` in TypeScript use it.

### Plan 3, fifth: trace, performance and the dev server

`host/src/panels/trace.rs` is what the Trace page lists, its timing strip and its inspector; `performance.rs` sums
frame times and gives the in-memory log; `dev_server.rs` says whether a folder has a dev server and starts or stops
it, running only what the folder's own `package.json` names. TypeScript has `trace()`, `performanceLog` and
`devServer`. Each interface measures its own frames. The debugger page is shown nowhere, so nothing moved for it.

## Plan 4: source control

`host/src/source` is the Git, Reviews and Issues pages without a screen: the branch and the move it needs, pull
requests, issues, Actions runs and logs, releases, squash and merge with its message shown first, a second model's
review and its guide, and Linear. GitHub's JSON is turned into rows there. An interface asks for named operations
and never gives a path. `status.rs` and `logs.rs` moved from `ui-git`; the old screens still read GitHub's JSON
themselves until the switch. TypeScript has `repository(root)` and `linearIssues`; the tests stay on a repository
with no remote, so they never read the saved GitHub token.

## Plan 5: usage

`host/src/usage` is the Usage page without a screen; `report.rs` and `format.rs` moved from `ui-usage`, with the
days, series, tables and agent cards. TypeScript has `usage.page` and `usage.version`. An interface is not given an
agent's account, email, organization or plan (the rule above), only whether and how it is signed in. The old page
still shows them. Whether the new page should is the owner's call.

## Plan 6: shared projects

`host/src/explore` is the shared projects page without a screen: one object holding the page, with every change as a
value that says whether it asks first. The words and the which-controls-to-show rules moved from `ui-explore`, whose
old screen keeps its own flow until the switch. TypeScript has `explore()`. The token goes in and never comes out,
and a name that looks like an address is not passed on (R4.8).

## Plan 7: pairing, and signing a coding agent back in

`host/src/pairing` has the Pair page without a screen (TypeScript `pairing(folder)` and `watchPairing`). The host
conversation now starts a coding agent's sign-in when a turn fails for want of it: the agent's browser sign-in runs
from the host, and its terminal command goes to the interface as a `sign_in` update. The old screens keep their own
flows until the switch.

## Plan 8: characters

The characters' renderer, models and picture cache moved from `ui-characters` to `host/src/characters`. TypeScript
has `characters.offered` and `characters.frames`.

## The plans that follow

Each is written when the one before it is done, with the same shape: list what the old screen does, move, test, bind.

| Order | Plan | Moves or pulls out |
|---|---|---|
| 1 | Sidebar, workspaces, home, machines | Thread and project lists, `worst`, remote catalog, from `shell` and `ui-home` |
| 2 | Settings | `values`, `profile`, `provider_state`, `defaults`, memory port, and the saving inside each page |
| 3 | Panels | Terminal state and keys, files, history, activity, trace, debugger |
| 4 | Source control | `status`, logs, and the calls inside the `ui-git` pages |
| 5 | Usage | `report`, `format` |
| 6 | Shared projects, pairing, characters, sign-in | `render`, hub client calls |

Phase 2 is done when every action on those screens is a tested function with a binding.

## Open

1. Commit `tool-fixes` and branch from it?
2. May `ts-rs` be downloaded from crates.io? Without it the TypeScript types are written by hand and can drift,
   against §5 of the spec.
3. Screen readers cannot read replies (§12 of the spec). Nothing here depends on it, but phase 4 does.
