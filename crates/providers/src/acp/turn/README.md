# turn

Parts of `turn.rs` split out to keep it under the 600-line limit.

- `reading.rs`: reading what the agent says it is doing.
- `control.rs`: stopping a turn, permission questions and building the prompt.
- `run.rs`: running one turn and working out how it ended.
