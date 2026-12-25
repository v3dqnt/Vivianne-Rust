# addon

The `napi-rs` add-on the TypeScript interface loads. No logic of its own. Build and test it from `app/`:
`bun run test`.

- `src/lib.rs`: the add-on's runtime, start and shutdown. `src/app.rs`: projects and threads. `src/chat.rs`, `src/controls.rs`: a
  conversation. `src/job.rs`: work done off the drawing thread.
- `src/front.rs`: whether the window is in front, asked when something would be notified.
- `src/settings.rs`, `src/providers.rs`, `src/memory.rs`, `src/automations.rs`, `src/operate.rs`, `src/connections.rs`, `src/source_control.rs`, `src/saved_machines.rs`, `src/diagnostics.rs`, `src/profile.rs`, `src/browse.rs`, `src/history.rs`: the Settings pages. `src/terminal.rs`: a shell. `src/trace.rs`, `src/performance.rs`: the Trace page, frame times, the log, the dev server. `src/git.rs`: the Git client (commits, their graph and diffs). `src/repository.rs`: the Git, Reviews and Issues pages. `src/developer.rs`: what those pages and Changes do beyond reading (review before a commit, a message for a thread, a pending review, labels and branches, what the pages keep). `src/usage.rs`: the Usage page. `src/explore.rs`: shared projects. `src/pairing.rs`: working with a partner. `src/characters.rs`: the mini characters. `src/machines.rs`: other machines. `src/theme.rs`: the look and the fonts.
