# tools/tuning

Tools that learn from their own mistakes, inside a fence.

- `problems.rs`: tells, from a tool's schema alone, what was wrong with a call (an argument it does not have, one it left out, one of the wrong type). Values are never kept, only names and types.
- `overlay.rs`: the only thing that may change: a tool's description, notes on its arguments, examples, argument aliases, safe conversions and an error hint. Guard-like names and wording that goes around a check are refused here.
- `ledger.rs`: remembers every mistake and what was tried. A mistake is patched after it is seen often enough, watched for twenty calls, and then closed for good. One that returns is reverted once, then given up on.
- `validate.rs`: checks a model's patch offline, against the recorded argument shapes, before anything is saved.
- `optimizer.md`: what the model that writes patches is told. Compiled in; no project can replace it.

Nothing here changes a tool's code, a permission list, the sandbox, a timeout or a cap.
