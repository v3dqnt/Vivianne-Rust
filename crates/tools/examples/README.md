# crates/tools/examples

`run_tools.rs`: runs a file of tool calls, one JSON object `{"tool", "args"}` a line, through the toolbox as the agent
does (arguments tidied, checked, then run) and times each. It asks nobody for approval, so give it a folder made for it.
`demo.jsonl` is a small job (write a script, search, edit, run it) with the call shapes that models get wrong.

    cargo run -p vivianne-tools --example run_tools -- <folder> crates/tools/examples/demo.jsonl
