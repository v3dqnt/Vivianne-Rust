# app/src/screens/usage

The Usage page. Rust adds everything up and words the figures. The window is laid out again on every frame, so
the page keeps its boxes and texts few: a graph is one box for each day's bar, a column of figures is one text.

| File | Holds |
| --- | --- |
| `Usage.tsx` | the page: its range, the totals and the order of the cards |
| `Agents.tsx` | a card per coding agent, with its limits (never its account, email or plan) |
| `Charts.tsx` | tokens, cache and cost day by day, each graph a bar a day |
| `Tables.tsx` | by model and by day |
| `Year.tsx` | a year as a heatmap |
| `parts.tsx` | the raised card, cards side by side, a section's heading, the summary card and the figures |
| `standIn.ts` | for tests: made-up figures, and a full page (`busy`) for the frame test |
