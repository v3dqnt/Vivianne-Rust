# shell/src/app

The app window: `AppView` owns the open threads, which page is showing, the sidebar and the rail. There is no header
bar: the sidebar runs the full height, and the page column begins with a strip that holds the window controls.

- `mod.rs`: state and actions: new, open and close thread; pages; the layout.
- `pages.rs`: moving between pages and chats, and hiding the sidebar or the panel.
- `workspace.rs`: Inbox (a placeholder until team chat exists), Issues and Reviews of the folder's repository, and
  moving to another workspace. A workspace is the folder the app works in.
- `sidebar.rs`: the left sidebar: collapse button, the workspace, Inbox, Issues, Reviews, the workspace's threads,
  Settings. Ctrl+B (Cmd+B) hides it.
- `switcher.rs`: the workspace's name with its menu (folders, shared projects, Explore), search and new chat.
- `titlebar.rs`: the strip over the page: its name, export, the side panel button and the window controls (Kit
  `TitleBar`). It and the top of the sidebar drag the window, so clickable parts there keep their own clicks.
- `requests.rs`: what other parts of the process ask the window to do.
- `session_actions.rs`: exporting and scheduled runs.
