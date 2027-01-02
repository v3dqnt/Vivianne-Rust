# Examples

- `realtime_key.rs`: makes the ES256 key that signs `POST /v1/realtime-token`. The private key goes to a file you name
  (never to the screen, never overwritten); the public key and `kid` are printed. Treat the file like Supabase's service
  key, set its contents as the host's sensitive `HUB_REALTIME_KEY`, import the same key into Supabase as a standby JWT
  signing key, then delete the file.
  `cargo run -p vivianne-hub --example realtime_key -- <file> [kid]`
