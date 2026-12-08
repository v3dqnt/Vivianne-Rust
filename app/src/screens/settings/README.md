# app/src/screens/settings

Settings. Each page takes the backend it asks, so tests can stand in for the keychain and the network.

| File | Holds |
| --- | --- |
| `Settings.tsx` | the list of pages and its search (`SettingsNav`), the picked page under its heading (`SettingsView`), which is picked (`useSettingsPages`), and the box over the window that holds them (`SettingsDialog`) |
| `Group.tsx` | `Group`, a raised card with a line between its rows; `Labeled`, a field with its name over it; `Stack`, fields kept in one row; `Actions`, the buttons that finish a card; `Empty`, what an empty card says |
| `List.tsx` | The grouped list of Account and the Tools pages: `Section`, a caption over a rounded list; `Item`, a row with a coloured `Mark`, a title, a line and a control; `Pad`, room for a form; `Soon`; `Lists`; `TINT`, the mark colours |
| `backend.ts` | what the pages ask of Rust |
| `Picker.tsx` | choosing a model for a job: the shared `ui/modelPanel`, no effort bar |
| `pages/` | one file per page |
- Settings opens as a box over the window. Each page is one centred column; Connections is wider (`broad`), for its grid of apps. In a full window from 1180 wide (the tests' `Settings`): a grid of equal tiles, two to a row, equal in height per row (`Bento`, `TILE` in `Group.tsx`; the switch is `WIDE` in `Settings.tsx`).
