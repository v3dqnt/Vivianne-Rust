# hub/src

- `jobs.rs`, `jobs_api.rs`, `postgres_jobs.rs`: jobs from the phone to a worker (`docs/plans/phone-jobs.md`).
- `threads.rs`, `threads_api.rs`, `postgres_threads.rs`: synced conversations, each reachable only by its owner.
- `devices.rs`: the phones that may give a person's computers work, with their public keys. `keys.rs`: a provider key for the person's other devices, sealed with `HUB_KEYS_SECRET`.
- `apps.rs`: other apps through Composio. `slim.rs`: makes a long result short and still whole. `search.rs`: searching the web through Tavily. `outside.rs`: calls to a paid service with the operator's key. `uses.rs`: what a day allows of one.
- `cloud.rs`: the rented machine that does a person's jobs while their computers are off. `machine_calls.rs`: what its token opens. `sandbox.rs`: the calls to Vercel Sandbox. `machines.rs`: how it is kept.
- `memory.rs`, `memory_api.rs`, `postgres_memory.rs`: a person's memory (`crates/facts`), worked on here so every device has the same one.
- `usage.rs`, `usage_api.rs`, `postgres_usage.rs`: usage as a person's devices report it; never billing.
- `backend.rs`: what request handling needs from storage.
- `postgres.rs`: the same on Postgres (feature `postgres`); `postgres_tests.rs` needs a database.
  The workspace checks do not build it: also run `cargo test -p vivianne-hub --features postgres` and
  `cargo clippy -p vivianne-hub --all-targets --features postgres`.
- `sqlite.rs`: `projects::store::Store` on SQLite; a commit is one transaction.
- `schema.rs`: the tables and the upgrades from older files.
- `sessions.rs`: bearer tokens, hashed, expiring, revocable.
- `signin.rs`: signing in through the provider; `signin_tests.rs`.
- `answer.rs`: a read request to its reply, shared by every host.
- `api.rs`: request in, status and JSON out; no sockets. `api_tests.rs` has the over-the-wire scenarios.
- `waiting.rs`: holds a job call that has nothing to say (`?wait=`) until something changes. `HUB_WAIT_SECONDS` sets the longest (10; 0 holds none).
- `server.rs`: the HTTP listener with size, time and connection limits.
- `main.rs`: the `viv-hub` command.
