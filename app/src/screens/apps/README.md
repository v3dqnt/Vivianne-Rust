# app/src/screens/apps

The Apps page: a home that lists every micro-app as tiles or rows, with its icon, name and standing. A press opens an
app, which slides up over the home; a right click on a tile (or its dots) tells what the app may do. An opened app shows
its panel (plain text, or a board of cards with buttons) and the same details.

| File | Holds |
| --- | --- |
| `Apps.tsx` | the page: reads the apps and their panels every 1.5 s; the home or one opened app |
| `Home.tsx` | the tiles or rows, and the right-click details over a tile |
| `Details.tsx` | the words about an app: standing, what it may do, folders, use today |
| `AppIcon.tsx` | an app's icon, or the first letter of its name |
| `Board.tsx` | a panel's board: columns of cards and their buttons |
| `apps.test.tsx` | the home, opening an app, pressing a card, the right-click details |
