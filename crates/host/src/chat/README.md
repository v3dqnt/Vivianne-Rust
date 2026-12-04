# host/src/chat

A conversation with whatever answers it, with nothing drawn.

- `session.rs`: the conversation and what answers it (Vivianne's loop or a coding agent); `turn.rs`: usage and the task
  ledger around a turn; `harness.rs`: a coding agent's turn; `own_tools.rs`: what a coding agent is offered.
- `controller.rs`: a conversation as an interface drives it, and the stream of what changed (tested in `../../tests/chat/`);
  its parts by concern are in `controller/`.
- `models.rs`: the models and coding agents to pick from.
- `attachments.rs`: files sent with a message.
- `setup.rs`: builds the agent a thread talks to. `demo.rs`: an offline provider with a canned reply.
- `items.rs`: what the transcript shows and how events change it. `toolcalls.rs`: tool output read into shapes. `headers.rs`: what a tool call's row says.
- `cards/`: the fenced blocks drawn as cards. `usage.rs`: the thread's usage line. `text.rs`: small shared wording.
