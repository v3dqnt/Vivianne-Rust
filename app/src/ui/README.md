# app/src/ui

Controls and the look, shared by every screen. Colours come from Rust (`DESIGN.md`); screens pick none of their own.

| File | Holds |
| --- | --- |
| `theme.tsx` | the look, the ground a window is drawn on, and the corner radii |
| `text.tsx` | text in the type scale, and a cut-off line that says the whole of itself |
| `button.tsx` | icon buttons, buttons with words and list rows (Up and Down move along them) |
| `dropdown.tsx` | one of a list on a button; a number stepped up and down |
| `floating.tsx`, `menu.tsx`, `menuButton.tsx` | what floats from a button, a list of choices there, and the button |
| `modelPanel.tsx` | the one model picker: a rail of providers and coding agents, their models under a search, and an effort bar only where the caller passes `effort`; a coding agent with models of its own opens them in a small popover beside its row |
| `overlays.ts` | whether a box or a menu is open, so a page's own Escape waits for it |
| `raised.ts` | the shadows: soft, raised, lifted, floating, sunk |
| `panes.tsx` | a page of two cards, and a message box for anything else that is sent |
| `field.tsx`, `secret.tsx`, `dialog.tsx` | a box to type in, one for a key, and one over the window |
| `search.tsx` | the large search bar of a page's header (Discover, Your work) |
| `controls.tsx` | on and off, one of a few, a kept value, a question first |
| `page.tsx`, `resource.ts` | a page's shapes, and what it reads and does |
| `harness.tsx` | a screen drawn offscreen, for tests |
| `patch.tsx`, `diffLines.ts` | a unified diff, wrapped, with its text for a screen reader |
| `code.tsx` | output as wrapped lines, and source as a card: its language over it, coloured, with a copy button; `useFit` says how roomy the window is |
| `lang.ts` | which language a piece of code is in: what its fence or file says, else a guess from how it reads |
| `typeset.ts` | the conversation's type (reading size, line, headings, code) and the code colours, each held to 4.5 : 1 by `typeset.test.ts` |
| `well.tsx` | the recessed frame every tool result sits in (a 30px header, 14px insets, notes under) and `Capped`, which shows a long list's first rows and a button for the rest, so nothing scrolls inside the page |
| `looked.ts` | for tests: what is drawn, and which parts are edged with a line |
| `state.ts` | a screen's state outside React |
| `icon.tsx` | the icons, from `icons/` |
| `frame.tsx`, `window.ts` | the window's own title bar: its buttons, where it is dragged from, and what moves it |
| `grid.ts` | the layout grid every page sits on: 4, 8 or 12 columns by window width in a 1280 frame, its gutters and margins, and `span(n)` for a block n desktop columns wide |
| `layout.ts` | sizes for panes that take the room left over, without the cost of working it out at every level |
| `spinner.tsx` | the busy mark |
| `motion.tsx` | what moves as it appears, how far and for how long |
| `loader.tsx` | the loading marks: the pixel-grid wave, a breathing label, running and spent times |
| `shards.tsx` | glass shards for the chat's working mark, after the site's liquid-chrome hero: sharp metal facets that flow, four metals, one motion per state (thinking, running, writing, waiting); `shards.shots.test.tsx` draws them for review |
