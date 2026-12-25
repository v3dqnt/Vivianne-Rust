# app/src/screens/issues

Issues from GitHub, and those assigned in Linear. It takes what it asks, so tests give it stand-ins. What GitHub, Linear and
their people wrote is a stranger's text, shown as written.

| File | Holds |
| --- | --- |
| `Issues.tsx` | the page |
| `store.ts` | the list and how it is found, the picked issue, edits in place, a new issue's draft, several at once, Linear's |
| `query.ts` | search, filters, grouping, order and the board's columns, as pure functions |
| `List.tsx`, `Board.tsx` | the list (find, three filter menus, a Display menu for group and order, pick several; one virtual list, Open/Closed on the left and list/board icons on the right) and the board (no column boxes) (To do, In progress, Done, worked out from GitHub) |
| `Detail.tsx` | one issue: start (the one primary) or plan with Vivianne, a "more" menu (`issue-more`: branch, copy branch, close, edit, open), labels, assignees and priority, linked pull requests, comments |
| `boxes.tsx` | the new issue's box, and the box that counts the issues before a move |
| `Linear.tsx` | Linear's issues: found, started the same way, read-only |

Priority is a label like `priority: high`, so it lives in GitHub; a label the repository lacks is offered, never made without a press.
The board has no status of its own. Not tried against GitHub or Linear.
