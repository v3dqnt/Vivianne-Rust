# app/src/ui

Controls and the look, shared by every screen. Colours come from Rust (`DESIGN.md`); screens pick none of their own.

| File | Holds |
| --- | --- |
| `theme.tsx` | the look, the ground a window is drawn on, and the corner radii |
| `text.tsx` | text in the type scale, and a cut-off line that says the whole of itself |
| `button.tsx` | icon buttons, buttons with words and list rows (Up and Down move along them) |
| `dropdown.tsx` | one of a list on a button; a number stepped up and down |
| `floating.tsx`, `menu.tsx`, `menuButton.tsx` | what floats from a button, a list of choices there, and the button |
| `overlays.ts` | whether a box or a menu is open, so a page's own Escape waits for it |
| `raised.ts` | the shadows: soft, raised, lifted, floating, sunk |
| `panes.tsx` | a page of two cards, and a message box for anything else that is sent |
| `field.tsx`, `secret.tsx`, `dialog.tsx` | a box to type in, one for a key, and one over the window |
| `controls.tsx` | on and off, one of a few, a kept value, a question first |
| `page.tsx`, `resource.ts` | a page's shapes, and what it reads and does |
| `harness.tsx` | a screen drawn offscreen, for tests |
| `patch.tsx`, `diffLines.ts` | a unified diff, wrapped, with its text for a screen reader |
| `code.tsx` | code, wrapped, without syntax colours |
| `looked.ts` | for tests: what is drawn, and which parts are edged with a line |
| `state.ts` | a screen's state outside React |
| `icon.tsx` | the icons, from `icons/` |
| `frame.tsx`, `window.ts` | the window's own title bar: its buttons, where it is dragged from, and what moves it |
| `layout.ts` | sizes for panes that take the room left over, without the cost of working it out at every level |
| `spinner.tsx` | the busy mark |
| `motion.tsx` | what moves as it appears, how far and for how long |
