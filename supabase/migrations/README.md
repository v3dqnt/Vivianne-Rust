# supabase/migrations

- `0001_accounts.sql`: a public profile for every Supabase Auth user, handles, row level security, and the caller's
  linked sign-ins.
- `0002_hub.sql`: the shared-projects service's tables, in `private`, read and written only by `crates/hub`.
- `0003_swarm.sql`: shared agents: claims, memory, briefs, the channel and its policies.
- `0004_webhook_once.sql`: a commit is told to a project once, so a replayed webhook delivery changes nothing.
- `0005_profile.sql`: a person's bio, picture paths and edit time, kept with their name.
- `0006_profile_pictures.sql`: the public `profiles` file bucket for photos and banners; written only through addresses the service hands out.

Rules for adding the next file are in `../README.md`.
