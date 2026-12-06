# memory/src

Project and user memory: the store (SQLite, keyword and vector search), recall with rank fusion, reconciling a new fact with old ones on write, beliefs, pages, reflection, and the sleep-time upkeep. `capture.rs` writes a note after every turn and when a conversation is condensed, and brings earlier memory in with a request; `agent.rs` is the model's tools; `writes.rs` keeps writers apart and forgets one memory. `follow.rs` indexes memory again when the embedding engine changes. See `../README` of the workspace for how it is used by the agent.
