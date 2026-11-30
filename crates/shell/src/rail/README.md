# shell/src/rail

The project rail beside a chat, with Overview, Files, Preview, Terminal, Debug and Trace tabs.

- `mod.rs`: the `Rail` view and its tabs.
  - Overview: activity (jobs, subagents, task board), folder, branch, last commit and the changed files (click one to preview it).
  - Last run card: the files the newest run changed, with Undo (`checkpoints` in the runtime crate).
  - Dev server card: starts the project's dev server and offers its address (`tools::dev_server`).
  - Files: an expandable tree with git change marks.
  - Preview: numbered text, rendered markdown or an image, with Copy path and Open in (an editor on this machine, the default app, or the folder).
  - Terminal: starts a shell the first time the tab opens.
- `trace.rs`: the Trace tab: the conversation's turns, replies and tool calls, a timing strip and an inspector. Tests in `trace_tests.rs`.
- `files.rs`: the tree and the file reader/classifier. No UI types, so it is unit tested.
- `git.rs`: branch, last commit and `git status`, parsed. No UI types.
- `terminal/`: the shell view. See its README.
- `file_icons.rs`: the icon and colour of each file and folder in the Files tab, by extension or name.
- `debug.rs`: the Debug tab: frames per second and frame times of the whole window against the 120 Hz budget, a switch to redraw continuously, and the in-memory log.
- `activity.rs`: background jobs with output and stop, subagents with stop, and the task board.
