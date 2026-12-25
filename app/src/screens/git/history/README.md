# app/src/screens/git/history

The Git client's History: every commit with its graph, and the picked one. The commits are read and held by `crates/git`; this draws the rows in sight.

| File | Holds |
| --- | --- |
| `History.tsx` | the page: which branch, the search, the list and the picked commit |
| `store.ts` | the page's state, and every reading it asks for |
| `Commits.tsx` | the list: rows asked for in blocks as they come near |
| `Graph.tsx` | a row's part of the graph |
| `Refs.tsx` | the branches and tags on a commit |
| `ScopeBox.tsx` | choosing whose commits are listed |
| `CommitView.tsx` | a commit's message, files and diff |
| `when.ts` | days in words |
| `names.ts` | file and branch names made safe to read |
| `history.test.tsx` | the page over real repositories |
