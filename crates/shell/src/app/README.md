# shell/src/app

The app window: `AppView` owns the open threads, which page is showing, the sidebar and the terminal. There is no header
bar: the sidebar runs the full height, and the page column begins with a strip that holds the window controls.

- `mod.rs`: state and actions: new, open and close thread; pages; the layout.
- `page.rs`: the pages: their names, the sidebar's list of them and what each draws. A new page is added here.
- `pages.rs`: moving between pages and chats, and hiding the sidebar.
- `below.rs`: the terminal under the page, the Changes and Trace pages, the dev server, and what the part above the
  message box is told about the open chat.
- `workspace.rs`: Inbox (a placeholder until team chat exists), Issues and Reviews of the folder's repository, and
  moving to another workspace. A workspace is the folder the app works in.
- `sidebar.rs`: the left sidebar: the banner, Inbox, Issues, Reviews, Changes, Pair, the workspace's threads, and at the foot the Settings and Usage icons. Ctrl+B
  (Cmd+B) hides it.
- `banner.rs`: the picture or colours at the top of the sidebar, with the collapse button and the workspace on it.
- `switcher.rs`: the workspace's name with its menu (folders, shared projects, Explore), search and new chat.
- `titlebar.rs`: the strip over the page: its name, the dev server, the terminal, the conversation's menu and the window controls (Kit
  `TitleBar`). It and the top of the sidebar drag the window, so clickable parts there keep their own clicks.
- `requests.rs`: what other parts of the process ask the window to do.
- `hub.rs`: how one thread reaches another: the queue the thread tools put commands in, and the window carrying them out.
- `session_actions.rs`: exporting and scheduled runs.
- `keys.rs`: what each keyboard shortcut does in the window (the keys are bound in `vivianne_ui_base::shortcuts`).
