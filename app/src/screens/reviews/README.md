# app/src/screens/reviews

The Reviews page: pull requests on the left, the picked one beside them. What GitHub and its people wrote is a
stranger's text, shown as written.

| File | Holds |
| --- | --- |
| `Reviews.tsx` | the page. It takes the repository it asks, so tests give it a stand-in |
| `store.ts` | the list, the picked pull request and what is done to it |
| `PullList.tsx`, `PullView.tsx` | the list (heading, Open/Closed, search; two-line rows: title and age, then number, state, standing and branch), and the picked one: a bar (Summary and Files tabs, "Submit review (n)" only when comments are held, reread, and a "more" menu `more` holding open, checkout, auto-merge, merge and close), its facts, description, conversation, checks and review |
| `Tabs.tsx` | conversation, changed files (findings under their lines, viewed, line comments), checks (the pieces Summary and Files are made of) |
| `needs.ts` | pull requests by what each needs, by one ordered rule |
| `merge.ts`, `MergeLine.tsx` | "Can this merge?" in one line, and the next step as the view's one primary button |
| `walk.ts`, `Walkthrough.tsx` | the walkthrough: files by area, the issues the description closes, Explain this change |
| `SubmitBox.tsx` | a pending review shown whole before it is posted |
| `ReviewTab.tsx` | a second model's review: its state, its press, and the findings that point at no line |
| `MergeBox.tsx` | the message shown before a merge |
| `parts.tsx` | waiting, failing and a person's comment |

Not here yet: opening a new pull request. Not tried against GitHub.
