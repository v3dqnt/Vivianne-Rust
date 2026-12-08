# app/src/perf

Holds every screen to the frame budget (RULES.md R2.1: a frame fits the display's refresh period, 8.3 ms at 120 Hz).

| File | Holds |
| --- | --- |
| `frames.test.tsx` | each Settings page and Usage drawn offscreen, still and scrolling; fails when a frame's p99 is over the budget |

Run it with `bun scripts/perf.ts` (builds the optimized add-on first; a debug build is not representative). A new page or
screen is added to the list in `frames.test.tsx` in the PR that adds it.
