# shell/src/settings/pages

One module per Settings page, each exposing `page(values) -> SettingPage`. `mod.rs` lists them in the old app's
order: account (the profile only), providers, local, reliability, mods, connections, web, memory, vault, skills, diagnostics,
appearance, layout, components, updates.

`tasks/` is the scheduled-task screen on the Automations page.

Every page edits the in-memory `Values`; nothing is saved or applied yet. `file_access.rs`, a group on the
Reliability page, is the exception: it reads and writes `sandbox` in `settings.json`.
- `browser_tests.rs`: the Allowed sites row (`browser.rs`) drawn in a test window and clicked, with a fake current limit and a recording save.
- `reliability_tests.rs`: the Fallback models box (`reliability.rs`) drawn in a test window and clicked; Add records the list it asked to save.
- `connection_cards.rs`: one app card on Connections: its sign-in button, and one box per field the catalog asks for. The connect action is passed in (`connection_cards_tests.rs`).
- `connection_cards_tests.rs`: app cards drawn in a test window and clicked; what Connect asks for is recorded, never run.
- `connections_mcp_tests.rs`: the MCP server add box drawn and clicked; the address stays in its box until a server is added.
- `machines_tests.rs`: Turn on/off and Remove clicked against a machines file that cannot be read; the page must say why.
- `web_tests.rs`: the Test search button, which says a search cannot be tested yet.
- `updates_tests.rs`: the Check for updates button, which says checking cannot be done yet.
- `components_tests.rs`: a component's Install and Remove buttons, which change nothing and say so.
- `layout.rs`: Layout & shortcuts: the sidebar's side, and one row per shortcut (its keys, Set, Reset, and the reason a key was refused). The row takes its store as a parameter, so tests check keys against an in-memory layout.
- `layout_tests.rs`: shortcut rows drawn in a test window and typed into; a refused key keeps the old one and says why.
- `memory_upkeep.rs`: the Memory page's project pages editor, Tidy up now and Erase memory (`memory_upkeep_tests.rs`).
