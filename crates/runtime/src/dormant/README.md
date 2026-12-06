# runtime/dormant

Old threads shrink. A thread untouched for 90 days keeps its name and gets a context file (folders worked in, files edited, commands, what was done, what is still open) and a short summary in place of its messages and tool results. Opening it gives the model that file.

- `digest.rs`: builds the context file from the tool calls, takes the model-written summary, and renders it.
- `mod.rs`: which threads are due, shrinking one (written and read back before the log is replaced), restoring while the compressed copy is kept, and forgetting copies after 30 days.

`restorable` lists the shrunk conversations whose whole copy is still kept; `restore` puts one back and counts it as touched, and refuses a conversation that was carried on since it shrank. Settings, Reliability, has the button.
