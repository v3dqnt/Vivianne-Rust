# app/src/screens/shell

The window around the pages.

| File | Holds |
| --- | --- |
| `App.tsx` | the sidebar beside the strip, the page and the terminal |
| `TitleStrip.tsx`, `CollapseButton.tsx`, `ConversationMenu.tsx`, `DevServerControl.tsx` | the strip over the page |
| `UnderTerminal.tsx` | the terminal under the page |
| `SettingsBox.tsx` | Settings over the window |
| `keys.ts`, `useShortcuts.ts` | the keyboard shortcuts |
| `Sidebar.tsx`, `Banner.tsx`, `Threads.tsx`, `useMembers.ts` | the sidebar |
| `useShell.ts` | what is shown and what the sidebar does |
| `session.ts` | the app Rust holds, and which thread asks to be looked at |
| `page.ts` | the pages |
