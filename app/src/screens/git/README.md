# app/src/screens/git

The Git tab: the Git client, with Changes, Reviews and Issues (folders beside this one) under its tabs. The pages here take the repository they ask, so tests give them a stand-in. `history/` is the commits.

| File | Holds |
| --- | --- |
| `GitTabs.tsx` | the row of tabs over every page of the client (the tabs are named in `shell/page.ts`) |
| `Git.tsx` | which of the three pages below shows |
| `Overview.tsx` | the branch, syncing and opening a pull request |
| `Actions.tsx` | workflow runs, here and in watched repositories |
| `Releases.tsx` | releases |

Not tried against GitHub.
