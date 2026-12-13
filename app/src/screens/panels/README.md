# app/src/screens/panels

The panel beside the page.

| File | Holds |
| --- | --- |
| `SidePanel.tsx` | the tabs |
| `FilesPanel.tsx`, `OpenedView.tsx` | the tree, and one file or its changes |
| `TerminalPanel.tsx` | a shell, typed into |
| `SignInBox.tsx` | a coding agent's sign-in in a terminal |
| `ActivityPanel.tsx` | jobs, subagents (as a hive: each foreman with its squad and a count by state), tasks and the newest run's files |
| `TracePanel.tsx`, `TraceRecord.tsx` | a saved conversation record by record |
| `RunPanel.tsx` | the dev server and the app log |

The terminal has a fixed width of 60 columns. There is no debugger panel: Rust has none.
