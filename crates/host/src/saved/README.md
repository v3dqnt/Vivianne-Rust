# host/src/saved

What the app remembers between launches. Each file is read once or on demand and a missing or damaged one is empty.

- `ui_state.rs`: the model last used, thread controls, banners, diff and appearance choices.
- `composer.rs`: each thread's message box in `~/.viv/agent/composer/<id>.json`: the draft (at most 100,000 characters), thinking level, mode and model. A damaged, newer or oversized file reads as empty; an empty box removes the file; one for a gone conversation goes after 60 days.
- `appearance.rs`: mode, interface size, density, width and visual replies.
- `diff_prefs.rs`: how diffs are shown, and hiding whitespace-only edits.
- `layout_prefs.rs`: the sidebar's side and changed shortcuts (`layout_prefs_tests.rs`).
- `profile.rs`: the person's name, photo and banner (`profile_tests.rs`).
- `picture.rs`: choosing and cutting the part of a picture to use.
- `shortcuts.rs`: the shortcut list, how typed keys are read and refused (`shortcuts_tests.rs`).
