# vivianne-git

The Git client's engine: what a repository holds, read by running `git`. No interface and no agent tools. Parts are ported from GitHalo (Apache-2.0); `NOTICE` lists them and `LICENSE-GITHALO` is its licence.

- **May depend on** (R1.1): `sandbox`.
- **Check it:** `cargo test -p vivianne-git`.

Rules every read keeps:

- It goes through `run::read`, which sets a deadline, a size limit and a way to stop, and ends git with everything it started (R2.3, R2.4, R3.7).
- Nothing a repository names is run: no file-system monitor, hook, external diff, text converter or signature program (R4.4, `safe.rs`).
- A process costs far more than what git does in it (about 47 ms against 20 ms on Windows), so a read asks for everything it needs in one.
