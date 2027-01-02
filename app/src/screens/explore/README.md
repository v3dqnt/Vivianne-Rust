# app/src/screens/explore

Shared projects, drawn as a marketplace on Home's Discover tab. What strangers wrote is plain text.

| File | Holds |
| --- | --- |
| `Explore.tsx` | the marketplace, on its own or inside Home; signing in and the questions asked first |
| `Account.tsx` | the service and who is signed in |
| `Front.tsx` | the directory as a grid with one project shown wide, and the projects you joined |
| `PeopleView.tsx` | the People search by username, one person's page with their projects, add friend (messaging waits for the inbox) |
| `YouView.tsx` | your own page: picture, banner, bio, friends and requests, and the projects you are in |
| `Market.tsx` | a project's tile, its card, the wide card and the grid |
| `ProjectView.tsx` | one project, with the bar for unpublished changes |
| `ProjectForm.tsx` | writing or changing one, laid out as the page it becomes |
| `Layout.tsx` | the parts both share: cover, icon, columns, panels, empty slots, gallery |
| `Checks.tsx` | what a check before listing found, and the reviewers' queue |

Not tried against the service.

`shots.test.tsx` saves pictures of these screens when `VIV_SHOTS` names a folder; it is skipped otherwise.
