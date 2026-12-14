# app/src/screens/pair

Working with a partner on one folder.

| File | Holds |
| --- | --- |
| `Pair.tsx` | the page, its back arrow, and which of the two views shows |
| `Unpaired.tsx` | your code, and pairing with the partner's |
| `Paired.tsx` | the connection, the notes, the talk, what the agents did |

Not tried with a real partner.
- `Members.tsx`: who is on the project and who is online now.
- `People.tsx`: above the folder's pairing when signed in: friends (ask by handle, accept, decline, remove) and the shared projects you own or joined. Says so when the service has no friends yet. Under each project, who else is there now (and whether their agent is working), read every few seconds; says so when the service does not give the channel's address.
