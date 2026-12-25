# panels

What the parts beside and under a conversation show and do.

| File | Holds |
| --- | --- |
| `apps.rs` | what micro-apps show on the Apps page: the apps listed, their panels read from `~/.viv/apps/panels/`, and a press on a card queued for the app |
| `dev_server.rs` | a folder's dev server: its state, start and stop |
| `clipboard.rs` | putting text on the clipboard |
| `performance.rs` | what frame times add up to, and the in-memory log |
| `trace.rs` | the Trace page: rows, the timing strip, the record picked. Tests in `trace_tests.rs` |
| `browse.rs` | the Files page as an interface asks for it: tree, one file, where it stands, Open in |
| `files.rs` | the tree and the file reader |
| `file_icons.rs` | the icon, colour and language of a file or folder |
| `git.rs` | `git status`, parsed, for the tree's marks |
| `history/` | the Changes page: the Timeline, the working tree and its moves |
| `work.rs` | background work and the newest run, above the message box |
| `standing.rs` | where a file stands in git, in words, and the size of a diff |
| `terminal/` | a real shell: the pseudo terminal, the screen as data, key presses |
