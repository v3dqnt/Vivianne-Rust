# interaction/src

- `types.rs`: the data: `Question`, `AskOption`, `Intent`, `Answer`, `Pending`. Plain, no waiting.
- `diagram.rs` (tests in `diagram_tests.rs`): the picture a question or option may carry, and its limits. Pure.
- `validate.rs` (tests in `validate_tests.rs`): every rule on a batch of questions and on an answer to it. Pure.
- `broker.rs` (tests in `broker_tests.rs`): holds each open question until it is answered, cancelled or dropped, and
  counts how many were asked in a turn.
- `terminal.rs` (tests in `terminal_tests.rs`): a question written for a terminal, and a typed line read back as the answer.
- `tool.rs` (tests in `tool_tests.rs`): the `ask` tool the model calls, its schema, and how an answer reads back to it.
