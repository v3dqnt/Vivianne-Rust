# auth

Parts of `auth.rs` split out to keep it under the 600-line limit.

- `store.rs`: where credentials are kept, in memory or in a file.
- `secrets.rs`: where the extra pooled API keys are kept (keychain, file, memory).
- `pool.rs`: the credential pool, its cooldowns and rotation.
