# examples

`quiz.rs` tells a memory facts, asks it questions and times it as it grows, in a folder of its own that it removes:

    cargo run --release -p vivianne-memory --example quiz

`connections.rs`: questions no single fact answers, and the time they take with thousands of people at one company.

`apart.rs`: things easily taken for one another, in two sets. The second (`--held`) was written with the first and not tuned on. Both are filed by hand (who, which one, whose), so they measure finding, not whether a model files such sentences well: `crates/host/examples/talks.json` is for that.

What the memory before this one scored on the same questions is in `docs/plans/memory-rebuild.md`.
