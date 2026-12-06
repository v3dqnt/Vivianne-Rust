# tools/reflect

What the computer and browser tools learn from their own runs.

- `mod.rs`: takes a note of each call (the tool, whether it worked, the kind of failure from a fixed list, never its text, the site's host and never its address), groups the notes into runs, and seals a reflected run into a compressed file.
- `learned.rs`: the do's and don'ts a model wrote from a finished run, checked (size, wording that goes around a check, secrets) and merged by what keeps coming back. Kept in a file of its own, beside the vendor's guide and never inside it, so an update of the vendor's text does not overwrite them; they are joined at the time the agent is built, and marked as learned on an older version when the vendor's guide or program changed since.

Advice only. The guards of the two tools (what may be typed, which addresses open, what asks for approval) are code, and nothing here reaches them.

- `vendor.rs`: the programs' version strings (asked once a day), and the failure screenshots: a picture of the whole screen after a failed desktop call, taken in the background, kept on this machine for 14 days and then deleted. No model sees them.
- `skillfile.rs`: writes `~/.viv/skills/agent-browser/SKILL.md` as Vercel's own `skill-data/core/SKILL.md` for the installed version (fetched once per version from its repository at that tag) with the learned advice after it, so a vendor update and a lesson from this machine end up in one file. A skill of the same name that was not written here is left alone. The desktop program has no skill file.
