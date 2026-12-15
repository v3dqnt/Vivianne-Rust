# anthropic

Parts of `anthropic.rs` split out to keep it under the 600-line limit.

- `convert.rs`: turning a conversation into the Anthropic request format.
- `events.rs`: reading one streamed event into the reply being built.
