# app/src/screens/shell

The window around the pages.

| File | Holds |
| --- | --- |
| `App.tsx` | the sidebar beside the strip, the page and the terminal; Settings as a box over them |
| `TitleStrip.tsx`, `CollapseButton.tsx`, `DevServerControl.tsx` | the strip over the page, which is the window's title bar |
| `FrameMeter.tsx` | frames a second in the strip, and the frame graphs it opens |
| `UnderTerminal.tsx` | the terminal under the page |
| `keys.ts`, `useShortcuts.ts` | the keyboard shortcuts |
| `Sidebar.tsx`, `Banner.tsx`, `Threads.tsx`, `RemoteThreads.tsx`, `useMembers.ts` | the sidebar |
| `threadMoves.ts` | what a thread row's right click offers: export, trace, close |
| `width.ts` | the sidebar's width |
| `useShell.ts` | what is shown and what the sidebar does |
| `session.ts` | the app Rust holds, and which thread asks to be looked at |
| `page.ts` | the pages |

`motion.tsx`: the sliding picked fill and rows easing in.
