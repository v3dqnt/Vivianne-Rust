# profiler

Sorts each request into one category (bugfix, testing, migration, refactor, performance, security, review, devops, explain, feature; presentation, document, spreadsheet, email, upload, erp, computer, research; math, science, data; general), by Jev, then Laya, then keyword rules.

- `mod.rs`: the categories, the sort, the tool profiles (which tool families each group hides; core tools never, and nothing when the sort is unsure), and `Run`, which hands the agent guidance at the start, after edits, after a failure and at the finish (at most 4 messages a run; none for general requests).
- `library.rs`: the store of nudges and checks. Each entry says which categories and which moment it is for, and may carry a check on what the run did (`ran`, `called`, `said`, `asked`), so it speaks only when needed. Only the entries that fit a moment are read into the run.
- `library/*.json`: the built-in entries (100+). Your own go in `~/.viv/agent/library/*.json`; an entry with a built-in's id replaces it.

Switched by `profilerEnabled` in settings.json (Settings > Reliability).
