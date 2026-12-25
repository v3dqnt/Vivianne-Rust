# SUPERBOTS: always-on bots with Indian-language voice

Status: draft design, no code yet. Written 2026-12-23.

## What it is

A bot has a persona, a language, a voice, a schedule and a short list of tools. It checks
things on its schedule, speaks up only when something is worth hearing, and asks before it
acts.

```
schedule ─► check (MCP tools, read only) ─► Prism: "worth telling?" ─► Sarvam 105B ─► Bulbul speaks
you speak ─► Saaras ─► Sarvam 105B ─► Vivianne tools ─► Bulbul replies
```

## Limits, stated plainly

- Bots run while the app runs. There is no background service.
- MCP connectors are polled. Nothing is pushed to us.
- Sarvam bills per use: 105B ₹10 in / ₹25 out per 1M tokens (introductory until the end of
  2026), Saaras ₹0.49/min, Bulbul v4 Flash ₹2 per 1,000 characters. New accounts get ₹100.

## Data

`Bot`: id, name, persona, language (BCP-47), speaker, model (default `sarvam-105b`, any
model allowed), schedule ids, tool allowlist, daily step cap, pacing state, paused.

One global pause stops every bot. The old app had only per-bot pause.

## Reused

| Need | Source |
|---|---|
| Schedules and the loop | `crates/runtime/src/schedule/`, `crates/host/src/app/schedule.rs` |
| Agent loop, memory, MCP | `runtime`, `memory`, `tools/src/mcp` |
| Sarvam chat | a `custom:openAiChat:` provider first; a built-in entry also needs `env_api_keys.rs`, `model_discovery.rs` and `CLOUD_PROVIDERS` |
| Pacing rules | ideas from the old `proactive.rs`: 3 unprompted a day, quiet 22:00-08:00 |
| Consent rules | ideas from the old `bots.rs` `decide()`: inbound content is never consent |

The old files are Tauri code, so the rules are rewritten, not copied.

A new `run_bot` path is needed: scheduled runs today ignore the task's folder and profile, use
the last-used model, and are marked delivered when sent rather than when finished.

## Safety (required before any bot runs)

No existing mode fits. Ask waits forever, Auto runs shell and MCP unasked, Plan refuses MCP, and
a denial is only a tool error. So bots get their own unattended policy:

- Deny by default, on exact tool names, in both the tool list and at execution. Tools that skip
  approval today (the look-only list, browser and desktop auto switches, `ask`) get no exemption.
- No `task`, shell, terminal, `run_code`, `ask`, or schedule and automation editing. Subagents
  would otherwise escape the list.
- The person marks each MCP tool read or act. Unknown means act. Anything that fetches a URL is act.
- An act call becomes a "needs you" item and ends the run. It never waits and never proceeds.
- Each check is a fixed tool with fixed arguments, run through the same policy. The Prism answer
  only decides whether to speak.
- MCP and repository text is labelled untrusted, never placed in a scheduled reminder, and bot
  runs write no project memory.
- One global pause, and a daily step cap per bot.

## New

1. The policy above and `run_bot`.
2. Sarvam voice, separate from the OpenAI realtime code: Saaras REST `POST /speech-to-text`
   (30 s per request) and Bulbul `POST /text-to-speech/stream` (`bulbul:v4-flash`).
3. Stretch: Prism gate (`POST /v2/systemone`), adaptive pacing, extra languages.

Not in scope: phone numbers, email inboxes, WhatsApp, live streaming speech.

## Cloud (after the local version works)

One VM, one container running `viv bots run` (new: no window), `~/.viv` on a persistent volume,
keys from the server's environment. GitHub sign-ins stay on each user's PC, so the cloud uses the
GitHub App's private key in a separate token service that never runs agent code. A user must have
installed the App on the repo, not only signed in. No Linux build has been tried. One user first.

## Plan for Dec 25-30

| Day | Done when |
|---|---|
| 25 | Sarvam model answers and calls a tool |
| 26 | Unattended policy, with tests |
| 27 | One scheduled bot through `run_bot` |
| 28 | Saaras in, Bulbul out, one language |
| 29 | Minimal bots screen |
| 30 | README, demo video, submit |

## Open

- Where it lives. Settle before the 25th. The scanner reads only the default branch and only its
  first 200 matching files; this repo has about 1,100 tracked files, so a small companion
  repository is the safer choice.
- Whether an existing project is eligible. No rule found; ask on Discord.
- Bulbul v4 Pro is not in the public docs. Access is through the hackathon Discord.
- Sarvam's per-model tool-calling table did not load. Verify on day 25.
