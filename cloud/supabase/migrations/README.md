# supabase/migrations

- `0001_accounts.sql`: a public profile for every Supabase Auth user, handles, row level security, and the caller's
  linked sign-ins.
- `0002_hub.sql`: the shared-projects service's tables, in `private`, read and written only by `crates/hub`.

- `0003_swarm.sql`: shared agents: claims, memory, briefs, the channel and its policies.
- `0004_webhook_once.sql`: a commit is told to a project once, so a replayed webhook delivery changes nothing.
- `0005_profile.sql`: a person's bio, picture paths and edit time, kept with their name.
- `0006_profile_pictures.sql`: the public `profiles` file bucket for photos and banners; written only through addresses the service hands out.
- `0007_project_pages.sql`: a project page's pictures, video links, changelog and contributors.
- `0008_project_reviews.sql`: the checks a project passes before it is listed, and the review queue.
- `0009_profile_projects.sql`: a handle and a "keep out of search" switch per person, and the projects the app syncs
  from their computer (name, language, GitHub link; never a path), each private until shown. Run after 0008.
- `0010_swarm_hardening.sql`: only a note's writer or a maintainer may replace it, a replacement waiting for review hides
  nothing, and a repository's main-branch news goes only to projects whose repository is verified
  (`repository_verified`). Run after 9.

- `0011_friends.sql`: friend requests and friendships. Run after 10.
- `0012_swarm_role_grant.sql`: a signed-in user can no longer ask another member's role directly. Run after 11.
- `0013_usage.sql`: the model usage each of a person's devices reports, one row per day and model. Run after 12.
- `0014_threads.sql`: conversations a person chose to sync, compressed. Run after 13.
- `0015_jobs.sql`: jobs from a person's phone to their own computer, with their events and files. Run after 14.
- `0016_memory.sql`: a person's memory, one row for the bot's part and one for the coding agents'. Run after 15.
- `0017_account_devices.sql`: phones and their public keys, sealed provider keys, daily use, and cloud machines. Run after 16.
- `0018_wake_signals.sql`: a content-free signal to a person's own devices when a job changes. Run after 17.

**Not in place yet:** nothing sets `repository_verified`, so the main-branch news 0010 guards is never delivered.

Rules for adding the next file are in `../README.md`.
