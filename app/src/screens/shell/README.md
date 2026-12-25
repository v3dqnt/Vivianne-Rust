# app/src/screens/shell

The window around the pages.

| File | Holds |
| --- | --- |
| `App.tsx` | the sidebar beside the strip, the page and the terminal; Settings as a box over them |
| `TitleStrip.tsx`, `CollapseButton.tsx`, `DevServerControl.tsx` | the line at the top of the page, drawn over it, which is the window's title bar; `window.shots.test.tsx` draws every page when `VIV_SHOTS` is set |
| `FrameMeter.tsx` | frames a second in the strip, and the frame graphs it opens |
| `UnderTerminal.tsx` | the terminal under the page |
| `keys.ts`, `useShortcuts.ts` | the keyboard shortcuts |
| `Sidebar.tsx`, `Head.tsx`, `Threads.tsx`, `ThreadMark.tsx`, `PullChip.tsx`, `RemoteThreads.tsx`, `useMembers.ts` | the sidebar: a panel set into the window, the project's head (its picture, when one is chosen, is the banner), a running thread's shards, and the pull request line |
| `Rail.tsx`, `pageIcons.ts`, `width.ts` | the narrow rail the sidebar folds to, and their widths |
| `threadMoves.ts` | what a thread row's right click offers: export, trace, close |
| `width.ts` | the sidebar's width |
| `useShell.ts` | what is shown and what the sidebar does, and which thread was last looked at (where Send to Vivianne offers to send) |
| `session.ts` | the app Rust holds, and which thread asks to be looked at |
| `page.ts` | the pages (Reviews opens at a pull request, Issues at an issue) |
| `Body.tsx` | the page that shows; Changes, Reviews and Issues are tabs of the Git page; it gives them where to send (the last thread, or a new one, in plan mode when asked) and the window's keys |

`motion.tsx`: the sliding picked fill, rows opening and closing, and a thread's finished flash.
