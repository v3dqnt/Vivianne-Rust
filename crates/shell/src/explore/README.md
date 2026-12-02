# shell/src/explore

Shared projects: finding, joining, making and running them. The calls are `crates/hub-client`; who may do what is the
service's to decide, and `projects::permission` only chooses which controls to show.

- `mod.rs`: the page's state and what it reads.
- `connect.rs`: which service is used, and signing in.
- `list.rs`: the header, the directory and your own projects.
- `detail.rs`: one project's page: overview and settings, including the repository it is linked to.
- `people.rs`: join requests, members and activity.
- `manage.rs`: everything that changes something, with its confirmations.
- `form.rs`: making and editing a project.
- `ui.rs`: the shapes they are drawn with (Kit's group box, tag, alert, empty state, avatar, spinner).
- `tests.rs`: the page against a stand-in service; `flow_tests.rs`: making and running a project against the real rules in memory.

A shared project is not the folder the app works in. Its text is written by strangers: plain text only, no links or
pictures, never given to a model.
