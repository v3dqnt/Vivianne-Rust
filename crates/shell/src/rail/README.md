# shell/src/rail

What the side panel beside a chat used to hold, each now where it is used. The panel itself is gone.

- `history.rs`: the Changes page: the edit history as a timeline with diffs, or the folder's files.
- `browser.rs`: the Files part of the Changes page: an expandable tree with git change marks and each source file's language mark; the
  picked file as numbered text, rendered markdown or an image, under its path, with Copy path and Open in.
- `dock.rs`: above the message box: background work, and what the newest run changed with Undo. Draws nothing when
  there is neither.
- `activity.rs`: the dock's list of background jobs with output and stop, subagents with stop, and the task board.
- `terminal/`: the shell view, under the page (Ctrl+J, Cmd+J) and in the sign-in window. See its README.
- `trace.rs`: the Trace page, from a conversation's menu: turns, replies and tool calls, a timing strip and an
  inspector. Tests in `trace_tests.rs`.
- `performance.rs`: frame times and the in-memory log, shown in Settings, Diagnostics.
- `debugger.rs`: the debug session view. Not shown anywhere.
- `changes.rs`: the open file's standing in git (merged, not merged, not committed) and its diff against the last
  commit or the main branch.
- `files.rs`: the tree and the file reader/classifier. No UI types, so it is unit tested.
- `git.rs`: `git status`, parsed, for the tree's marks. No UI types.
- `file_icons.rs`: the icon and colour of each file and folder, by extension or name.
