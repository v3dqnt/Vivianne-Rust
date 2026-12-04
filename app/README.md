# app

The interface in TypeScript on GPUIX (see `docs/plans/gpuix-ui.md`). It draws, and asks Rust to do things.

- `bun install`: the packages, at the versions in `bun.lock`.
- `bun run start [folder]`: builds the add-on and opens the app on a project.
- `bun run test`: builds the add-on and runs the tests against the offline provider, in a temporary home.

Every page is here. It has not replaced the GPUI Kit app: see `docs/plans/gpuix-ui.md`.
