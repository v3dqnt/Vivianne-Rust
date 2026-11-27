# shell/src/settings/pages

One module per Settings page, each exposing `page(values) -> SettingPage`. `mod.rs` lists them in the old app's
order: account, providers, local, reliability, mods, connections, web, memory, vault, skills, diagnostics,
appearance, layout, components, updates.

`tasks/` is the scheduled-task screen on the Automations page.

Every page edits the in-memory `Values`; nothing is saved or applied yet. `file_access.rs`, a group on the
Reliability page, is the exception: it reads and writes `sandbox` in `settings.json`.
