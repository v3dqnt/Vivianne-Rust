# ui-settings/src

The Settings dialog (Kit `Settings`): a page list on the left, the page on the right, in the old app's order
(Viv Instant left out on purpose).

- `mod.rs`: opens the dialog.
- `pages/`: one module per page; `browser.rs` supplies the agent-browser groups of the Web & browser page.
- `values.rs`: the values the controls edit. Only the Providers page is saved to where the old app kept its settings; the rest is in memory. Saving
- `saved.rs`: what the Reliability page reads from `settings.json` when the dialog opens, and the saves it writes back (`saved_tests.rs`: the same, with settings JSON passed in).
- `saved_tests.rs`: the saved settings read into `Values`.
- `memory_port.rs`: what the Memory page needs from the memory store, as plain data and boxed futures (the chat layer implements it; this crate does not depend on `vivianne-memory`).
- `memory_embedder.rs`: the cloud search engine the Memory page writes to `settings.json` (`memoryEmbedder`), and how a test result is shown (`memory_embedder_tests.rs`: the same, with JSON passed in).
  into `~/.viv` (the old app's format) comes with the settings store.
- `defaults.rs`: the app's own defaults and catalogs (shortcuts, limits, optional components, starter models). No sample data.
- `widgets.rs`: shared building blocks (text styles, switch/dropdown/input fields bound to `Values`, buttons).
- `provider_state.rs`: what the Providers page shows and edits, read from where the keys and settings live.
