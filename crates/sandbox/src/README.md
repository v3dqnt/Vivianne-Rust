# sandbox/src

- `policy.rs`: the three file modes, writable folders, one-step escalation and the words the model is told.
- `confine.rs`: wrapping a command with `bwrap` or Seatbelt; refused where no backend runs.
- `container.rs`: the opt-in container backend (`VIV_SANDBOX_IMAGE`; `docker run` through Kiri, Docker or Podman); wins over the native backend when an engine answers.
- `env.rs`: the scrubbed environment every child starts from.
- `output.rs`: bounded output tails with private spill files.
- `tree.rs`: owning a process and everything it starts (job object or process group).
- `spawn.rs`: starting a program and terminating it; `launch` starts one without reading it yet (`attach` does), `spawn` does both; `spawn_tests.rs` runs real processes, `launch_tests.rs` the split.
- `identity.rs`: which file a path names (volume and file number), to tell a recreated folder from the original.
- `runner.rs`, `windows/`: the Windows confinement runner; `bin/` builds it alone for tests.
