# Building a micro-app for Vivianne

A micro-app is a separate program that connects to Vivianne over a local WebSocket. It can offer tools to the agent, start agent runs in folders the person allowed, call a model, and read and write project memory. Vivianne never runs the app: the person starts it, then approves it once.

## Agent quick reference

- Transport: JSON-RPC 2.0, one message per WebSocket text frame, at the `url` in `~/.viv/apps/endpoint.json` (`$VIV_HOME/apps/endpoint.json` if `VIV_HOME` is set). Server is on `127.0.0.1` only.
- Do NOT send an `Origin` header (a browser page is refused, 403). The `Host` must be `127.0.0.1:<port>` or `localhost:<port>`. So: write a Node/Python/Rust process, not a web page.
- First message is always `hello`. The first `hello` of a new app id returns a `token` once: store it, send it in every later `hello`.
- Status starts `pending`. Nothing but `hello` and `ping` works until the person runs `viv apps approve <id> --project <dir> --code <pairing_code>`.
- Capabilities you declare are only a request. The person grants them. Never assume one.
- Limits: message 1 MiB; at most 32 tools; tool name `[A-Za-z0-9_-]`, no `__`, at most 48 chars; description one line, cut at 512; input schema at most 8 KiB; tool result cut at 64 KiB; tool call answered within 120 s; at most 4 sessions at once; `model.complete` `max_tokens` capped at 8192; `memory.write` text at most 2000 chars; `memory.search` at most 20 results.
- Sessions you start run in Ask mode: every change is a question for the person (see section 5), never for the app.

## 1. Connect and pair

```js
// Node 22: WebSocket is built in.
import { readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const home = process.env.VIV_HOME ?? join(homedir(), '.viv')
const { url } = JSON.parse(readFileSync(join(home, 'apps', 'endpoint.json'), 'utf8'))
const ws = new WebSocket(url)
```

Send `hello`:

```json
{"jsonrpc":"2.0","id":1,"method":"hello","params":{
  "api_version":1,
  "manifest":{"id":"my-app","name":"My app","version":"0.1.0","capabilities":["tools","memory"],"icon":"rocket"}
}}
```

Result: `{api_version, status, token?, granted, not_granted, projects, pairing_code?}`.

- First time: `status` is `pending`, `token` is returned once, `pairing_code` is what the person types.
- Every later connection: add `"token": "<stored token>"` to `params`.
- Tell the person: `viv apps approve my-app --project <folder> --code <pairing_code>`. Add `--grant model_routing` (also `network`, `write_outside_project`) only if you need it; those three are never granted by a manifest alone.
- Poll with `hello` again (or `ping`) until `status` is `approved`. Reconnect after `viv apps disable`/`revoke`: the connection is closed within half a second.

## 2. Methods

| Method | Needs | Params | Result |
|---|---|---|---|
| `hello` | nothing | `{api_version, manifest, token?}` | see above |
| `ping` | nothing | none | `"pong"` |
| `tools.register` | `tools` | `{tools:[{name, description?, input_schema?}]}` | `{registered}` |
| `session.start` | `agent_sessions`, `model_routing`, tokens left | `{workspace, provider, model, prompt, session_id?}` | `{session_id}` |
| `session.cancel` | `agent_sessions` | `{session_id}` | `{}` |
| `model.complete` | `model_routing`, tokens left | `{provider, model, system?, messages:[{role:"user"\|"assistant", text}], max_tokens?}` | `{text, input_tokens, output_tokens, cut}` |
| `memory.write` | `memory` | `{workspace, text}` | `{}` |
| `memory.search` | `memory` | `{workspace, query, limit?}` | `{memories}` |
| `panel.set` | `panels` | `{title, text, columns?}` | `{}` |
| `panel.actions` | `panels` | none | `{presses: [{card, action}]}` |
| `panel.clear` | `panels` | none | `{}` |

`workspace` must be one of the folders the person approved for the app (`projects` in the `hello` result). A model call uses the machine's own provider keys and counts against the app's daily token allowance (default 100000, set by `--daily-tokens`).

### Offering tools to the agent

```json
{"jsonrpc":"2.0","id":2,"method":"tools.register","params":{"tools":[
  {"name":"word_count","description":"Count the words in a text.",
   "input_schema":{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}}
]}}
```

