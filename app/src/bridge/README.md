# app/src/bridge

`native.ts` loads the add-on; `chat.ts`, `settings.ts`, `panels.ts` and `pages.ts` turn its JSON into values, and `index.ts` gives them all out (`*.test.ts`). `types/` holds the shapes.
- `voice.ts` (types in `types/voice.ts`): dictation and live voice sessions. Starting one is not tried in the bridge tests: it would use the real keychain key and the real microphone.
