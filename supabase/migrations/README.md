# supabase/migrations

- `0001_accounts.sql`: a public profile for every Supabase Auth user, handles, row level security, and the caller's
  linked sign-ins.
- `0002_hub.sql`: the shared-projects service's tables, in `private`, read and written only by `crates/hub`.
- `0003_swarm.sql`: shared agents: claims, memory, briefs, the channel and its policies.
- `0004_webhook_once.sql`: a commit is told to a project once, so a replayed webhook delivery changes nothing.

Rules for adding the next file are in `../README.md`.
