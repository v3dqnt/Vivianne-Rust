# pointer-win

The Windows side of `pointer`: the mouse, keyboard and screen behind its `Driver` trait, and the list of apps `open` may start.
`keys` and `apps` are pure and tested. `win` is the only file with `unsafe` (it moves the real mouse, so it is not unit tested; the logic around it is, in `pointer::exec`).
Not built on other systems: `tools` falls back to a refusal there.
