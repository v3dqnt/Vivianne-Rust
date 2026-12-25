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
| `controls.tsx` | on and off, one of a few, a kept value, a question first, and `Checkbox` (a 16 px box with a 28 px press target, optional words pressed with it) |
| `note.tsx` | `NoteBox`: the composer-shaped box for a note on a line or a question about a change (Cancel, and one send button) |
| `page.tsx`, `resource.ts` | a page's shapes, and what it reads and does |
| `harness.tsx` | a screen drawn offscreen, for tests |
| `patch.tsx`, `diffLines.ts` | a unified diff, wrapped, with its text for a screen reader; a page can add things under a line or a file's header, make line numbers pick a line, fold files and hold the one-or-two columns choice |
| `diffFiles.ts`, `DiffBar.tsx` | which files start folded, the filter, next and previous file, viewed ticks (a tick holds only while the file's diff is the one looked at), and the bar that shows them |
| `findings.tsx`, `findingPlace.ts` | one finding as it stands under a line or in a list (severity in words, Fix with Vivianne, Dismiss), and where a finding goes: under its line, under its file, or in a general list, never dropped |
| `send.tsx` | Send to Vivianne: the box that shows what will be sent and lets the person choose the current thread or a new one |
| `pageKeys.ts`, `keysBox.tsx`, `focus.ts` | the keys of a page's list (j, k, Enter, v, /, ?), the box that lists them, and whether a text box has the focus (the keys then do nothing) |
| `links.ts` | which addresses may be opened: https on GitHub or Linear only |
| `useSplit.ts` | the remembered choice of one column or two |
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
