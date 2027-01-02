# tools/tests

`helper.rs`: a sandbox helper that is not there is not named.

`tuning.rs`: the whole self-tuning loop against a private home: record, patch, watch, revert.

`tool_tasks.rs` and `tool_tasks/`: 105 tasks with known answers for read, ls, grep, glob, edit, write and shell, driven straight at the tools (no model). `cargo test -p vivianne-tools --test tool_tasks -- --ignored --nocapture` prints failures by tool and the characters and time each tool costs. Invented data in temp folders only.
