# ui-git

The Git tab: the project's repository on one page. Its own crate, so a change to it rebuilds this crate and the app on top, not the rest of the screens. The code is in `src/`.

It has four tabs, all about GitHub: Pull requests, Actions, Issues and Releases (`hub/`), and the pull request dialog (`compose.rs`). What changed locally, the working tree with stage, unstage, discard and commit, and the commits, is not here: it is on the Changes page (`ui-panels/src/history`).

`hub/review.rs` is the Review tab of a pull request: a second model reviews it (`vivianne_runtime::review`, `docs/plans/pr-review.md`).
