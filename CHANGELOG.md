# Changelog

## Unreleased

- Count wildcard robots rules for AI crawlers and distinguish wildcard, explicit and mixed groups in content audits.

- Address #5 with an optional Level 5 content profile, server evidence, Apache previews and tested static hosting examples.

- Fix #4 by following bounded same-origin discovery redirects, checking sitemap indexes and robots.txt sitemap hints, and reporting content policy sources.
- Show Cloudflare and Nginx response hints. Add a source-only static preview companion that generates stack-specific changes and repeats the agent audit locally.

- Add independent Rust audit categories for SEO, AEO and GEO with per-page JSON evidence and advisory findings.

- Inspect JSON-LD offers, hosted Polar links and UCP/ACP discovery with `audit --commerce`.

- Check Poppy manifests and same-origin OAuth issuer binding with `audit --poppy`.

- Remember verified site facts between skill runs and report changes or incomplete refreshes.

## 1.0.0

- Install the Rust CLI from crates.io or run it through the @erkamyaman/is-agent-ready npm package.

## 0.1.0

- The README includes the author’s Van Gogh avatar and installation instructions for a public checkout.
- First version: checks Markdown pages, guides, search, catalogs and published skills, with `--mcp` for the tool list and `--dns` for DNS discovery records.
- `--help` and `--version`. An unknown option stops with an error, so a typing mistake is not read as a page.
- A skill with guides for building and releasing a site that agents can read.
- `audit` prints a short list of what is fine, missing or wrong, with `--level 5`, `--a2a`, `--auth`, `--dns` and `--json`. It only reads.
- `audit --active --authorized HOST` makes real calls to an A2A agent: it signs up twice, saves a task, checks that callers are kept apart, and deletes both sign-ups.
- Waits when a site answers 429 and asks for a pause of up to a minute, instead of reporting a missing page.
- A guide for building an agent with sign-up.
- A guide for building the agent on Cloudflare, with the mistakes to avoid, and steps in the skill from a first audit to Level 5.
