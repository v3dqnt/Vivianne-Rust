# app/src/screens/settings

Settings. Each page takes the backend it asks, so tests can stand in for the keychain and the network.

| File | Holds |
| --- | --- |
| `Settings.tsx` | the list of pages and its search (`SettingsNav`, drawn in the window's sidebar), the picked page under its heading (`SettingsView`), and which is picked (`useSettingsPages`) |
| `Group.tsx` | `Group`, a raised card with a line between its rows; `Labeled`, a field with its name over it; `Stack`, fields kept in one row; `Actions`, the buttons that finish a card; `Empty`, what an empty card says |
| `backend.ts` | what the pages ask of Rust |
| `Picker.tsx` | choosing one of a long list |
| `pages/` | one file per page |
