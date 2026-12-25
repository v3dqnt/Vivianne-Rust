# Kanban micro-app

A small board the agent can use. It shows what a micro-app can do: offer tools to the agent, keep a panel up to date, and serve its own page.

- `kanban.mjs`: the app (Node 22, uses `../sdk.mjs`). Tools: `kanban_add`, `kanban_move`, `kanban_list`. Panel: the board as columns of cards in the desktop app's Apps page, each card with a button for every other column, and as text for `viv apps panels`; presses are collected with `panel.actions`. Page: a board on `127.0.0.1` (the address is printed), where cards can be moved by click.
- Run: `viv apps serve` in one terminal, `node docs/micro-apps/kanban/kanban.mjs` in another, then `viv apps approve kanban --project <folder> --code <code>` with the code it prints.
- State: one board per project, in `<VIV_HOME>/apps/kanban/projects/<project>/board.json` (`store.dir`), never in the project. A tool's optional `project` picks the board; without it, the first folder the person approved.
