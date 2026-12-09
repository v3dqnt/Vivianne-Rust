# host/src/usage

The Usage page, without a screen.

| File | Holds |
| --- | --- |
| `mod.rs` | the range, what is read from disk, list prices and the totals |
| `report.rs` | the numbers, worked out from the per-day, per-model history |
| `agents.rs` | the coding agents: limits, what each used, and the card an interface gets (no account, email or plan) |
| `live.rs` | the agents' limits as they stand now: Claude from Anthropic's usage endpoint (renewing Claude Code's sign-in when it has expired), Codex from its session files |
| `series.rs` | the graphs, day by day |
| `tables.rs` | the tables by model and by day |
| `activity.rs` | a year of days, with the streaks |
| `format.rs` | how numbers, days and agents are named |
| `view.rs` | the whole page as an interface draws it |
