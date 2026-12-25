# Micro-apps

How to build a program that works inside Vivianne through the micro-app API.

- `building-apps.md`: the guide. Written to be read by people and by coding agents: short sections, exact field names, copy-paste examples, every limit and error code in one place.
- `example-app.mjs`: a complete runnable app (Node 22, no dependencies) that pairs, registers a tool and answers calls.
- `sdk.mjs`: a dependency-free client (connect, pair, tools, models, memory, sessions, panels).
- The wire reference is `docs/cli-shape.md` (App API); the code is `crates/app-api`. If this guide and `cli-shape.md` disagree, `cli-shape.md` wins (R5.1).

Agents: start with the "Agent quick reference" at the top of `building-apps.md`.
