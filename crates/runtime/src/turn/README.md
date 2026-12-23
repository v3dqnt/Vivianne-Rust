# turn

What happens inside one turn of the agent, apart from the loop itself (that is `../agent/`).

| File | Job |
|---|---|
| `prompt.rs` | The base coding prompt |
| `sections.rs` | The system prompt as named, ordered parts that can be added, replaced and removed |
| `workspace_context.rs` | Instruction files, the clock and the terminal's place, added as durable messages before each model call |
| `context.rs` | Token estimates and the breakdown of the window |
| `history.rs` | Keeping the history sendable: repair a call with no answer, mask old tool results, pick where to cut |
| `compact.rs` | When to condense (at 80% of the window), what to keep (the newest 20%), the summary prompt |
| `condensed.rs` | The hook that learns what a condensing dropped |
| `attempts.rs` | Notes about calls that failed, added to the next result |
| `repeats.rs` | Notes about the same call made again and again |
| `write_cap.rs` | At most 5 memory writes per turn |
| `event.rs` | `AgentEvent`: what the loop tells every surface |

The crate root re-exports each file under its old path (`crate::history`, `crate::compact`, ...), so code elsewhere did not change when these moved here.
