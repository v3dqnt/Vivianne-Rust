# vivianne-sandbox

Process control and confinement. See `src/README.md`.

- **May depend on** (R1.1): nothing in the workspace.
- **Unsafe code:** allowed here only, for job objects, process groups and tokens; each block has a `SAFETY` note.
- **Check it:** `cargo test -p vivianne-sandbox`.
- **A covered `/proc`:** `tests/covered_proc.rs` is ignored; its first lines say how to run it.
