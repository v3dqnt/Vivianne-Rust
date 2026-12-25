# lab

The task suite the harness is scored on (`docs/plans/harness-evolution.md`, phase 1). Run it with `viv lab eval`.

- `seed`: fixes which split each task belongs to. `split_of` in `crates/lab/src/suite.rs` hashes the seed and the task id; `viv lab eval` refuses a task in any other folder, so nobody picks which tasks are held out.
- `search/`, `dev/`, `test/`: the three splits. Changes are tuned on dev; a proposer may read search and dev; test is held out and only reported.
- `<split>/<id>/task.json`: the request and the check command. `{task}` in the check is the task's own folder.
- `<split>/<id>/workspace/`: copied fresh for every trial; the agent works in the copy.
- `<split>/<id>/check.py`: grades the copy. It prints `CHECK STARTED` first (without it the trial counts as invalid, not as a zero), then one `PASS <name>` or `FAIL <name>` line per criterion, loading the agent's code only inside each criterion so a broken module fails them all. It sits outside the workspace, so the agent cannot change it.
- `runs/` and `results.tsv` (ignored by git): each run's trials and raw traces, and one line of scores per run.

Checks need `python` on the path. To add a task, make its folder in `search/`; if the seed puts it elsewhere, `viv lab eval` says where it belongs. Workspaces have no README on purpose: one would change what the agent sees.
