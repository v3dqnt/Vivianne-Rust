# shell/src/settings/pages/tasks

Scheduled tasks on Settings, Automations. The rules (states, search, clear ended, run now, the form) are in
`runtime/src/schedule/board.rs`; these files draw and act.

- `mod.rs`: the list, its filters and search, delete and clear ended (both confirmed).
- `editor.rs`: one task's form and its delivery records.
- `tests.rs`: the screen against a temporary store in a test window.

What the app must do for it (run now, open a conversation, create one by asking) goes through `app/requests.rs`.
