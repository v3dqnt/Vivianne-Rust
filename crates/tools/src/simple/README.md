# simple

- `background.rs`: how `shell` runs a command, in the foreground or as a background job.
- `timeout_tests.rs`: the `shell` timeout when a call gives none (the saved default, kept under the maximum).
- `spare.rs`: a PowerShell started ahead for the next call (Windows), used only under exactly the sandbox it was started under; `Shell::with_spare` turns it on.
- `workspace.rs`: the project folder the tools may touch, and keeping paths inside it.
- `ahead.rs`: the spare set aside for one call, sent to only once the call is admitted, and the note for a command that ended strangely in one.
- `launch.rs`: the platform shell wrapped for the sandbox mode, and the settings for the waiting spare.
