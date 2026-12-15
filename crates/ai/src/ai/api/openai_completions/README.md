# openai_completions

Parts of `openai_completions.rs` split out to keep it under the 600-line limit.

- `messages.rs`: building the chat messages and tools of a request.
- `chunks.rs`: reading streamed chunks, finishing the reply, and error messages.
