# Is Agent Ready

Make your website agent-ready. Check what an AI agent can discover on it with the Rust CLI. Run it with Node.js 18+ on macOS or glibc Linux (x64 and arm64), or Windows x64. The package includes the native binaries.

```sh
npx @erkamyaman/is-agent-ready audit https://example.com --level 5
npx @erkamyaman/is-agent-ready audit https://example.com --a2a --auth --json
```

The default audit reads public metadata. Use `--dns` only with public domains, as it sends the hostname to third-party DNS resolvers. The optional active mode creates temporary sign-ups and a task. Only use it on authorized sites.

[Full documentation, screenshots and agent skill](https://github.com/erkamyaman/is-agent-ready#readme) · [Rust crate](https://crates.io/crates/is-agent-ready) · MIT
