# vivianne-memory

What Vivianne remembers. The person has one memory (`~/.viv/user-memory/facts.db`), which goes with them into every
project; each project has its own (`~/.viv/projects/<name>-<hash>/memory/facts.db`, outside the project). A project has
none until the person turns it on.

A fact is about someone or something (`about`), says what of them (`slot`, from a fixed list) and holds a value. That is
what keeps two people with one name apart, closes an old employer when a new one is said, and shows what is missing.

- `src/facts/`: the memory itself; see its README.
- `src/agent.rs`: the model's tools (`remember`, `recall`, `answer`, `forget`) and `core_block`, the few standing lines in
  every prompt. `shape.rs` checks a `remember` call and says what is wrong with it.
- `src/typed.rs`: what the person really typed. Only a fact found in it counts as said by them, and only what they said
  stands in the prompt; a page, a file or a schedule cannot put anything there.
- `src/capture.rs`: what memory has on a request before a turn, `/mem:` topics, and a note after it. `extract.rs`: facts
  read out of those notes by a small model, when the person allows it.
- `src/apps.rs`: the notes micro-apps keep, in the project's memory only. `search.rs`: the Memory page's search.
- `src/state.rs`, `stores.rs`: the switches, and one open connection for each memory.
- `src/old.rs`: takes in the `memory.db` of an older build once. The old file stays as a backup and forgets with the new one.
- `src/defense.rs`: secrets and card numbers are refused, or hidden in notes. `temporal.rs`: "last spring" as a time window.

Recall uses words only: nothing finds a fact by meaning alone yet. The design is `docs/plans/memory-rebuild.md`.

## Boundary and checks

- **May depend on** (R1.1, `scripts/check-boundaries.sh`): `ai`, `core`, `tools`.
- **State it owns** (R1.6): the two folders above (never inside the project, so a repository can't ship memory the app reads, and nothing remembered is committed).
- **Check it:** `cargo test -p vivianne-memory` and `cargo clippy -p vivianne-memory --all-targets`. Tests read no real `~/.viv` and need no network (R7.3).
