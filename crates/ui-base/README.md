# ui-base

What every screen stands on: the theme (`theme/`), the icons, logos and fonts compiled in (`assets.rs`, `icons.rs`, `assets/`), the shared background runtime (`backend.rs`), saved interface state (`ui_state.rs`), the frame meter (`perf.rs`), notifications (`notify.rs`), keyboard reach and the focus ring for clickable rows (`focus.rs`), a failure in words (`error.rs`), the coloured `+N −N` counts of a change (`counts.rs`), words written from changes by the thread's model (`suggest.rs`: a commit message, a pull request), demo data (`demo.rs`), the worst-case data switch (`worst.rs`: a debug build with `VIV_WORST_CASE=1` swaps the sidebar's saved threads, Home's projects and Home's machine labels and threads for the longest and oddest values; wired only there, never into GitHub data; see `docs/plans/ui-accessibility.md`) and the paired-project view (`pair/`). It has no screen of its own and changes rarely, so the crates above it are not rebuilt when it does not change.

`appearance.rs` is the look chosen on Settings, Appearance (mode, interface size, density, width); text sizes go through `theme::rem` so the size setting reaches them.

`diff_prefs.rs` is how every diff is shown (layout, whitespace, folded files, colours), applied by `diff_view.rs`, `counts.rs` and the theme.
