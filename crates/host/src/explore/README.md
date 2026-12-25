# host/src/explore

Shared projects, without a screen. "Project" here is one on the service, not the folder the app works in. Its text
is written by strangers: draw it as plain text, with no links or pictures, and never put it in front of a model.
An interface is never given the token or an email address (R4.8).

| File | Holds |
| --- | --- |
| `mod.rs` | the page's state, and reading the directory, your projects and one project |
| `connect.rs` | which service is used, and signing in and out |
| `crowd.rs` | the Multiplayer page's people: your projects and friends |
| `directory.rs` | the People search and one person's page (`findPeople`, `showPerson`, `closePerson`) |
| `online.rs` | who is online: one presence channel per shared project, at most 8, owned first; viewers listen without announcing themselves |
| `actions.rs` | every change, what it asks first, and the new and edit forms |
| `pc_projects.rs` | sending this computer's projects to your profile (name, language, GitHub link; never a path), each private until shown |
| `profile_sync.rs` | keeping your name and bio the same here and in the account |
| `command.rs` | everything an interface may ask, as one value |
| `page.rs` | the page as an interface draws it: the lists and the form |
| `project.rs` | one project's page |
| `words.rs` | what is said, and which controls are worth showing |
| `showcase.rs` | a project's pictures, videos and changelog, and the draft they go into while editing |
| `unpublished.rs` | the draft: changes kept on this computer (`~/.viv/hub/unpublished`) until published, one file per project |
| `marketplace.rs` | publishing through the service's check, a project's latest check, and the reviewers' queue |
| `scan.rs` | reading a project folder before it is published: committed files only, through git |

Tests are in `tests/explore.rs`, against the real API with a database in memory and against a stand-in.
