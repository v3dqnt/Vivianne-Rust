# controller

The parts of `Chat` by concern. Each is an `impl Chat` block; the state itself is in `../controller.rs`.

- `work.rs`: background work and the newest run, and stopping a job or a subagent.
- `agent_models.rs`: a coding agent's own models, and switching between them.
