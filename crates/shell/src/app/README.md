# shell/src/app

The app window: `AppView` owns the open threads, which page is showing, the sidebar and the rail.

- `mod.rs`: state and actions: new, open and close thread; pages; the body layout.
- `pages.rs`: moving between pages and chats, and hiding the sidebar or the panel.
- `sidebar.rs`: the left sidebar: New chat, Home, shared projects, chats from every project, Settings. Ctrl+B
  (Cmd+B) hides it.
- `titlebar.rs`: Kit `TitleBar` with the sidebar button, export and the side panel button. The bar is a
  window-drag zone, so clickable parts call `occlude()` to keep their clicks.
- `requests.rs`: what other parts of the process ask the window to do.
- `session_actions.rs`: exporting and scheduled runs.
