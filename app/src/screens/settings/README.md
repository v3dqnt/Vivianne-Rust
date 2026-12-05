# app/src/screens/settings

Settings. Each page takes the backend it asks, so tests can stand in for the keychain and the network.

| File | Holds |
| --- | --- |
| `Settings.tsx` | the list of pages, its search, and the heading over the picked one |
| `Group.tsx` | a named, outlined group of settings |
| `backend.ts` | what the pages ask of Rust |
| `Picker.tsx` | choosing one of a long list |
| `pages/` | one file per page |
