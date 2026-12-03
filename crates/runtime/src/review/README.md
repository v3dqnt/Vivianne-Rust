# runtime/src/review

A second model reviews a pull request (`docs/plans/pr-review.md`). `author.rs` finds the call that opened one and tells models apart; `prompt.rs` cuts the diff and asks; `findings.rs` reads the answer and writes what goes back to the author; `store.rs` keeps the chosen reviewer, the links and the results; `run.rs` starts the read-only subagent.
