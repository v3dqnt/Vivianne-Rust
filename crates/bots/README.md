# vivianne-bots

How an always-on bot behaves, and what keeps it safe. Pure rules: the clock is passed in and nothing here talks to a
model or a network. **Nothing runs a bot yet.**

- `bot.rs`: what a bot is, and its limits for one run.
- `pacing.rs`: when it may speak unasked (not 22:00 to 08:00, three times a day by default, not the same thing twice in a day).
- `watch.rs`: proactivity. Fixed checks run without the model; only a change wakes it.
- `curious.rs`: one question to its person at a time, each subject once.
- `ledger.rs`: today's steps and messages, kept on disk; a damaged file means paused.
- `needs_you.rs`: calls waiting for the person. Only the owner approves, once, within a day.
- `prompt.rs`: the persona, and marking outside text as data.

The rule for which tools run is `vivianne_core::unattended`, enforced by the agent loop: only tools of the person's
MCP connectors, and only the ones the bot was given. A step is one model request. Bot files belong under `~/.viv`,
never in a repository.

Whatever runs a bot must still:

- wrap every tool result with `prompt::outside` (`Agent::with_result_filter`);
- not attach the memory hook (`with_condensed`);
- run checks through `Unattended::admit` and wrap what they return with `prompt::outside`;
- turn pictures into words first (`runtime::eyes`) if the model cannot take them;
- give the model the date, since a bot's run adds no workspace context;
- save the waiting questions and held messages, and run an approved call: approving does nothing yet;
- refuse a coding agent as the model, since those run their own tools.
