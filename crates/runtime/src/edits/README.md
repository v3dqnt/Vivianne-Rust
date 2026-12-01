# runtime/src/edits

The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.
Kept on this computer only, one per repository, under `~/.viv/agent/edit-history/`.

- `store.rs`: the append-only log and the contents beside it, with a format number, a lock for writers and a size cap.
- `project.rs`: which files may be recorded (never ignored ones), and the rule for what counts as a change.
- `record.rs`: what the agent loop does around tool calls and at a run's two ends, and who a change is put down to.
- `watch.rs`: watching a folder for the person's own changes while no run is working in it.

Failures are logged and never fail a run.
