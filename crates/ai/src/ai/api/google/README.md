# google

Parts of `google.rs` split out to keep it under the 600-line limit.

- `stream.rs`: turning one streamed Gemini chunk into the reply being built (text and thinking blocks, usage counts).
