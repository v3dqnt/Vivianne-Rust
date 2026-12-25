# Onboarding

The first-run walk-through, shown once instead of the window until it is finished or skipped (`App` asks `calls.done()`; only `main.tsx` passes `calls`, so tests and other callers never see it).

| File | What it holds |
|---|---|
| `Onboarding.tsx` | the four steps in order, Back / Skip, and ending the walk-through |
| `Frame.tsx` | the card every step sits in: progress, title, body, buttons |
| `calls.ts` | what the steps ask of the app (the bridge, or a stand-in in tests) |
| `AccountStep.tsx` | signing in to the account, in the browser |
| `GithubConnect.tsx` | connecting GitHub with its device flow: a code is shown, entered on github.com, and waited for |
| `ImportStep.tsx` | choosing which other coding agents to bring sessions from, finding them and importing |
| `ConnectStep.tsx` | signing in to coding agents, or saving an API key (bring your own key) |
| `TourStep.tsx`, `tour.ts` | the Reviews and Issues pages drawn small, a region lit at a time with a note; the whole tour can be skipped |
| `onboarding.test.tsx` | the steps, skipping and finishing |
