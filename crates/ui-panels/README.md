# ui-panels

The panels beside and under the chat: files, changes, history, the terminal, the browser, the debugger and the trace. Its own crate, so a change to it rebuilds this crate and the app on top, not the other screens. The code is in `src/`.

## The Changes page

`src/history/` (see its README). The Timeline lists, newest first and in one list: the working tree (uncommitted files with their marks, counts, staged state, and Stage, Unstage, Discard and Commit), the agent's edit moments (what each message changed, and changes made outside), and the repository's last 50 commits interleaved with the moments by time. A commit row shows its short hash, subject, author, age, the files and lines it changed, and a "Merge" badge; open it to see its files and click one for its diff (a merge is read against its first parent). Quick actions on a commit (copy the hash, open it on GitHub when the remote is GitHub) show on hover and on keyboard focus. There is no revert, reset or checkout. A failed git call shows its error in words.
