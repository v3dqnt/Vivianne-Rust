# app/src/ui

Controls and the look, shared by every screen. Colours come from Rust (`DESIGN.md`); screens pick none of their own.

| File | Holds |
| --- | --- |
| `theme.tsx` | the look, the ground a window is drawn on, and the corner radii |
| `text.tsx` | text in the type scale, and a cut-off line that says the whole of itself |
| `button.tsx` | icon buttons, buttons with words and list rows (Up and Down move along them) |
| `dropdown.tsx` | one of a list on a button; a number stepped up and down |
| `floating.tsx`, `menu.tsx`, `menuButton.tsx` | what floats from a button, a list of choices there, and the button |
| `field.tsx`, `secret.tsx`, `dialog.tsx` | a box to type in, one for a key, and one over the window |
| `controls.tsx` | on and off, one of a few, a kept value, a question first |
| `page.tsx`, `resource.ts` | a page's shapes, and what it reads and does |
| `harness.tsx` | a screen drawn offscreen, for tests |
| `patch.tsx` | a unified diff, with its text for a screen reader |
| `state.ts` | a screen's state outside React |
| `icon.tsx` | the icons, from `icons/` |
| `spinner.tsx` | the busy mark |
