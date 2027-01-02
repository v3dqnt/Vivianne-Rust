# runtime/src

- `lib.rs`: module list and exports.
- `agent.rs`: `Agent` and the turn loop, with scripted-provider tests.
- `condensed.rs`: who is told what condensing a conversation removes.
- `event.rs`: `AgentEvent`.
- `controls.rs`: what a person changes about a thread's agent: file access mode, task board.
- `mentions.rs`: what the composer offers for `@` and `/`.
- `damaged.rs`: reading a file that will be saved over: a damaged one is set aside, an unreadable one stops the save.
- `secrets.rs`: which parts of a text are credentials, and how the screen masks them.
- `dormant/`: threads untouched for 90 days shrink to a context file and a summary; see its README.
- `hivemind/`: idle sessions cleaned into training records on this machine (scrubbed, never sent); see its README.
- `pack.rs`: the compression helper of the tools crate, re-exported.
- `eyes.rs`: the chosen model as the eyes of screen work (`ProviderEyes`): one question about one picture, sent to the provider and kept nowhere.
- `bar.rs`: what runs behind the command bar: a request from the box runs on its own thread, its Allow / Deny questions go to the bar, Stop ends it. The window is behind `Surface`, so it is tested without one.
- `seen.rs`: pictures a tool saw (the screen) kept as images and shown to the model in one message from the app, after the tool results.
