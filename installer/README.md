# installer

Builds Vivianne's own installer: one exe with its own window (the app's renderer and theme, `app/src/installer`) that carries the files it installs.

## What gets installed

- `vivianne.exe`: the app, compiled by `bun build --compile` from `app/src/launch.ts`. It needs `native/` beside it.
- `native/`: `vivianne.node` (the Rust add-on), `gpuix-native.win32-x64-msvc.node` (the window library) and `viv-sandbox-run.exe`.
- `viv.exe`: the command line, put on the person's `PATH` unless they turn that off.
- `uninstall.exe`: a copy of the installer, which Settings, Apps runs with `--uninstall` to remove everything.

It installs for one user, with no administrator prompt, into `%LOCALAPPDATA%\Programs\Vivianne`. Settings and threads are in `~/.viv`, which the installer never touches unless the person ticks "Also delete my settings and threads" when removing.

## Building

`bun installer/build.ts` stages everything in `installer/stage/`, packs it into `payload.bin`, and compiles `installer/out/Vivianne-<version>-setup.exe`. The version is the workspace version in `Cargo.toml`. `--skip-rust` reuses what is already in `target/release`.

`bun installer/feed.ts <installer> <signature file> <public url>` writes `latest-rs.json`, the feed the app's Settings, Updates page reads (`crates/host/src/settings/updates.rs`). The signature is made with the release key, which is not in this repository.

## Files

- `build.ts`: stages the files, packs them, compiles the installer.
- `feed.ts`: writes the update feed for a signed installer.
