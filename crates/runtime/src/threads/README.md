# threads

Saved conversations on disk, under `~/.viv/agent/threads`.

| File | Job |
|---|---|
| `log.rs` | The append-only `.jsonl` log: lines, replay, repair of a torn tail |
| `formats.rs` | Versions of the saved formats and how an old one is read |
| `store.rs` | Save, load, list, fork and checkpoint a thread |
| `origin.rs` | Who started a thread, the work it came from and how that stands |
| `session.rs` | A conversation as a typed, numbered sequence of events, and forking it at a turn |
| `session_stats.rs` | Whole-conversation figures and a turn-by-turn outline |
| `lease.rs` | One writer per conversation: a run holds the lease while it works, and a second process that tries is told |
| `export.rs` | A conversation as a session log file, one JSON object per line, with secrets taken out |
| `export_bundle.rs` | A Markdown transcript, and a ZIP of the log, the transcript and the conversations branched from it |
| `archive.rs` | A ZIP written in memory: names are checked, entries deflated, total size capped |
| `projection.rs` | Views of a conversation that are folds of its history, kept up to date as it grows |

The crate root re-exports each file under its old path (`crate::store`, `crate::log`, ...), so code elsewhere did not change when these moved here. A thread file is the user's data: a change to a format needs a new version and a reader for the old one (see `formats.rs`).
