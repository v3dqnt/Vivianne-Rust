# hub/src

- `backend.rs`: what request handling needs from storage.
- `sqlite.rs`: `projects::store::Store` on SQLite; a commit is one transaction.
- `schema.rs`: the tables and the upgrades from older files.
- `sessions.rs`: bearer tokens, hashed, expiring, revocable.
- `signin.rs`: signing in through the provider; `signin_tests.rs`.
- `api.rs`: request in, status and JSON out; no sockets. `api_tests.rs` has the over-the-wire scenarios.
- `server.rs`: the HTTP listener with size, time and connection limits.
- `main.rs`: the `viv-hub` command.
