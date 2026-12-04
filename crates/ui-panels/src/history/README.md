# history

The Changes page (`ChangesPage`): one Timeline, newest first, and the picked file's diff beside it. A Files tab shows the folder.

- `mod.rs`: the page, its poll (every 2 s while the page is showing and the window is active), and the agent's edit moments.
- `commits.rs`: the repository's commits (at most 50), put among the moments by time (`interleave`), each with its files when opened, and the quick actions (copy hash, open on GitHub) that show on hover and on keyboard focus.
- `groups.rs`: pull requests on the Timeline. A merge commit whose subject names one ("Merge pull request #7 from o/b") is one group row, "Pull request #7 · o/b", with the merge's totals; opened, it lists the pull request's own commits (`git rev-list <merge>^1..<merge>^2`, read once per merge and kept by hash) and then the merge, and those commits are not also listed loose. A squash or rebase commit ("Fix it (#7)") stays a normal row with a "PR #7" badge. A group is open by default only when it holds the newest commit. The number is read from the subject, with no network. Commits the 50-commit window does not hold are counted ("N more commits not shown"). Both kinds get an "Open pull request #N" quick action, which emits `ChangesEvent::OpenPullRequest`; the app then shows Reviews with that pull request picked (`Prs::select`).
- `worktree.rs`: the group at the top for what is not committed: each file with its mark, counts and staged state; Stage, Unstage, Discard (asks first; Cancel is the default) and Commit.
- `commit_dialog.rs`: the commit box; it can write the message from the diff.
- `detail.rs`: the right side, the diff of whatever was picked (a moment's file, a commit's file, a working-tree file).

Git itself is `vivianne_tools::git`; the Timeline's logic (order, pull request groups, moves, diffs) is `vivianne_host::panels::history`, so the page only draws it.
