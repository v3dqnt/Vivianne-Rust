# settings

What the Settings pages show and change, with no screen.

| File | What |
|---|---|
| `mod.rs` | reading `settings.json` and writing one change |
| `advisors.rs` | the advisor and the council: read, pick, seat, unseat |
| `reliability.rs` | fallback models, limits, and the other switches of the Reliability page |
| `failure_rules.rs` | what to do for each kind of failure (`failureRules`): tries, waits, and where to go after |
| `file_access.rs` | the file access mode new conversations start in |
| `layout.rs` | the sidebar's side and the shortcut table |
| `memory/` | a project's memory, Hindsight and the search engine |
| `automations.rs` | listing automations, on and off, delete |
| `tasks/`, `schedules.rs` | scheduled tasks and their form, on a given store and on the app's own |
| `operate/` | the agent's browser and computer use |
| `connections.rs` | apps to sign in to and MCP servers |
| `machines.rs` | the saved machines |
| `source_control/` | writing and review settings, command-line tools, Linear |
| `diagnostics.rs` | sharing, what was recorded, crashes and reports |
| `skills.rs` | the skills found, and which the agent may load |
| `updates.rs` | looking for a newer build, downloading it, checking its signature, opening the installer |
| `providers/` | keys, custom providers, routing and coding agents |
