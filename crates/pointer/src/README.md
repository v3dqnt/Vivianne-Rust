# pointer/src

- `step.rs`: a batch of 1 to 8 steps (click, type, press, scroll, open ...) on a 0 to 1000 grid, read and checked before anything runs.
- `chord.rs`: key chords, many spellings to one.
- `cost.rs`: what a step could cost (pay, delete, run, send ...) from the control's name, the app in front and the key; the model's own `effect` can only add a question.
- `guard.rs`: which steps are put to the person, the repeat rules (a batch asked again, a click that changed nothing).
- `watch.rs`: has the person taken the mouse back (5, 10 or 16 pixels by mode).
- `screen.rs`: the 0 to 1000 grid onto pixels.
- `exec.rs`: runs a checked batch against a `Driver` (the screen and input devices) and an `Approver` (the person); stops on refusal, takeover or no visible change.
- `local.rs`: plain commands ("open chrome then press ctrl+l") into steps, no model.
- `frame.rs`: did the screen change (the Opensky pixel rule).
- `vision.rs`: the look, ask, act loop for requests that need eyes. The model sits behind `Eyes`, so a local fine-tune or any provider plugs in.
- `bar.rs`: the command bar's two sides (`Event` from the person, `Surface` the window), so the window and what runs behind it are built apart.
