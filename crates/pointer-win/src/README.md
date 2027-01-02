# pointer-win/src

- `keys.rs`: chords to virtual-key codes, text to UTF-16 units.
- `apps.rs`: the fixed list of programs and folders `open` may start; anything else is refused.
- `win.rs`: `WindowsDriver`, `SendInput`, cursor, foreground app and a small screen capture for "did it change?" (Windows only).
- `win.rs` also holds `Hotkey`: a global shortcut (like Ctrl+Space) that works from any program, released on drop.
- `bar.rs`: the command bar's window, a plain Win32 popup over every program, opened by a global shortcut. `unsafe`, like `win.rs`.
