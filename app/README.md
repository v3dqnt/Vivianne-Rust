# app

The interface in TypeScript on GPUIX (see `docs/plans/gpuix-ui.md`). It draws, and asks Rust to do things.

- `bun install`: the packages, at the versions in `bun.lock`.
- `bun run start [folder]`: builds the add-on and opens the app on a project.
- `bun run test`: builds the add-on and runs the tests against the offline provider, in a temporary home.

So far: the window, the sidebar, threads, Changes and Reviews. The other pages say they are not built yet.
