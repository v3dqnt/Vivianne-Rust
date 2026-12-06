# host/src/saved

What the app remembers between launches. Each file is read once or on demand and a missing or damaged one is empty.

- `ui_state.rs`: the model last used, thread controls, banners, diff and appearance choices.
- `appearance.rs`: mode, interface size, density, width and visual replies.
- `diff_prefs.rs`: how diffs are shown, and hiding whitespace-only edits.
- `layout_prefs.rs`: the sidebar's side and changed shortcuts (`layout_prefs_tests.rs`).
- `profile.rs`: the person's name, photo and banner (`profile_tests.rs`).
- `picture.rs`: choosing and cutting the part of a picture to use.
- `shortcuts.rs`: the shortcut list, how typed keys are read and refused (`shortcuts_tests.rs`).
