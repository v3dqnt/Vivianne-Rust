# shell/src/explore

The Explore page: shared projects on a `viv-hub` service. The calls are `crates/hub-client`; who may do what is the
service's to decide.

- `mod.rs`: the page's state and its calls.
- `list.rs`: drawing the header, your memberships, invitations and requests, and the directory with search and categories.
- `detail.rs`: one project's page and what you can do about joining.
- `connect.rs`: the service's address (a user setting) and your token (the system keychain).
- `tests.rs`: the page against a stand-in service.

A shared project is not the folder the app works in. Its text is written by strangers: plain text only, no links or
pictures, never given to a model.
