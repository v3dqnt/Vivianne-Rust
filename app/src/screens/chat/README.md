# app/src/screens/chat

A thread.

| File | Holds |
| --- | --- |
| `Chat.tsx` | the transcript over the message box |
| `store.ts` | one open thread's state, kept while it is not on screen |
| `Entry.tsx`, `Reply.tsx`, `Tool.tsx` | what the transcript shows |
| `Composer.tsx` | the message box |
| `Offered.tsx`, `Attachments.tsx` | what `@` and `/` offer, and the files that go along |
| `Standing.tsx` | a waited-for sign-in, undoing the newest run, the thread's figures |
| `boxes.tsx` | the model and thinking choice, and the questions |
| `plain.ts` | a reply's words for a screen reader |

`@` and `/` are offered for the end of the text: the library does not say where the caret is.

Not here yet: cards, the tools' own views (a call shows its plain output), going back to before a message, exporting.
