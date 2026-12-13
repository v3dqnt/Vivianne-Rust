# Source control settings, and no agent credits in merges

Asked 2026-12-02, with screenshots of a settings page: Version control, Source control providers, Issue trackers, Commits & pull requests. Plus: remove recognised agent credit lines from merge and squash messages on hosts that support it, keeping human co-authors, including auto-merge; not merge queues, stacked merges or existing commits. Every setting applies to all projects or to one.

## Facts checked on the web (and what is not)

- GraphQL `mergePullRequest` takes `commitHeadline` and `commitBody` ("if omitted, a default message will be used"); `enablePullRequestAutoMerge` takes the same, defaults to MERGE, has `includeStack` (false), and ignores the texts when merging through a merge queue; `PullRequest.isMergeQueueEnabled` exists ([GitHub's published GraphQL schema](https://docs.github.com/public/fpt/schema.docs.graphql)).
- REST's `commit_message` is described as extra detail appended to GitHub's message ([Merge a pull request](https://docs.github.com/en/rest/pulls/pulls)), so REST is not used for this.
- The default squash message follows `squash_merge_commit_title` and `squash_merge_commit_message` ([repository fields](https://docs.github.com/en/rest/repos/repos)); a PR lists at most 250 commits.
- **Not documented:** whether GitHub adds co-author lines of its own to a custom message. The app reads the merge commit afterwards and says so if an agent line survived.
- Agent addresses come from blogs and repository docs, not all vendor documentation ([attribution guide](https://raw.githubusercontent.com/shaka-project/shaka-player/HEAD/AGENT-ATTRIBUTION.md), [Codex](https://codex.danielvaughan.com/2026/03/28/codex-cli-commit-attribution/)); the "Generated with [Claude Code]" footer is the one this repository's own pull requests carry. Devin's address was not found.
- PR templates: root, `docs/` or `.github/` ([GitHub docs](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/creating-a-pull-request-template-for-your-repository)).

## Scope of a setting

`~/.viv/agent/source-control.json`: `{ all: {...}, projects: { "<folder>": {...} } }`. A project holds only what it overrides; unset means "as all projects". The page has a switch at the top: **All projects** or **This project (<name>)**, and in project scope each row says "Same as all projects" until changed, with a way back. Never read from the repository's own files, which others write.

## Slices, in order

1. **Credits** (the named feature). `runtime/src/credits.rs`: pure `strip(message) -> (message, removed)`: only trailers and footers that match a recognised agent address or exact footer; humans, `Signed-off-by` and unknown addresses stay. Setting "Remove agent credits when merging", on by choice. On the app's squash: build the message from the PR title and its commits as GitHub would, strip, send `commit_title` and `commit_message`. Add "Enable auto-merge" (GraphQL, SQUASH) sending `commitHeadline`/`commitBody`. Merge queue on the base: say the setting does not apply, send nothing. Existing commits are never rewritten. Merges an agent runs itself in a shell, and merges on github.com, are not covered, and the setting says so.
2. **Writing**: "Commit and pull request writing": Repository conventions (the last subjects of the branch go to the writer with "match these") or Plain; "Follow pull request templates"; "Writer model" (off: the thread's model). All feed `ui-base/src/suggest.rs`.
3. **Version control and providers**: a settings page that detects `git`, `jj`, `gh`, `glab`, `tea`, `fj`, `az`, `cafe`, `origin` with their version and sign-in state, off the UI thread, with install hints. Only GitHub is used by the app; the others show "Found, not used by Vivianne yet" and have no switch that pretends otherwise. Jujutsu: used in repositories that have it beside Git.
4. **Linear**: a personal API key (stored as other keys are), and the Issues page can list its issues. 
5. **Review guides (beta)**: a Guide tab on a pull request where the writer model explains the change and names decisions to check, reusing the reviewer's diff cut and safety.

## State on 2026-12-03

Built: the scope mechanism; removing agent credits on this app's squash merge and auto-merge; writing by repository conventions, pull request templates and a writer model; the Source control page with a row per detected tool, a refresh, and a GitHub switch (off: the app asks GitHub nothing for that project); Linear by a personal API key, listing the open issues assigned to the person on the Issues page; review guides (beta) as an Explain this change button on a pull request, not a tab; the reviewer, its trigger and its thread.

Not built: working with GitLab, Forgejo, Gitea, Azure DevOps, GitCafe, Cursor Origin, Bitbucket, or Jujutsu without Git beside it (their rows say so and have no switch). Not covered by design: merge queues, stacked pull requests, existing commits, merges made on github.com or by an agent's own command.

Checked 2026-12-03: the Linear query passes Linear's own validation without a key (only authentication is refused); it has not been run with a real key.

Installing from the page (2026-12-03): a missing tool has an Install button where winget (Windows) or Homebrew (macOS) has its package; the command is shown and run only on a second click. No button for Forgejo on Windows, Azure DevOps on macOS, GitCafe, Cursor Origin, Bitbucket, or on Linux. Package ids checked with `winget show` and formulae.brew.sh. No real install has been run.
