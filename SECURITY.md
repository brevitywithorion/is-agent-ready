# Security policy

Security fixes go into the latest version on `main`.

## Reporting a vulnerability

Please report it privately, not in an issue: email [hello@rustanything.ai](mailto:hello@rustanything.ai). Include what you found, how to reproduce it and what an attacker could do with it. If you would like credit, say how you want to be named.

## What counts

- A site that makes the tool send a request to another address, apart from the two DNS resolvers `--dns` uses.
- A site that makes the tool call a tool, run code or write a file.
- A response that makes the tool use unlimited memory or never stop.

Wrong or missing findings are ordinary bugs. Please open an issue for those.
