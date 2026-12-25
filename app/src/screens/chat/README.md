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
| `Queued.tsx` | what was said during a turn and waits for it to end, each with Read now and a way to take it back |
| `Panel.tsx` | the one card a plan, a question, an approval and another model's review sit in: a tinted mark, a heading, room around what is decided; the ones the person is asked about come in as they appear |
| `kinds.ts` | the one table that places a tool call as looking, changing, running or reaching out, and gives it its icon; `Tool.tsx` tints a 24px tile with the kind's hue and sets the words 40px in, where the output below also starts |
| `Lists.tsx`, `Tables.tsx`, `listing.ts` | lists and tables drawn by hand from the parsed markdown: dot, ring and square marks, numbers and task boxes in a hanging column; a table as a card with a header ground, hairline rows and the markdown's own alignment. `Inline.tsx` is the markdown element they share with `Reply` |
| `debugThread.ts` | the `/ui-debug` thread: every kind of tool call, plan, card and markdown, to see how it all looks |
| `Planned.tsx`, `PlanCard.tsx` | the frame and approval of a finished plan; a plan sent through `present_plan` as a card of its own, with the advisor's review and its approval |
| `Thought.tsx` | the model's reasoning, folded |
| `Cards.tsx`, `ChartCard.tsx` | the cards a reply can hold |
| `Composer.tsx` | the message box |
| `AccessMenu.tsx` | the approval mode and file access selector, and the plan chip |
| `ProjectMenu.tsx` | the project the thread works in, and its branch |
| `ModelMenu.tsx` | which model, a coding agent's own included, the effort, and agent teamwork, in the shared `ui/modelPanel` |
| `Offered.tsx`, `Attachments.tsx` | what `@` and `/` offer, and the files that go along |
| `Standing.tsx` | a waited-for sign-in and undoing the newest run; under the box, the thread's figures |
| `UndoBox.tsx` | undoing the newest run, or going back to a message: the files to put back, ticked or not, the change each would lose, and the messages a rewind cuts |
| `keptBox.test.ts` | the box kept for the next launch: restore into an empty box, a rest before saving, nothing kept after a send |
| `boxes.tsx` | the questions a thread asks |
| `plain.ts` | a reply's words for a screen reader |

`@` and `/` are offered for the end of the text: the library does not say where the caret is.

Exporting is on the thread's row in the sidebar. A tool's view opens and closes at once: the old app's folding movement is not reproduced.
| `Media.tsx` | what generate_media made: pictures in place, clips and sounds as a card that opens in the system player |
- `voice.ts`: the message box's voice: dictation puts words in the draft; live hands the voice's tasks to the agent as ordinary messages (`store.ask`) and gives the reply back. How loud the call is has a store of its own, so a new level redraws nothing.
- `voiceTools.ts` and `voiceHelpers.ts`: what the live voice can do besides asking the agent (model, mode, reasoning, teamwork, advisor, council, plan, stop); each answers from what the store or the settings show afterwards. `callLog.ts` and `CallCard.tsx`: the words and tasks of a call, kept with the thread, and the card that shows them with a Play button for the recording.
- `LiveCall.tsx`: what the message box shows during a call: what it is doing, the last words of each side, the end button, and the mode, model and thinking level.
- `Waveform.tsx`, `wave.ts`: the light out of the top of the box during a call. `wave.ts` is pure (moods, heights, colours, pixels); `Waveform.tsx` sends the pixels to an `<img>` 60 times a second without React, or one still picture per mood under reduced motion.
