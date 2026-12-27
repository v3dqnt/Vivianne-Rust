# app

What the app's window does around its conversations, with no screen: which project it is in, the threads open in it,
the lists beside them, what starts a thread on its own, and how one thread reaches another.

| File | What |
|---|---|
| `mod.rs` | `App`: the project, and opening, closing and moving between threads |
| `import.rs` | a coding agent's earlier session brought in as a thread that can be gone on with |
| `lists.rs` | the rows of the sidebar and Home, and the folders to switch to |
| `origins.rs` | who started a thread and how it stands, the starting mode of new ones, and their pull requests |
| `banner.rs` | the picture, or the colour, at the top of the sidebar |
| `schedule.rs` | automations and scheduled tasks that start by themselves |
| `agents.rs` | one thread messaging, asking or starting another |
| `export.rs` | writing a thread to a file |
