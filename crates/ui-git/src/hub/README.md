# shell/src/git/hub

The GitHub tabs, shown on the Git page and, for Issues and Reviews, as pages of their own from the sidebar. Each is
a list on the left and the picked item on the right, read from GitHub as it is opened. GitHub's text is strangers':
names and titles are plain text. The shapes they are drawn with are in `../page.rs` and `../ui.rs`.

- `mod.rs`: what the tabs share and the event they raise.
- `prs.rs`: pull requests: the list and what is read for the picked one.
- `pr_detail.rs`: the picked pull request: conversation, changed files with their diffs, checks, and its actions.
- `issues.rs`: issues: the list, a new one, labels, and the picked one with its comments.
- `linear.rs`: Linear's issues on the Issues page, when a key is saved.
- `review.rs`: the second model's review of a pull request. `guide.rs`: the explanation of it (beta).
- `actions.rs`: workflow runs, their jobs and logs (`actions/` draws one run). `logs.rs`: its helpers without drawing.
- `releases.rs`: releases.
