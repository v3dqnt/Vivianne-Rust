# Examples

- `clerk_probe.rs`: one real sign-in, to see what the provider's tokens look like and what Supabase says to them. It
  never prints a token, a code or a user id.
- `realtime_probe.rs`: signs a token with the hub's key (read from the `HUB_REALTIME_KEY` environment variable) and calls
  Supabase with it, then says whether Supabase accepted it. Run it before deploying anything.
