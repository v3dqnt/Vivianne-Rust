# tools/tests

`helper.rs`: a sandbox helper that is not there is not named.

`tuning.rs`: the whole self-tuning loop against a private home: record, patch, watch, revert.

`shell_spare.rs`: the shell's pre-started PowerShell against real processes (Windows): nothing carries over, it is not used under a changed sandbox, it is retired cleanly.

`shell_spare_parity.rs`: a spare answers as a cold shell does; an ignored test prints the timings.

`shell_spare_gap.rs`: a spare is not sent a command if the protected folders or the mode changed after it was set aside.
