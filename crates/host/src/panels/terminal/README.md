# host/src/panels/terminal

A real shell, built on `alacritty_terminal` (it runs the pseudo terminal and emulates the screen). No UI types.

- `session.rs`: starts the shell (PowerShell on Windows, `$SHELL` elsewhere) in the project folder and copies the
  screen out for drawing.
- `screen.rs`: cells, colours and folding a line into styled spans.
- `keys.rs`: key press to the bytes a program expects.
- `live.rs`: the terminal as an interface holds it: answers the program's queries, says when to draw again, and
  gives each line as runs of one style.

Not done yet: selecting and copying text, pasting, and mouse reporting for full-screen programs.
