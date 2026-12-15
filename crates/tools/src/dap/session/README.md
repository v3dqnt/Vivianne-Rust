# session

Parts of `session.rs` split out to keep it under the 600-line limit.

- `events.rs`: reacting to what the debug adapter reports.
- `startup.rs`: starting a session.
- `breakpoints.rs`: setting and removing breakpoints.
- `stepping.rs`: resuming, stepping and looking at frames and variables.
- `children.rs`: child sessions and running programs in a terminal.
- `advanced.rs`: instruction and data breakpoints, memory, modules and other less common requests.
- `registry.rs`: the open sessions, one per thread, and the loops that feed them.
