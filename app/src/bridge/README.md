# app/src/bridge

`native.ts` loads the add-on; `chat.ts`, `settings.ts`, `panels.ts`, `pages.ts` and `git.ts` (the Git client's commits) turn its JSON into values, and `index.ts` gives them all out (`*.test.ts`). `types/` holds the shapes.
- `developer.ts` (types in `types/developer.ts`): what the Changes, Reviews and Issues pages ask beyond a repository's reads, what they keep under `~/.viv` (`pageMemory`), and the one choice of one column or two for every diff (`diffSplit`).
- `voice.ts` (types in `types/voice.ts`): dictation and live voice sessions. Starting one is not tried in the bridge tests: it would use the real keychain key and the real microphone.
