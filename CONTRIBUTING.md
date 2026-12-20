# Contributing to is-agent-ready

Bug reports and fixes are welcome.

- **A bug:** open an [issue](https://github.com/erkamyaman/is-agent-ready/issues/new/choose) with the command you ran, its output and the version (`is-agent-ready --version`).
- **A bigger change:** open an issue first so we can agree on it before you write it.
- **A security problem:** do not open an issue, see [SECURITY.md](SECURITY.md).

## Set up

You need stable Rust and a C compiler.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tests need no network. `src/main.rs` reads the site, `src/dns.rs` the DNS records, `src/a2a.rs` the agent card, `src/auth.rs` the sign-up documents. `src/spec.rs` holds the A2A 1.0 fields, `src/active.rs` the real calls, and `src/report.rs` the `audit` command.

## Rules for a change

- Never run code from a site. Only `--active` and `--research` may call what a site offers, with fixed requests written in this repository.
- Report what was seen. Do not turn a missing optional feature into an error.
- Add a test that fails without your change.
- Use the exact words of a specification only after reading it. The guides link to them.

## Packaging the CLI

Keep the Cargo and npm versions in sync. Run the **Build npm binaries** GitHub Actions workflow on the reviewed release commit. Download its five successful build artifacts to a clean `npm/binaries` directory with `gh run download RUN_ID --dir npm/binaries`. Check the commit and targets before packaging.

Run `npm pack` in `npm/` on a supported platform. The prepack check validates the expected files, executable permissions and local version. Inspect the tarball, install it in a temporary directory, and check both `--version` and `audit` before publishing that same tarball. Keep binaries out of Git.
