# ai/src/ai/api

One streaming implementation per kind of provider, copied from the old app: `anthropic`, `openai_completions`,
`openai_responses`, `google` (with `google_shared`), `cloudflare`, plus shared pieces (`openai_shared`,
`transform_messages`). The old Azure OpenAI, Bedrock and Mistral files were removed: nothing called them. Each streams tokens as
`ai-stream-token` events on `Events`.
