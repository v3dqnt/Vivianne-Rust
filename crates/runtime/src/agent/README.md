# agent

The one agent loop. It was a single 4,000-line file; it is now one module in parts, so each part has one job and none passes 400 lines. Behaviour is unchanged.

`mod.rs` holds what every part shares: the imports, the constants, and the types (`Agent`, `Target`, `Checkpoint`, `ResultFilter`, `ContextSource`). The other files each add methods to `Agent` (or free functions) and start with `use super::*;`. A method one part calls from another is `pub(super)`.

| File | What it does |
|---|---|
| `builder.rs` | Creating an agent and setting it up: `new`, the `with_*` and `set_*` calls, the tool list, the context breakdown |
| `prompt.rs` | The system prompt and its named sections, the save hook, and building a `ChatRequest` |
| `steering.rs` | Messages the person sends during a run, and background jobs |
| `run_loop.rs` | `run`, `run_until` and `run_loop`: the turn from the first message to Done, Stopped or StepLimit |
| `tools.rs` | Running a step's tool calls (reads in parallel, changes alone), approvals, argument checks, and the unknown-tool message |
| `failover.rs` | The model call: opening a stream, retries, the fallback chain, reading the stream, usage events |
| `background.rs` | Calls made on the side: condensing the history, the summary, the keeper's look, the title |
| `approvals.rs` | `approval_title`: the one line an approval card shows |
| `tests/` | The loop's tests, by what they check |

## One turn

1. `run_until` starts change and edit recording and installs the question broker.
2. `run_loop` repeats per step: repair the history, take in steering, condense if the window is over 80% full, add workspace context, save, then call the model.
3. No tool calls: the watch may nudge once, a plan-mode reminder may fire, then Done.
4. Tool calls: save, run them (`tools.rs`), let the watch look, loop.

## Rules to keep

- A new method goes in the part whose job it is. If none fits, that is a sign to add a part, not to grow one.
- `mod.rs` stays free of logic; it is the list of shared parts.
- A part that nears 600 lines is split again (the repository gate fails a `.rs` file over 600 lines).
