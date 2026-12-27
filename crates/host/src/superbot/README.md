# superbot

The Superbot on this computer: the phone's bot, in the app's own chat. Its conversations live in a folder of their own
(`~/.viv/superbot/chat`), and any agent built for that folder is this one, never the coding agent.
The app opens its conversations only there, the phone's among them, and no project's lists show them or its jobs.

| File | What |
|---|---|
| `mod.rs` | the folder, and the agent with its closed set of tools |
| `policy.rs` | what runs unasked and what waits for a yes |
| `hand.rs` | handing work over: `start_work`, `find_work`, `work_status`. The person's picks win, and the card shows what runs |
| `needs.rs` | how a handed-over task says it belongs in a project |
| `apps.rs` | the tools for the person's apps and the web, through their account |
| `page.rs` | the page: conversations, handed-over work, places, projects and models |
| `known.rs`, `account_apps.rs` | its Memory and Apps tabs |
