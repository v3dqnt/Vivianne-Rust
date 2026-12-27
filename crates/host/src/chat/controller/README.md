# controller

The parts of `Chat` by concern. Each is an `impl Chat` block; the state itself is in `../controller.rs`.

- `calls.rs`: keeping a finished live voice call with the thread, and setting calls aside after a rewind.
- `phone.rs`: a job from the phone, shown here while it runs.
- `handed.rs`: what handed-over work came to, told to the conversation that asked, never as the person's words.
- `work.rs`: background work and the newest run, and stopping a job or a subagent.
- `agent_models.rs`: a coding agent's own models, and switching between them.
- `composer.rs`: keeping the message box (draft, thinking level, mode, model) per thread and putting it back; a model that cannot be had is skipped, and a coding agent's model is not kept.
- `typed.rs`: sending what the person typed, and letting memory hear it as theirs.
