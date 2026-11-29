# Closing the gaps

Every open row of the thirteen `docs/*-gaps.md` files, in the order they are being closed. Ordered by risk: what can
do harm first, then what behaves wrongly, then what is built but unreachable, then breadth. One gap is one commit, and
its row in the gap file changes in the same commit. Read the original's source and tests before building a row.

**Paused on 2026-11-29** for the projects work (`projects.md`, section 10). Nothing below is built yet.

Design for 1.1, agreed on paper: while a mode is standing, a tool that is neither look-only nor held by the sandbox
(`shell`, `write`, `edit`, the terminal) is refused under `read-only` and asked about every time under
`workspace-write`, in the one place the loop checks the mode. The list lives in `core` (R1.6).

## 1. Safety

| # | Gap | From |
|---|---|---|
| 1.1 | A confined sandbox mode does not hold `lsp_edit`, `convert_to_pdf`, `debug`, repository clone or MCP tools | sandbox 19 |
| 1.2 | `vivianne_as_client_drives_vivianne_as_server` fails about a third of runs (empty reply with a finished turn) | found here |
| 1.3 | Checkers, repository tools, debug adapters, converters and the dev server do not start through `sandbox::spawn` | subprocess 17 |
| 1.4 | The agent's terminal blanks secrets instead of removing them; closing it can leave processes running | terminal 16, 17 |

Coding agents and MCP servers need their own keys, so their environment is not scrubbed without a decision.

## 2. Wrong or unfinished behaviour

| # | Gap | From |
|---|---|---|
| 2.1 | A one-shot `viv` can lose a subagent's usage; a run limit can be overshot while the parent waits | subagent limits |
| 2.2 | A subagent that ends or is stopped keeps its tasks in progress | team limits |
| 2.3 | A job notice that arrives mid-run is not drawn until the thread is reopened | jobs 19 |
| 2.4 | Scheduled delivery is untested, and a new conversation ignores the task's folder and profile | schedule 14 |
| 2.5 | A wait at a prompt takes three silent seconds; a quiet program reads as idle | terminal 11 |

## 3. Built, not reachable

| # | Gap | From |
|---|---|---|
| 3.1 | The thread tools (`message_thread` and the others) have no hub, so no surface offers them | subagent |
| 3.2 | Forking a conversation has no control; only forks record a parent | core 18, session-query 18 |
| 3.3 | The app has no search over conversations | session-query |
| 3.4 | A person cannot see the agent's terminals | terminal 18 |
| 3.5 | Jobs end with their agent (a model switch, a remote request); the session-fenced registry is unused; `viv` and the remote server do not wake on a finished job | jobs 14, 15 |
| 3.6 | `viv` and the remote server do not fire scheduled tasks; batch framing is unused | schedule 12, 18 |

## 4. ACP server

| # | Gap | From |
|---|---|---|
| 4.1 | `$/cancel_request` | acp |
| 4.2 | `session/list` pages and cursors | acp |
| 4.3 | Thought chunks, usage and configuration updates | acp |
| 4.4 | `session/set_config_option` (model, reasoning effort) | acp |
| 4.5 | Image prompts | acp |
| 4.6 | A prompt stays open while subagents run | acp |
| 4.7 | MCP servers a session brings (they run commands the client names: ask per server) | acp |
| 4.8 | Protocol version 2 | acp |
| 4.9 | Tests for connection ownership and several sessions at once | acp tests |

## 5. Subagents, team, jobs: breadth

| # | Gap | From |
|---|---|---|
| 5.1 | Interrupting and messaging a subagent tree; teammates that continue and receive messages | subagent, team 13 |
| 5.2 | Children seeded with the parent's turns; structured output; depth settings; agent presets | subagent |
| 5.3 | A coding-agent command of your own; terminate after EOF; fixed-form diagnostics | subagent-acp |
| 5.4 | `job/registered` and `job/settled` records; jobs from producers other than `shell` | jobs 17, 20 |

## 6. Settings

| # | Gap | From |
|---|---|---|
| 6.1 | Repeat-reminder thresholds, include and exclude patterns, its own context message | guard |
| 6.2 | `TOOL_TIMEOUT` code; ask a tool to stop before dropping it | guard |
| 6.3 | Job limits, wait cap and wake cap | jobs 18 |
| 6.4 | Terminal shell, dialect and limits; more signals | terminal 13, 14 |
| 6.5 | Team task limit | team 16 |

Each new setting is listed in `docs/cli-shape.md` (R5.1).

## 7. Engines

| # | Gap | From |
|---|---|---|
| 7.1 | RRULE timing | schedule 10 |
| 7.2 | `run_code` script mode; TypeScript | ptc 26, 29 |
| 7.3 | `run_code` beyond read-only tools | core 24 |
| 7.4 | Projection change feed; title refresh cadence | session 19, 20 |
| 7.5 | Quoting a selected part of a reply (the Markdown view must expose its selection) | session 24 |
| 7.6 | `${variable}` substitution in prompt sections | core 19 |
| 7.7 | A compaction that hides the head instead of replacing it | core 18 |

## Needs the user's say

- Sending data off this machine: OpenTelemetry export (session 22) and the session-log upload (session 21).
- A Python backend for `run_code` (ptc 30): a second runtime.
- Checking that the Unix code at least compiles: needs a toolchain download.

## Cannot be done on this machine

Running anything on Linux or macOS: `bwrap` and Seatbelt profiles, the Landlock fallback, `systemd` scopes, Unix
process groups and signals.

## Left as they are

The original's plugin host (scopes, controllers, loader composition, scoped event subscriptions), process isolation and
the wire protocol around an in-process engine, and translating the originals' tests wholesale: tests are written for
what is built.
