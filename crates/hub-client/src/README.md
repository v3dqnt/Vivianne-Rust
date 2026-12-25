# hub-client/src

- `lib.rs`: `Client` and its calls, over a `Transport`; what can go wrong.
- `jobs.rs`: jobs from the phone, as the computer that does them calls the service.
- `http.rs`: the HTTP transport.
- `signin.rs`: the browser sign-in: PKCE and the loopback callback.
- `config.rs`: the service's address and the person's token.
- `tests.rs`: the client against the real API in memory.
