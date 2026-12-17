# tools/src/economy

Fewer turns and smaller results, without changing what a tool means. Pure functions over text: no tool is called here, nothing is read except the source lines a failure names.

- `compact.rs`: what a finished command says, cut to what a model needs. A pass is one line; a failure keeps the lines around each error and the tail, and fits a byte budget.
- `hydrate.rs`: the few source lines around each `file:line` a failure names, so the model does not read the file to see them.
- `budget.rs`: one byte budget shared fairly by several results (short ones whole, long ones share the rest).
- `outline.rs`: a source file's symbols with their line ranges, from its own text; the bodies are not shown.

An experiment, off unless `economyTools` is on (see `docs/cli-shape.md`). Used by `edit` (its `verify` check), `read` (several files at once, outlines, symbols) and `shell`'s long output.
