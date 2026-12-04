# ui-chat/src

The chat screen, built on GPUI Kit components. Logic that needs no GPUI is in separate files so it is
unit tested.

- `mod.rs`: `ChatView`: layout, sending and stopping a run, attaching files, wiring agent events into the
  transcript, keeping the view pinned to the bottom.
- `run.rs`: follows a started run, and starts one when a background job ends while the thread is idle.
- `session.rs`: the mode (sent to a coding agent as its plan and bypass settings; our own agent asks through `Agent::answer`), the context breakdown,
  conversation history plus the agent run on tokio; hands the UI an event channel.
- `composer/`: the composer card (attachments, mode, thinking and model menus, voice, send and stop); see its README.
- `menu.rs`: the text box with its `@` and `/` menu (keys tested in `menu_tests.rs`).
- `controls.rs`: file access, the plan chip and agent teamwork, with their confirmations (`controls_tests.rs`).
- `working.rs`: the line above the message box that says what a run is doing and for how long, and the reasoning row.
- `masked.rs`: a message with a credential in it, masked until shown.
- `memory_settings.rs`: the project memory the Memory settings page reads and changes (`memory_settings_tests.rs`: the mapping from the store's state to the page, and dates).
- `items.rs`: transcript items and how agent events change them (tested).
- `transcript.rs`: draws one item: user bubble, assistant reply as markdown (Kit `TextView`, selectable,
  with code blocks), tool row with scrollable output, notice.

The session, transcript model, agent setup, tool-output and card parsing live in `vivianne-host` (`chat/`); nothing here is the only copy of them.
