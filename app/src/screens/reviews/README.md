# app/src/screens/reviews

The Reviews page: pull requests on the left, the picked one beside them. What GitHub and its people wrote is a
stranger's text, shown as written.

| File | Holds |
| --- | --- |
| `Reviews.tsx` | the page. It takes the repository it asks, so tests give it a stand-in |
| `store.ts` | the list, the picked pull request and what is done to it |
| `PullList.tsx`, `PullView.tsx` | the list (heading, Open/Closed, search), and the picked one: a bar of tabs and actions, its facts, description, conversation, checks and review |
| `Tabs.tsx` | conversation, changed files, checks (the pieces Summary and Files are made of) |
| `ReviewTab.tsx` | a second model's review, and sending findings to a thread |
| `MergeBox.tsx` | the message shown before a merge |
| `parts.tsx` | waiting, failing and a person's comment |

Not here yet: opening a pull request or a check in the browser, opening a new pull request. Not tried against GitHub.
