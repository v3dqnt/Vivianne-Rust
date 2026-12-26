# app/src/screens/superbot

The Superbot page, opened from its mark at the sidebar's foot: the same bot as on the phone, with this computer's projects and models to hand work to.

- `Superbot.tsx`: the page, its tabs, and what stands in the way (signed out, sync off, no key).
- `Talks.tsx`: the conversations, and the one that is open. It is the app's own chat with other words round it.
- `HandBar.tsx`: under the message box: where work is done, in which project and thread, and with which model. What is not picked, the bot picks.
- `Works.tsx`: Activity and Needs you, over the same list of handed-over work.
- `Known.tsx`: what it remembers. `BotApps.tsx`: the apps it can use, and web search.
- `standIn.ts`: a made-up account, for tests and pictures.
