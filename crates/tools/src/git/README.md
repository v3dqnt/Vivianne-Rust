# tools/src/git

What the Git tab reads and does, with no UI. Each piece runs the `git` program or calls GitHub.

- `mod.rs`: the repository's state (`Summary`, `Remote`, commits, branches), diffs per file, commit, sync, checkout,
  create branch, and what to ask a model to write a commit message or pull request.
- `file.rs`: one file's standing (new, uncommitted, committed but not on the main branch, merged) and its diffs,
  for the Files page.
- `diff.rs`: reading a unified diff: numbered lines, hiding import-only changes, marking changed words, the
  `git apply` command.
- `jj.rs`: Jujutsu in a repository that has it beside Git. Where it stands, commit, sync, new branch and checkout go
  through `jj` there (Git sees a detached HEAD); everything else still reads Git.
- `github.rs`: one REST call for the folder's GitHub repository, and where the token comes from.
- `time.rs`: ages and durations ("5m ago", "1m 20s") from ISO 8601 text.
