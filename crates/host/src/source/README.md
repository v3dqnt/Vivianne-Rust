# host/src/source

A project's repository for the Git, Reviews and Issues pages. What changed locally is `panels/history`.

| File | Holds |
| --- | --- |
| `overview.rs` | the branch, the pull or push it needs, switching branches, opening a pull request |
| `status.rs` | what GitHub says about the current branch: its pull request, checks and counts |
| `pulls.rs` | pull requests and one of them. Tests in `pulls_tests.rs` |
| `issues.rs` | issues |
| `actions.rs` | Actions runs, jobs, logs, and extra repositories. Tests in `actions_tests.rs` |
| `releases.rs` | releases |
| `merge.rs` | squash and merge with the message shown first |
| `review.rs` | a second model's review and its guide |
| `linear.rs` | Linear issues assigned to the person |
| `github.rs` | one call to GitHub and reading its answer |
| `logs.rs` | cleaning log lines and the extra-repositories file |

Calls to GitHub use the saved GitHub token. An interface asks for named operations only: it never gives a path.
