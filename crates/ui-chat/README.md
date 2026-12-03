# ui-chat

The chat: the conversation, the message box, the tool calls and the agent set-up behind them. Its own crate, so a change to it rebuilds this crate and the app on top, not the other screens. The code is in `src/`.

How the conversation is drawn: `typeset.rs` (measure, line height, markdown), `bubbles.rs` (each voice, the plan and its approval, copy and go-back), `voice.rs` (whose words a user message holds), `cards/` (cards in replies), `motion.rs` (opening and closing), `rewind.rs` (going back to a message).

`agent_signin.rs` hands the thread to a coding agent without asking it anything, and signs it in when a turn says it has to be.
