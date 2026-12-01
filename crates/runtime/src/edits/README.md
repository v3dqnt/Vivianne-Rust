# runtime/src/edits

The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.
Kept on this computer only, one per repository, under `~/.viv/agent/edit-history/`.

- `store.rs`: the append-only log and the contents beside it, with a format number, a lock for writers and a size cap.
- `guard.rs`: which files may be read at all (never ignored or linked ones, nor secrets outside a repository), and
  which folders may have a history.
- `project.rs`: one project's history, and the rule for what counts as a change.
- `record.rs`: a `Turn`: what the agent loop does around tool calls and at a run's two ends.
- `attribution.rs`: who a change is put down to, the one place that decides it.
- `timeline.rs`: entries gathered into moments. `read.rs`: what the Changes page asks of the history.
- `git.rs`: asking git, with a time limit.
- `runs.rs`: the locked marker files that say which turns of any process are working in a folder.
- `watch.rs`: watching a folder for the person's own changes while no run is working in it.

Failures are logged and never fail a run.
