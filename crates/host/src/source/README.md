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
| `pulls_graph.rs` | the pull request list in one GraphQL request: each row's checks, review decision, conflicts and size, and who is asking |
| `issues_graph.rs`, `issues_write.rs` | the issue list with labels, assignees and what is linked (one GraphQL request); a new issue, an edit and a label, each checked before it is sent |
| `branch.rs` | a branch name made from an issue's number and title (letters and digits only), and making it |
| `submit.rs` | a pending review posted as a comment, an approval or a request for changes, checked first |
| `handover.rs` | the messages that take a finding, a failed check, an issue, a line or a comment to a thread: outside text quoted line by line as data |
| `working.rs` | the review of the uncommitted changes before a commit, and what to look at before committing |
| `kept.rs` | what the pages keep between launches, capped, in `~/.viv/client/developer-pages.json` |
| `github.rs` | one call to GitHub and reading its answer |
| `logs.rs` | cleaning log lines and the extra-repositories file |

Calls to GitHub use the saved GitHub token. An interface asks for named operations only: it never gives a path.
