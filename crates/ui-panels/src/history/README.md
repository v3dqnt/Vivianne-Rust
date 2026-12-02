# history

The Changes page (`ChangesPage`): one Timeline, newest first, and the picked file's diff beside it. A Files tab shows the folder.

- `mod.rs`: the page, its poll (every 2 s while the page is showing and the window is active), and the agent's edit moments.
- `commits.rs`: the repository's commits (at most 50), put among the moments by time (`interleave`), each with its files when opened, and the quick actions (copy hash, open on GitHub) that show on hover and on keyboard focus.
- `worktree.rs`: the group at the top for what is not committed: each file with its mark, counts and staged state; Stage, Unstage, Discard (asks first; Cancel is the default) and Commit.
- `commit_dialog.rs`: the commit box; it can write the message from the diff.
- `detail.rs`: the right side, the diff of whatever was picked (a moment's file, a commit's file, a working-tree file).

Git itself is `vivianne_tools::git` (`commits`, `worktree`), so the page only draws it.
