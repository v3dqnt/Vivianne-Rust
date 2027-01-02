# runtime/src/orchestration

Subagents and threads working together: starting a subagent with a profile, collecting its result, and one thread reading or messaging another.

- `subagents.rs`: the registry of running subagents and the driver for Vivianne's own.
- `coding.rs`: the driver for a coding agent over ACP.
- `spawner.rs`: the agent a subagent of Vivianne's own runs as.
- `tools.rs`: `task` and the tools that collect and stop.
- `hive.rs`: the hive, kept for very large jobs and apart from plain subagents. It opens only through `open_hive` (3+ areas, 40+ worker tasks, and the person approves), and only then can the queen start foremen, each running a squad of at most 16 workers. Past the live limit, subagents wait their turn (up to 512).
- `comb.rs`: where a subagent's whole answer and transcript are kept; a long answer goes back in parts, read with `comb_read`.
- `threads.rs`: thread messaging; not offered yet.
- `profiles.rs`: the kinds of subagent.
- `team/`: the shared task board; see its README.
