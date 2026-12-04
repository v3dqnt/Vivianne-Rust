# ui-panels/src

The parts drawn on pages and under them: Changes and Files, the dock, Trace and the terminal.

- `history.rs`: the Changes page: the edit history as a timeline with diffs, or the folder's files.
- `browser.rs`: the Files part of the Changes page: an expandable tree with git change marks and each source file's language mark; the
  picked file as numbered text, rendered markdown or an image, under its path, with Copy path and Open in.
- `dock.rs`: above the message box: background work, and what the newest run changed with Undo. Draws nothing when
  there is neither.
- `activity.rs`: the dock's list of background jobs with output and stop, subagents with stop, and the task board.
- `terminal/`: the shell view, under the page (Ctrl+J, Cmd+J) and in the sign-in window. See its README.
- `trace.rs`: the Trace page, from a conversation's menu: turns, replies and tool calls, a timing strip and an
  inspector. What it reads is in `host/src/panels/trace.rs`; the window test is in `trace_tests.rs`.
- `performance.rs`: frame times and the in-memory log, shown in Settings, Diagnostics.
- `debugger.rs`: the debug session view. Not shown anywhere.
- `changes.rs`: the open file's standing in git (merged, not merged, not committed) and its diff against the last
  commit or the main branch.
- The tree and file reader, `git status` marks, file icons and a file's standing are `vivianne_host::panels`.
