# app/src/screens/changes

The Changes page: one Timeline, newest first, of what is not committed, the agent's edit moments and the repository's
commits, with the picked file's diff beside it. It looks again every two seconds while it shows.

| File | Holds |
| --- | --- |
| `Changes.tsx` | the page and its timer |
| `store.ts` | what was found, what is picked, the moves (one at a time) and the boxes |
| `WorkingTree.tsx` | the left column in one order: counts, "Ready to commit?", one primary Commit with Review beside it and the rest under a "more" menu (`tree-more`), then the files, each with a tick box and icon buttons for stage, unstage and discard |
| `Timeline.tsx`, `parts.tsx` | moments, commits and pull requests, and their rows |
| `Feed.tsx` | the default view: a flat entry per moment, commit or pull request (who, what was asked, what changed, what became of it); no cards |
| `Detail.tsx` | the picked file's diff, with the review's findings under their lines, viewed, and asking Vivianne about a line |
| `Review.tsx`, `ready.ts` | the review before a commit (findings by severity, fix, dismiss), and "Ready to commit?": what to look at, which warns and never blocks. Findings are one line each, grouped by severity |
| `dialogs.tsx` | the question before a discard, and the commit box |

The review uses the reviewer model chosen in Settings; a press asks it, nothing else does. Nothing is sent to a thread before the person chooses it.

Not here yet: the Files tab, copying a commit's hash and opening it on GitHub.
