# app/scripts

`addon.ts` builds the Rust add-on into `native/`; `test.ts` builds it and runs the tests in a temporary home.
- `register-links.ts`: makes `vivianne://` links open this app on Windows (one key under the current user; `--remove` undoes it). Run by hand only.
