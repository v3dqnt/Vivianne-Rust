# vivianne-hub

The hosted Vivianne service for shared projects (`viv-hub`). Roadmap: `docs/plans/projects.md`.

- **May depend on** (R1.1): `projects`. The rules live in `projects`; this crate stores them and serves them.
- **State it owns** (R1.6): the SQLite database (projects, memberships, requests, audit events, session token hashes).
- **The website's sign-in:** `POST /v1/sign-in/session` trades the Clerk session token the browser already holds for a one-hour hub token (`SignIns::with_sessions`; on Vercel, `HUB_SESSION_ORIGINS`, the site's own https origins). The token must be `RS256` from the sign-in issuer, current, and issued to one of those origins; nothing of it is kept. `session_jwt.rs`.
- **Realtime token:** `POST /v1/realtime-token` signs a 15-minute ES256 token (`role: authenticated`, `sub` the caller) for Supabase when the host gives it a key (`SignIns::with_realtime`; on Vercel, `HUB_REALTIME_KEY`). The key is as strong as Supabase's service key once Supabase trusts it, so nothing in a request chooses a claim. `cargo run -p vivianne-hub --example realtime_key -- <file>` makes one.
- **Request limits** (`limits.rs`, applied in `answer.rs` for every host): per address, per session and for calls that make something new, counted in memory by each running instance, so a host's firewall is still the defence against a flood. The numbers and the rest (content type, unknown fields, request ids, log lines) are in `docs/cli-shape.md`.
- **A person's page** (`people.rs`, `GET` and `PUT /v1/me`): name, bio and picture paths, kept with the sign-in name in `hub_people` (Postgres, `supabase/migrations/0005_profile.sql`, run before deploying) or `people` (SQLite, schema 4). A sign-in never replaces a name the person changed. **Pictures:** the hub never takes a picture's bytes. `POST /v1/me/picture` (`pictures.rs`) asks the file storage (`supabase/migrations/0006_profile_pictures.sql`, a public `profiles` bucket) for a one-use upload address for one file in the caller's own folder, with the storage's service key (`SignIns::with_pictures`; on Vercel `SUPABASE_URL` and `SUPABASE_SERVICE_ROLE_KEY`, in the server's environment only); the app sends the file there and then names its path in `PUT /v1/me`, which accepts only a path of that shape in the caller's own folder.
- **Limits:** one node, one database file, no failover. It speaks plain HTTP and expects TLS in front of it.
- **Sign-in:** through an OpenID Connect provider (Clerk) when `serve` is given `--sign-in-issuer` and `--sign-in-client-id`; the operator can also issue tokens with `viv-hub token issue <user>`.
- **Run it here:** `viv-hub serve --db hub.db` listens on `127.0.0.1:8787`.
- **Check it:** `cargo test -p vivianne-hub`.
