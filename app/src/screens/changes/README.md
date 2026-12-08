# app/src/screens/changes

The Changes page: one Timeline, newest first, of what is not committed, the agent's edit moments and the repository's
commits, with the picked file's diff beside it. It looks again every two seconds while it shows.

| File | Holds |
| --- | --- |
| `Changes.tsx` | the page and its timer |
| `store.ts` | what was found, what is picked, the moves (one at a time) and the boxes |
| `WorkingTree.tsx` | stage, unstage, discard and the way to the commit box |
| `Timeline.tsx`, `parts.tsx` | moments, commits and pull requests, and their rows |
| `Feed.tsx` | the default view: a card per moment, commit or pull request (who, what was asked, what changed, what became of it) |
| `Detail.tsx` | the picked file's diff |
| `dialogs.tsx` | the question before a discard, and the commit box |

Not here yet: the Files tab, copying a commit's hash and opening it on GitHub.
