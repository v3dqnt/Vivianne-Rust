# ui-panels/src/terminal

- `mod.rs`: the `TerminalView`: draws the screen, takes key presses and scrolling, keeps the size in step with the
  window. The shell, screen and keys are in `host/src/panels/terminal`.

Not done yet: measuring the real character size instead of the fixed estimate in `mod.rs`.
