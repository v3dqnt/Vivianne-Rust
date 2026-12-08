# advisor

The advisor of docs/plans/advisor.md: a second model from the fixed list in `vivianne_core::advisors`.

- `reply.rs`: the advisor's reply, read strictly (pure).
- `rounds.rs`: how long a discussion may go on (pure).

- `mod.rs`: `consult` over the `Counsel` seam (a provider in the app, a script in tests), and `Advisory`, what both tools share.
- `tools.rs`: `consult_advisor` and `present_plan`, which only parse arguments and word the answer.
