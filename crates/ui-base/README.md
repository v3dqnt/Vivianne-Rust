# ui-base

What every screen stands on: the theme (`theme/`), the icons, logos and fonts compiled in (`assets.rs`, `icons.rs`, `assets/`), the shared background runtime (`backend.rs`), saved interface state (`ui_state.rs`), the frame meter (`perf.rs`), notifications (`notify.rs`), demo data (`demo.rs`) and the paired-project view (`pair/`). It has no screen of its own and changes rarely, so the crates above it are not rebuilt when it does not change.
