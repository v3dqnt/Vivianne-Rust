# cli/src

- `main.rs`: env config, provider choice, prompt loop, event printing.
- `computer_cli.rs`: `viv computer "<command>"` (acts on the screen; asks before anything that could cost).
- `lab_cli.rs`: `viv lab eval|compare` (the task suite and its scores).
- `lab_observe.rs`: `viv lab observe`, loop B's read-only look at saved threads.
- `lab_loop.rs`: `viv lab profile|audit|next` (candidates, profiles, audit, parent pick).