Tools last as long as the connection. The agent sees them as `<app-id>__<tool>` (through `viv apps mcp`, which the person adds to their agent's MCP list) and the person is asked before every call. Vivianne then sends your app a request:

```json
{"jsonrpc":"2.0","id":"c1","method":"tool.call","params":{"name":"word_count","arguments":{"text":"a b c"}}}
```

Answer with the same `id`: `{"result":{"text":"3"}}` or `{"result":{"text":"bad input","is_error":true}}`, or a JSON-RPC `error`. Any JSON result is accepted and cut at 64 KiB. Answer within 120 s.

### Starting an agent run

`session.start` returns at once. Progress arrives as notifications:

```json
{"jsonrpc":"2.0","method":"session.event","params":{"session_id":"...","event":{"type":"text","text":"..."}}}
```

`event.type` is one of `text`, `tool_start` (`name`, `summary`), `tool_end` (`name`, `is_error`), `usage` (`input`, `output`), `approval_asked` (`title`), `approval_refused` (`title`), `done`, `stopped`, `failed` (`message`). Pass `session_id` to `session.start` again to continue a conversation this app started (not while it is running; it still works after Vivianne restarted). Runs stop when the connection closes. They are never learned into memory.

### Memory

A note is kept in that project's memory as kind `app`, marked with your app id; the agent finds it by recall and it never enters every prompt. `memory.search` returns only app notes, never the person's own memories. Secrets are screened out of writes.

## 3. Errors

| Code | Meaning | What to do |
|---|---|---|
| -32700 | parse error | send valid JSON |
| -32601 | no such method | check the table above |
| -32602 | bad params | fix the field named in `message` |
| -32001 | unauthorized | send the stored `token` in `hello` |
| -32002 | pending approval | wait for `viv apps approve` |
| -32003 | capability not granted | ask the person to approve it (`--grant` for the sensitive three) |
| -32004 | switched off | the person ran `viv apps disable`; stop |
| -32005 | other API version | send `api_version: 1` |
| -32006 | workspace not given | use a folder from `projects` |
| -32007 | session not this app's, or still running | use your own idle session |
| -32008 | run could not start | read `message`; usually a missing key or model |
| -32009 | daily tokens spent | wait for tomorrow or ask for `--daily-tokens` |
| -32010 | app tool failed, timed out, or app left | seen by the agent, not by you |

## 4. Security model (what you can rely on)

- Local only; browser pages cannot connect.
- The person approves each app and each folder; nothing is granted by asking (R4.3).
- Every call is logged to `~/.viv/apps/audit.jsonl` before it acts.
- Sessions you start may look only inside the approved folder; changes need the person's yes.
- `viv apps disable <id>` stops everything within half a second; `viv apps revoke <id>` forgets the app.

## 5. Approvals, network and money

- **Approvals go to the person, never to you.** When a session's agent wants to change something, a question is put to the person (`viv apps approvals`, then `viv apps allow <key>` or `deny <key>`). You get `approval_asked` while it waits and `approval_refused` if the answer is no or none comes in 5 minutes. The run waits meanwhile.
- **`write_outside_project`**: without it, any change outside the approved folder and every shell command is refused at once. With it, the person is asked.
- **`network`**: without it the session has no tool that reaches the network and no connected servers.
- **Money**: `viv apps approve ... --daily-usd 2` caps spending as a token ceiling no model can cost more than (75 dollars a million tokens), so the dollars are never exceeded. Tokens left are counted per day (UTC).
- **Folders**: the agent is offered your tools only in folders the app was approved for.
- **Sessions** can be continued with `session_id` even after Vivianne restarted.

## 5b. Panels

With `panels` granted: `panel.set {title, text}` shows a titled block of plain text to the person (one per app, at most 20000 characters; `viv apps panels` prints it and the desktop app shows it); `panel.clear` removes it.

A panel can also be a **board**: add `columns: [{title, cards: [{id, title, actions: ["Doing"]}]}]` (at most 8 columns, 100 cards each, 4 buttons a card) and the desktop app draws columns of cards, each button pressable. When the person presses one, `panel.actions` returns `{presses: [{card: "3", action: "Doing"}]}` once (poll it about every second); do the move, then `panel.set` the new board. `text` stays the plain fallback shown by `viv apps panels`. A full example is `docs/micro-apps/kanban/`.

## 5c. Where an app lives and keeps its files

An app is named by its id, not by a project: its code can sit in `~/.viv/apps/<id>/` (or anywhere you like), and what it
keeps goes in Vivianne's home, never in the user's repository. `store.dir {}` returns `~/.viv/apps/<id>/data/` for what
belongs to the app as a whole; `store.dir {project: "<folder>"}` returns a folder for that project alone
(`~/.viv/apps/<id>/projects/<name>-<hash>/`, so two projects with one name stay apart). The project must be one of the
folders the person gave the app. `viv apps revoke` forgets the app's grants, panel and sessions but leaves these folders.
In the SDK: `await app.storeDir()` and `await app.storeDir(project)`. The kanban example keeps one board per project this way.

## 5d. SDK

`sdk.mjs` (same folder; Node 22, no dependencies) does the connecting, pairing, token storage and request plumbing:

```js
import { connect } from './sdk.mjs'
const app = await connect({ id: 'my-app', name: 'My app', version: '0.1.0', capabilities: ['tools', 'panels'], icon: 'rocket' })
await app.tool({ name: 'hi', description: 'Say hi.' }, async () => ({ text: 'hi' }))
await app.call('panel.set', { title: 'Status', text: 'ready' })
// with model_routing and agent_sessions: await app.session({ workspace, provider, model, prompt }, e => console.log(e))
```

## 6. Check your app

1. `viv apps serve` (or the desktop app) is running; `~/.viv/apps/endpoint.json` exists.
2. Your app prints `pending` and a pairing code.
3. `viv apps list` shows it; `viv apps approve ...` approves it.
4. `viv apps mcp` lists your tools as `<app-id>__<tool>`.
5. After `viv apps disable <id>`, your connection drops.

See `example-app.mjs` for all of this in one file.
