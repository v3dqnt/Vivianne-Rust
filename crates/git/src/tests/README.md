# crates/git/src/tests

Tests over real repositories, each made in a temporary folder of its own and taken away after. No network and no settings of the person's (`GIT_CONFIG_GLOBAL` is empty).

| File | Holds |
| --- | --- |
| `mod.rs` | `Repo`, the repository a test builds |
| `history.rs` | the list: merges, scopes, reading more, looking again |
| `commit.rs` | one commit and its diffs: renames, merges, odd names, shallow clones |
| `safety.rs` | hostile repositories, limits and stopping |
