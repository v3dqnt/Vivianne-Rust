# .cargo

Build settings for every `cargo` command here. `config.toml` points Windows builds at `rust-lld`, a faster linker: linking the app is a large share of each rebuild. If a link ever fails because of it, delete the file.
