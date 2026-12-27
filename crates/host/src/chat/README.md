# host/src/chat

A conversation with whatever answers it, with nothing drawn.

- `stopped.rs`: what a stopped run added is taken back out of the saved thread.
- `session.rs`: the conversation and what answers it (Vivianne's loop or a coding agent); `turn.rs`: usage and the task
  ledger around a turn; `harness.rs`: a coding agent's turn; `own_tools.rs`: what a coding agent is offered.
- `remembering.rs`: the project's memory around a turn.
- `controller.rs`: a conversation as an interface drives it, and the stream of what changed (tested in `../../tests/chat/`);
  its parts by concern are in `controller/`.
- `models.rs`: the models and coding agents to pick from.
- `attachments.rs`: files sent with a message.
- `pictures.rs`: the pictures among them, kept in the attachments store so the model gets them as pictures (a model the saved list says takes none gets a line naming the file).
- `shown.rs`: a message as it is to be drawn: masked, its quotes apart, and whose voice it is.
- `setup.rs`: builds the agent a thread talks to. `demo.rs`: an offline provider with a canned reply.
- `calls.rs`: live voice calls kept with a thread (record, MP3, put back where they happened, set aside on a rewind, removed with the thread). `items.rs`: what the transcript shows and how events change it. `toolcalls.rs`: tool output read into shapes. `headers.rs`: what a tool call's row says. `bodies.rs`: what is shown under it.
- `cards/`: the fenced blocks drawn as cards. `usage.rs`: the thread's usage line. `text.rs`: small shared wording.
