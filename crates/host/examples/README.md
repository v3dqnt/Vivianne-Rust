# host/examples

`memory_talk.rs` plays conversations through a real chat with a coding agent, with memory on, and prints what was said, which of Vivianne's tools were called and what memory holds at the end. It calls a model, on the person's own sign-in, so it is run by hand. Use a home of its own that has the agent's install in `agents/`:

```
VIV_DEMO=1 VIV_HOME=<folder> cargo run -p vivianne-host --example memory_talk -- talks.json claude-acp haiku
```

With `demo demo` for the last two it plays them against the built-in stand-in, which shows only that they play.

`talks.json` holds sixteen conversations, written before any model had played them; `want` says what a right run shows. It is a list of `{"name", "steps": [{"in": "folder", "say": "words", "same": true}]}`: `in` names a project, and `same` goes on in the conversation before it instead of beginning a new one.
