# runtime/src/edits

The edit history: every change to a project's files, with what caused it. Design: `docs/plans/change-history.md`.
Kept on this computer only, one per repository, under `~/.viv/agent/edit-history/`.

- `store.rs`: the append-only log and the contents beside it, with a format number, a lock for writers and a size cap.
- `guard.rs`: which files may be read at all (never ignored or linked ones, nor secrets outside a repository), and
  which folders may have a history. Its `secret_name` is also what the review code uses to leave a file that holds keys out of what a model is shown.
- `project.rs`: one project's history, and the rule for what counts as a change.
- `record.rs`: a `Turn`: what the agent loop does around tool calls and at a run's two ends.
- `attribution.rs`: who a change is put down to, the one place that decides it.
- `timeline.rs`: entries gathered into moments. `read.rs`: what the Changes page asks of the history.
- `git.rs`: asking git, with a time limit.
- `runs.rs`: the locked marker files that say which turns of any process are working in a folder.
- `watch.rs`: watching a folder for the person's own changes while no run is working in it.

Failures are logged and never fail a run.

Reading and changing the history, for the Changes page (no UI here):

- `undo.rs`: `Recording::undo` and `undo_moment` put a moment's files back as they were before it, and refuse (with a reason
  a person can read) when the file changed afterwards, its old content is not kept, or the path is outside the project or a
  link. The undo is recorded as a change made outside any thread (`Source::Outside`). It never touches git.
- `plan.rs`: going back as a plan. `plan_since` lists each file a thread changed from a turn on, with what putting it
  back would do and why it cannot be; `diff_since` shows the change; `undo_paths_since` puts back only the files named.
  `Recording::check` is `undo` with nothing written. The newest run is the thread's newest recorded turn.
- `after.rs`: `after_last_edit` lists the tool calls made after a turn's last successful `write`, `edit` or `lsp_edit`, each
  with whether it failed, and says apart "no edits" from "edited, nothing run". `after_edits_of` finds a moment's turn in the
  saved thread and refuses when the turn can no longer be matched. It reports facts, never "verified".
- `uncommitted.rs`: which files of a moment are among the paths git reports changed (the caller asks git).
