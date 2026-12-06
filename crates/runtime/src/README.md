# runtime/src

- `lib.rs`: module list and exports.
- `agent.rs`: `Agent` and the turn loop, with scripted-provider tests.
- `condensed.rs`: who is told what condensing a conversation removes.
- `event.rs`: `AgentEvent`.
- `controls.rs`: what a person changes about a thread's agent: file access mode, task board.
- `mentions.rs`: what the composer offers for `@` and `/`.
- `secrets.rs`: which parts of a text are credentials, and how the screen masks them.
- `dormant/`: threads untouched for 90 days shrink to a context file and a summary; see its README.
- `hivemind/`: idle sessions cleaned into training records on this machine (scrubbed, never sent); see its README.
- `pack.rs`: the compression helper of the tools crate, re-exported.
