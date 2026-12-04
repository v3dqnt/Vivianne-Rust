# ui-usage/src

- `lib.rs`: the page: the range, the totals and the sections in order; reads the usage and keeps it current.
- `report.rs`: the numbers, worked out from the per-day, per-model history. Nothing there draws.
- `agents.rs`: a card per coding agent: account, plan, limits and what it used.
- `charts.rs`, `tables.rs`: the graphs by day, and the tables by model and by day.
- `activity.rs`: a year of days as a heatmap, with the streaks.
- `parts.rs`: the shapes the sections share. `format.rs`: how numbers, days and agents are named.
- `tests.rs`: the page drawn in a test window.
