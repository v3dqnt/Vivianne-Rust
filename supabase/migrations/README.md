# supabase/migrations

- `0001_accounts.sql`: a public profile for every Supabase Auth user, handles, row level security, and the caller's
  linked sign-ins.
- `0002_hub.sql`: the shared-projects service's tables, in `private`, read and written only by `crates/hub`.

Rules for adding the next file are in `../README.md`.
