# Vivianne.rs

Native Rust rewrite of Vivianne (GPUI UI, no webview, no Tauri).

| Folder | What |
|---|---|
| `crates/` | The app: the Cargo workspace members the person runs |
| `cloud/` | What runs on a server: the hub and its database migrations |
| `docs/` | Architecture and the CLI reference |
| `TODO.md` | The open work: one checklist for everything not built yet |
| `.github/` | CI |

Gate for every change: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

Rule: every folder has a `README.md` (CI enforces it).
