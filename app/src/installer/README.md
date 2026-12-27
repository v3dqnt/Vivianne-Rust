# app/src/installer

Vivianne's own installer: a second small app in the same renderer and theme as Vivianne, compiled to one exe (`bun installer/build.ts`) that carries the files it installs.

| File | Holds |
| --- | --- |
| `payload.ts` | the packed files: how they are packed, and how they are written out with progress |
| `system.ts` | Windows: shortcuts, the uninstall entry, the `vivianne://` link, `PATH` |
| `steps.ts` | `install` and `uninstall`: what they do, in order, and what they report |
| `handoff.ts` | what is started just before the installer ends: the app, and the deletion of what is running |
| `Installer.tsx` | the pages: welcome, options, progress, done (and the same for removing) |
| `main.tsx` | opens the window |
| `launch.ts` | what the compiled exe starts at: unpacks the two native files it needs, then `main.tsx` |

The installer never touches `~/.viv` (settings, threads, keys) unless the person ticks "Also delete my settings and threads" when removing.
