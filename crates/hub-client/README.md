# vivianne-hub-client

A person's side of the shared-projects service (`viv-hub`), for the app and, later, `viv`.

- **May depend on** (R1.1): `projects` (the wire shapes), `ai` (settings and the system keychain).
- **State it owns** (R1.6): `projects_hub_url` in `settings.json`, and the person's token in the system keychain, filed
  under that address so changing it never sends a token to another server.
- **Also here:** `realtime::RealtimeTokens` keeps the hub-signed channel token and renews it a minute before it ends; `picture::upload` sends a profile picture to the address the service handed out (`Client::picture_ticket`; https only, public hosts, no redirect, 2 MB, checked by its bytes); `avatar::fetch` gets the picture a person signed in with (https only, no redirect, 2 MB, checked by its bytes).
- **Sign-in comes back to** `http://127.0.0.1:47831/callback`, the one address to register with the provider.
- **Refuses:** plain `http://` to anything but this machine, addresses with a user name in them, redirects.
- **Check it:** `cargo test -p vivianne-hub-client`.
