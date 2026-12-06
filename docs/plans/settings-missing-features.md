# Settings that have nothing behind them yet

An audit of the Settings dialog found controls with no engine in the app. The choice was to build them all. This lists
what each one needs, and what must be decided first. Local models is not covered.

## Can be built without a decision

| Feature | What it takes |
|---|---|
| Tool switches | A saved list of switched-off tools, read where the session's tools are put together (`crates/tools`, `crates/runtime`). Switching a tool off only ever removes authority. |
| Web search, its keys, Test search | A `web_search` tool in `crates/tools` with Tavily, Brave and Exa behind it, keys in the system keychain (R4.8), the query sent only to the chosen service (R4.7). It asks like any unlisted tool. |
| Skills on disk | Read `SKILL.md` folders from `~/.viv/skills`, list and filter them, and offer them to the agent by name and one line, loading the body only when used. New prompt text must replace old lines (the directive has a token budget). |
| Cost-aware routing | The switches are saved but nothing calls `inference::routing`. Fill the model pickers and call it from the agent loop. The person names the tiers; nothing guesses a model's strength from its name. |
| Read replies aloud | The system's own speech (SAPI on Windows, `say` on macOS). |

## Needs a decision first

| Feature | The decision | Suggested |
|---|---|---|
| Mods | ADR 0011 drops the old mods in favour of micro-apps (ADR 0012). | Replace the Mods groups with a list of connected micro-apps; keep the tool switches. |
| Skills hub | Where shared skills come from. A skill is text the agent follows, so the source is a trust choice. | A git repository you name; show the files before installing; nothing installed by default. |
| Vault | What may use a secret, and when it asks. The value must never reach a chat, log or memory (R4.8). | System keychain; the agent names an entry, the person approves every use, only form filling and environment variables at first. |
| Your browsers | There is no browser extension in this repository. | Remove the group; the agent's own browser already works. |
| Check for updates | The repository publishes no releases that were found. | Check GitHub releases only when asked, and open the release page; no self-replacing installer yet. |
| Components | R4.7 allows a download when the person asks and the checksum is checked. Which source and checksum for each: Camoufox, Docker, Parakeet. | Link out for Docker; drop Camoufox (the browser uses `agent-browser`); Parakeet waits for voice input, which the composer also lacks. |
| Visual replies | Nothing draws diagrams or charts; ADR 0010 leaves Mermaid for later. | Build tables and charts first, Mermaid after. |
| Companion | ADR 0010 plans 3D robot heads; the Characters tab already has a cast. | Make Companion choose a character, its size and whether it moves. |
