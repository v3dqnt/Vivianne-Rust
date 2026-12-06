# app/src/screens/chat

A thread.

| File | Holds |
| --- | --- |
| `Chat.tsx` | the transcript over the message box |
| `store.ts` | one open thread's state, kept while it is not on screen |
| `Empty.tsx`, `Working.tsx` | a thread nothing has been said in, and what a run is doing |
| `standIn.ts` | a conversation for tests that only writes down what it is asked |
| `Entry.tsx`, `Said.tsx`, `Reply.tsx`, `Tool.tsx` | what the transcript shows |
| `blocks.ts` | a reply cut at its fenced code, which is drawn wrapped |
| `ToolView.tsx` | what is under a tool call's row, one view per tool |
| `Notices.tsx` | notes, warnings, errors and asking to be allowed |
| `QuoteCards.tsx` | the passages the next message replies to |
| `Planned.tsx` | the frame and approval of a finished plan |
| `Thought.tsx` | the model's reasoning, folded |
| `Cards.tsx`, `ChartCard.tsx` | the cards a reply can hold |
| `Composer.tsx` | the message box |
| `AccessMenu.tsx` | the approval mode and file access selector, and the plan chip |
| `ProjectMenu.tsx` | the project the thread works in, and its branch |
| `ThinkingMenu.tsx`, `ModelMenu.tsx` | how hard the model thinks (and teamwork), which model, and a coding agent's own |
| `Offered.tsx`, `Attachments.tsx` | what `@` and `/` offer, and the files that go along |
| `Standing.tsx` | a waited-for sign-in and undoing the newest run; under the box, the thread's figures |
| `boxes.tsx` | the questions a thread asks |
| `plain.ts` | a reply's words for a screen reader |

`@` and `/` are offered for the end of the text: the library does not say where the caret is.

Exporting is on the thread's row in the sidebar. A tool's view opens and closes at once: the old app's folding movement is not reproduced.
