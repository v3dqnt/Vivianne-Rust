# crates/lab

The harness as one value: every number the agent loop works by, grouped by mechanism and by the seam where it acts, and the version stamped on each reply (`Timing::harness`). Phase 0 of `docs/plans/harness-evolution.md`: it holds today's numbers and nothing changes them yet.

- `src/lib.rs`: the seams, the mechanism list, the `Harness` value and its version.
- `src/score.rs`: the scorecard: trials, raw numbers, the score under the weights, noise, and the comparison that decides a promotion.
- `src/archive.rs`: the archive of candidates: per-task Pareto front, parent pick with a child-count penalty, repeat check.
- `src/audit.rs`: the leakage audit: what a text gives away about the held-out split.
- `src/suite.rs`: the task suite in `lab/`: its splits by seed, task folders, and how a check's output becomes criteria.
