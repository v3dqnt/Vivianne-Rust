# crates/git/src

| File | Holds |
| --- | --- |
| `safe.rs` | the settings and environment that keep a repository from running a program |
| `run.rs` | one read of git: its deadline, size limit, stop, and errors in words |
| `log.rs` | commits: which are asked for, and reading them |
| `graph.rs` | the lanes of the commit graph, laid out page after page |
| `refs.rs` | branches and tags: the list, what contains a commit, and whether anything moved |
| `search.rs` | what a typed search finds among the commits read |
| `details.rs` | one commit: its message, people and changed files |
| `patch.rs` | one file's diff in a commit |
| `history.rs` | `History`, the state behind the page: pages of commits, looking again, searching |
| `tests/` | tests over real repositories made in a temporary folder |
