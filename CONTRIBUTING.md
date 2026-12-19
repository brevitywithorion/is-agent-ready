# Contributing to is-agent-ready

Bug reports and fixes are welcome.

- **A bug:** open an [issue](https://github.com/erkamyaman/is-agent-ready/issues/new/choose) with the command you ran, its output and the version (`is-agent-ready --version`).
- **A bigger change:** open an issue first so we can agree on it before you write it.
- **A security problem:** do not open an issue, see [SECURITY.md](SECURITY.md).

## Set up

You need stable Rust. On Linux you also need the OpenSSL headers (`libssl-dev` on Debian and Ubuntu).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tests need no network. `src/main.rs` reads the site, `src/dns.rs` reads the DNS records.

## Rules for a change

- Never call a tool a site offers, and never run code from a site.
- Report what was seen. Do not turn a missing optional feature into an error.
- Add a test that fails without your change.
- Use the exact words of a specification only after reading it. The guides link to them.
