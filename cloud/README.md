# cloud

What runs on a server, kept apart from the app. Nothing in `crates/` links it into the app: the app talks to it over HTTPS through `crates/hub-client`.

| Folder | What it is |
| --- | --- |
| `hub/` | `viv-hub`, the hosted service: sign-in exchange, shared projects, profiles, friends, pictures, checks before listing. Deployed as a function on the website's host (Vercel), or run alone with SQLite. |
| `supabase/` | The Postgres schema the hub uses, one numbered migration per change. Never edit a migration that has run. |

## The line between the two sides

- **In the app (`crates/`):** `hub-client` (calls, the saved address, the token in the keychain), `projects` (the wire shapes and the rules, shared with the hub so both sides read the same bytes), `realtime` and `swarm` (the app's side of the live channel).
- **Here:** everything that holds data for more than one person or must be trusted over the person's own word: authorization, storage, rate limits, signing keys, checks.
- **The one allowed edge:** an app crate may name `vivianne-hub` only under `[dev-dependencies]`, so its tests can talk to the real service with a database in memory. `scripts/check-boundaries.sh` refuses it under `[dependencies]`.
- **Shared types go in `projects`, never `hub`.** If the app needs a type that lives in the hub, move the type down into `projects` first.

## Building and checking

`cargo test -p vivianne-hub` and `cargo clippy -p vivianne-hub --all-targets`. The Postgres side needs `--features postgres` and a database (`cloud/hub/src/README.md`).

The website pins this crate by git revision. Changing anything here means pushing and bumping that revision there: ask first.
