# council

The LLM council: three or more different reviewers (API models, ACP coding agents, or both) shown the same finished
work, each judging it on their own, merged into one verdict. Not the advisor (`../advisor`), which is one bigger
model a smaller one consults while it works.

- `merge.rs`: several verdicts, one answer, a dissenter's points named (pure).
- `acp_counsel.rs`: a seat that is a coding agent, run read-only over the Agent Client Protocol.
- `tool.rs`: `council_review`, which only parses arguments and words the answer.
- `mod.rs`: `Council`, asking every seat at once, then the round limits of `advisor::rounds`.
