# agent tests

The loop's tests, by topic. Shared helpers (the scripted provider, `agent()`, `drain()` and similar) are in `mod.rs`; each file starts with `use super::*;` and holds only tests.

| File | Checks |
|---|---|
| `basics.rs` | A tool's result is fed back, replies carry their timing, reasoning, usage, plan and ask modes |
| `context.rs` | Condensing, repairing a history, standing context, titles, the context breakdown |
| `tools.rs` | Unknown tools, the step limit, parallel reads, argument checks, timeouts, result filters, conditional tools |
| `steering.rs` | Prompt sections, messages sent during a run, wake limits, saving before each call, resuming |
| `edits.rs` | Edits recorded in the edit history |
| `failover.rs` | Rate limits, switching to the next model, rules per failure |
| `ask.rs` | Stopping mid-tool, questions to the person, the advisor, plan replies, the memory cap |
